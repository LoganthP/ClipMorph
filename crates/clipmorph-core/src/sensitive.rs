//! Best-effort detection and masking of secrets. This reduces accidents; it cannot find everything.

use crate::{Error, Result};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::LazyLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: String,
    pub label: String,
    /// Byte range of the secret itself, not of the surrounding assignment.
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub on_by_default: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CustomRule {
    pub id: i64,
    pub name: String,
    pub pattern: String,
    pub enabled: bool,
}

const fn rule(
    id: &'static str,
    label: &'static str,
    description: &'static str,
    on_by_default: bool,
) -> RuleInfo {
    RuleInfo {
        id,
        label,
        description,
        on_by_default,
    }
}

pub const RULES: &[RuleInfo] = &[
    rule(
        "private-key",
        "Private key",
        "PEM, OpenSSH and PGP private key blocks",
        true,
    ),
    rule(
        "api-key",
        "API key",
        "Keys with a known shape: AWS, GitHub, GitLab, Google, OpenAI-style, Slack, Stripe, npm",
        true,
    ),
    rule("jwt", "Login token", "JSON Web Tokens", true),
    rule("bearer", "Bearer token", "Authorization headers", true),
    rule(
        "url-credentials",
        "Password in a link",
        "Links like https://user:password@host",
        true,
    ),
    rule(
        "assignment",
        "Password or secret",
        "Assignments such as password=… or API_KEY: …",
        true,
    ),
    rule(
        "recovery-phrase",
        "Recovery phrase",
        "12 or more words from the BIP-39 wallet list in a row",
        true,
    ),
    rule(
        "card",
        "Card number",
        "13–19 digits that pass the card checksum",
        true,
    ),
    rule(
        "national-id",
        "Personal ID number",
        "US SSN, Indian Aadhaar and PAN, IBAN",
        true,
    ),
    rule("email", "Email address", "Any email address", false),
    rule(
        "phone",
        "Phone number",
        "International numbers starting with +",
        false,
    ),
];

fn re(p: &str) -> Regex {
    Regex::new(p).expect("built-in pattern")
}

static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----[\s\S]*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|\z)",
    )
});
static API_KEY: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:(?:AKIA|ASIA)[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,}|glpat-[A-Za-z0-9_-]{16,}|AIza[0-9A-Za-z_-]{35}|(?:sk|pk|rk)_(?:live|test)_[A-Za-z0-9]{12,}|sk-[A-Za-z0-9_-]{16,}|xox[abeprs]-[A-Za-z0-9-]{10,}|npm_[A-Za-z0-9]{30,}|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}|hf_[A-Za-z0-9]{30,})",
    )
});
static JWT: LazyLock<Regex> =
    LazyLock::new(|| re(r"\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]*"));
static BEARER: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\b(?:bearer|basic)\s+([A-Za-z0-9._~+/=-]{16,})"));
static URL_CREDS: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b[a-zA-Z][a-zA-Z0-9+.-]*://[^\s/:@]*:([^\s/@]{3,})@"));
static ASSIGN: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(?i)[\w.-]*(?:password|passwd|passphrase|pwd|secret|token|api[_-]?key|access[_-]?key|auth[_-]?key|private[_-]?key|encryption[_-]?key|credential)[\w-]*["']?\s*(?::=|=>|=|:)\s*(?:"([^"\r\n]{4,})"|'([^'\r\n]{4,})'|([^\s"',;]{4,}))"#,
    )
});
static DIGITS: LazyLock<Regex> = LazyLock::new(|| re(r"\b\d(?:[ -]?\d){12,18}\b"));
static SSN: LazyLock<Regex> = LazyLock::new(|| re(r"\b(\d{3})-(\d{2})-(\d{4})\b"));
static AADHAAR: LazyLock<Regex> = LazyLock::new(|| re(r"\b[2-9]\d{3}[ -]\d{4}[ -]\d{4}\b"));
static PAN: LazyLock<Regex> = LazyLock::new(|| re(r"\b[A-Z]{3}[ABCFGHLJPT][A-Z]\d{4}[A-Z]\b"));
static IBAN: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,3})?\b"));
static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b"));
static PHONE: LazyLock<Regex> = LazyLock::new(|| re(r"\+\d{1,3}(?:[ .-]?\(?\d{2,5}\)?){2,5}"));
static WORDS: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z]+"));
static BIP39: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    bip39::Language::English
        .word_list()
        .iter()
        .copied()
        .collect()
});

pub struct Detector {
    enabled: HashSet<String>,
    custom: Vec<(String, Regex)>,
}

impl Detector {
    /// `overrides` flips built-in rules away from their default.
    pub fn new(overrides: &[(String, bool)], custom: &[CustomRule]) -> Self {
        let mut enabled: HashSet<String> = RULES
            .iter()
            .filter(|r| r.on_by_default)
            .map(|r| r.id.to_string())
            .collect();
        for (id, on) in overrides {
            if *on {
                enabled.insert(id.clone());
            } else {
                enabled.remove(id);
            }
        }
        Self {
            enabled,
            custom: custom
                .iter()
                .filter(|r| r.enabled)
                .filter_map(|r| compile_custom(&r.pattern).ok().map(|c| (r.name.clone(), c)))
                .collect(),
        }
    }

    pub fn scan(&self, text: &str) -> Vec<Finding> {
        let mut found: Vec<Finding> = Vec::new();
        let on = |id: &str| self.enabled.contains(id);
        let mut add = |rule: &str, start: usize, end: usize| {
            let label = RULES
                .iter()
                .find(|r| r.id == rule)
                .map(|r| r.label)
                .unwrap_or("Sensitive text");
            push(&mut found, rule, label, start, end);
        };
        // Most specific first: a later, vaguer match inside an earlier one is dropped.
        if on("private-key") {
            PRIVATE_KEY
                .find_iter(text)
                .for_each(|m| add("private-key", m.start(), m.end()));
        }
        if on("api-key") {
            API_KEY
                .find_iter(text)
                .for_each(|m| add("api-key", m.start(), m.end()));
        }
        if on("jwt") {
            JWT.find_iter(text)
                .for_each(|m| add("jwt", m.start(), m.end()));
        }
        if on("bearer") {
            for c in BEARER.captures_iter(text) {
                let m = c.get(1).unwrap();
                // "basic understanding..." is prose; tokens have digits or symbols.
                if m.as_str().bytes().any(|b| !b.is_ascii_lowercase()) {
                    add("bearer", m.start(), m.end());
                }
            }
        }
        if on("url-credentials") {
            for c in URL_CREDS.captures_iter(text) {
                let m = c.get(1).unwrap();
                if !is_placeholder(m.as_str()) {
                    add("url-credentials", m.start(), m.end());
                }
            }
        }
        if on("assignment") {
            for c in ASSIGN.captures_iter(text) {
                let quoted = c.get(1).or(c.get(2));
                let m = quoted.or(c.get(3)).unwrap();
                if !is_placeholder(m.as_str()) && (quoted.is_some() || !looks_like_code(m.as_str()))
                {
                    add("assignment", m.start(), m.end());
                }
            }
        }
        if on("recovery-phrase") {
            recovery_phrases(text).for_each(|(s, e)| add("recovery-phrase", s, e));
        }
        if on("card") {
            for m in DIGITS.find_iter(text) {
                let d: Vec<u8> = digits(m.as_str());
                if matches!(d[0], 2..=6) && d.iter().any(|x| *x != d[0]) && luhn(&d) {
                    add("card", m.start(), m.end());
                }
            }
        }
        if on("national-id") {
            for c in SSN.captures_iter(text) {
                let (a, b, s) = (&c[1], &c[2], &c[3]);
                if a != "000" && a != "666" && !a.starts_with('9') && b != "00" && s != "0000" {
                    let m = c.get(0).unwrap();
                    add("national-id", m.start(), m.end());
                }
            }
            for m in AADHAAR.find_iter(text) {
                if verhoeff(&digits(m.as_str())) {
                    add("national-id", m.start(), m.end());
                }
            }
            PAN.find_iter(text)
                .for_each(|m| add("national-id", m.start(), m.end()));
            for m in IBAN.find_iter(text) {
                if iban(m.as_str()) {
                    add("national-id", m.start(), m.end());
                }
            }
        }
        if on("email") {
            EMAIL
                .find_iter(text)
                .for_each(|m| add("email", m.start(), m.end()));
        }
        if on("phone") {
            for m in PHONE.find_iter(text) {
                if (8..=15).contains(&digits(m.as_str()).len()) {
                    add("phone", m.start(), m.end());
                }
            }
        }
        for (name, re) in &self.custom {
            for m in re.find_iter(text).filter(|m| !m.is_empty()).take(200) {
                push(&mut found, "custom", name, m.start(), m.end());
            }
        }
        found.sort_by_key(|f| f.start);
        found
    }
}

fn push(found: &mut Vec<Finding>, rule: &str, label: &str, start: usize, end: usize) {
    let overlapping: Vec<usize> = (0..found.len())
        .filter(|&i| start < found[i].end && found[i].start < end)
        .collect();
    if let Some(&first) = overlapping.first() {
        // Merge so that no part of either match can leak out through the gap between them.
        for &i in overlapping.iter().rev() {
            let (s, e) = (found[i].start, found[i].end);
            found[first].start = found[first].start.min(s).min(start);
            found[first].end = found[first].end.max(e).max(end);
            if i != first {
                found.remove(i);
            }
        }
        return;
    }
    found.push(Finding {
        rule: rule.into(),
        label: label.into(),
        start,
        end,
    });
}

pub fn compile_custom(pattern: &str) -> Result<Regex> {
    if pattern.trim().is_empty() || pattern.len() > 500 {
        return Err(Error::Invalid(
            "Enter a pattern of up to 500 characters.".into(),
        ));
    }
    let re = RegexBuilder::new(pattern)
        .size_limit(1 << 20)
        .dfa_size_limit(1 << 20)
        .build()
        .map_err(|_| Error::Invalid("That pattern isn't a valid regular expression.".into()))?;
    if re.is_match("") {
        return Err(Error::Invalid(
            "That pattern matches empty text, so it would flag everything.".into(),
        ));
    }
    Ok(re)
}

const STARS: &str = "***************";

/// Replaces findings with a fixed-length mask, so the length of the secret isn't revealed.
/// Indexes in `keep` are left as they are (the user reviewed them).
pub fn mask(text: &str, findings: &[Finding], keep: &[usize]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (i, f) in findings.iter().enumerate() {
        out.push_str(&text[at..f.start]);
        let secret = &text[f.start..f.end];
        if keep.contains(&i) {
            out.push_str(secret);
        } else {
            out.push_str(&mask_one(&f.rule, secret));
        }
        at = f.end;
    }
    out.push_str(&text[at..]);
    out
}

fn mask_one(rule: &str, secret: &str) -> String {
    match rule {
        "private-key" => {
            let first = secret.lines().next().unwrap_or_default();
            if first.starts_with("-----BEGIN") && first.ends_with("-----") {
                format!("{first}\n{STARS}\n{}", first.replacen("BEGIN", "END", 1))
            } else {
                STARS.into()
            }
        }
        "card" => {
            let d = digits(secret);
            let last: String = d[d.len().saturating_sub(4)..]
                .iter()
                .map(|x| (b'0' + x) as char)
                .collect();
            format!("************{last}")
        }
        "api-key" | "assignment" | "bearer" => {
            // A short vendor prefix such as "sk-" says what it is without revealing anything.
            let prefix = [
                "sk-",
                "sk_live_",
                "sk_test_",
                "pk_live_",
                "pk_test_",
                "rk_live_",
                "rk_test_",
                "ghp_",
                "gho_",
                "ghs_",
                "ghu_",
                "ghr_",
                "github_pat_",
                "glpat-",
                "xoxb-",
                "xoxp-",
                "xoxa-",
                "npm_",
                "hf_",
                "AKIA",
                "ASIA",
                "AIza",
                "SG.",
            ]
            .iter()
            .find(|p| secret.starts_with(**p))
            .copied()
            .unwrap_or("");
            format!("{prefix}{STARS}")
        }
        _ => STARS.into(),
    }
}

fn is_placeholder(v: &str) -> bool {
    let l = v.to_lowercase();
    v.starts_with(['<', '$', '{', '%', '*'])
        || l.bytes()
            .all(|b| matches!(b, b'*' | b'x' | b'.' | b'-' | b'_'))
        || matches!(
            l.as_str(),
            "true"
                | "false"
                | "null"
                | "none"
                | "undefined"
                | "string"
                | "text"
                | "password"
                | "required"
                | "optional"
                | "changeme"
                | "todo"
                | "secret"
                | "token"
        )
}

/// Unquoted right-hand sides that are source code rather than a secret value.
fn looks_like_code(v: &str) -> bool {
    static CALL: LazyLock<Regex> = LazyLock::new(|| re(r"^[&*!]?[A-Za-z_][A-Za-z_.:]{2,}[(\[{<]"));
    let l = v.to_lowercase();
    // `getPassword()`, `Option<String>`: an identifier followed by a bracket.
    CALL.is_match(v)
        || ["process.", "os.", "env.", "self.", "this.", "config.", "options.", "std::", "string",
            "option", "vec", "str;", "&str", "number", "boolean", "await", "new", "http://", "https://"]
            .iter()
            .any(|p| l.starts_with(p))
        // Plain lowercase identifiers: `password = value` in code, or "password: required" in docs.
        || (v.len() < 24 && l == v && v.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'.'))
}

fn recovery_phrases(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut runs = Vec::new();
    let mut run: Vec<(usize, usize)> = Vec::new();
    let mut flush = |run: &mut Vec<(usize, usize)>| {
        if run.len() >= 12 {
            runs.push((run[0].0, run[run.len() - 1].1));
        }
        run.clear();
    };
    for m in WORDS.find_iter(text) {
        // Words may be numbered or on separate lines, but only light punctuation may separate them.
        let gap_ok = run.last().is_none_or(|l| {
            let gap = &text[l.1..m.start()];
            gap.len() <= 8
                && gap.chars().all(|c| {
                    c.is_whitespace() || c.is_ascii_digit() || matches!(c, '.' | ',' | ')' | ':')
                })
        });
        if !gap_ok {
            flush(&mut run);
        }
        if BIP39.contains(m.as_str().to_lowercase().as_str()) {
            run.push((m.start(), m.end()));
        } else {
            flush(&mut run);
        }
    }
    flush(&mut run);
    runs.into_iter()
}

fn digits(s: &str) -> Vec<u8> {
    s.bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect()
}

fn luhn(d: &[u8]) -> bool {
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| {
            let x = x as u32 * if i % 2 == 1 { 2 } else { 1 };
            if x > 9 {
                x - 9
            } else {
                x
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn verhoeff(d: &[u8]) -> bool {
    const D: [[u8; 10]; 10] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 2, 3, 4, 0, 6, 7, 8, 9, 5],
        [2, 3, 4, 0, 1, 7, 8, 9, 5, 6],
        [3, 4, 0, 1, 2, 8, 9, 5, 6, 7],
        [4, 0, 1, 2, 3, 9, 5, 6, 7, 8],
        [5, 9, 8, 7, 6, 0, 4, 3, 2, 1],
        [6, 5, 9, 8, 7, 1, 0, 4, 3, 2],
        [7, 6, 5, 9, 8, 2, 1, 0, 4, 3],
        [8, 7, 6, 5, 9, 3, 2, 1, 0, 4],
        [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    ];
    const P: [[u8; 10]; 8] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 5, 7, 6, 2, 8, 3, 0, 9, 4],
        [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
        [8, 9, 1, 6, 0, 4, 3, 5, 2, 7],
        [9, 4, 5, 3, 1, 2, 6, 8, 7, 0],
        [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
        [2, 7, 9, 3, 8, 0, 6, 4, 1, 5],
        [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
    ];
    d.iter().rev().enumerate().fold(0u8, |c, (i, &x)| {
        D[c as usize][P[i % 8][x as usize] as usize]
    }) == 0
}

fn iban(s: &str) -> bool {
    let s: Vec<u8> = s.bytes().filter(|b| *b != b' ').collect();
    if !(15..=34).contains(&s.len()) {
        return false;
    }
    s[4..].iter().chain(&s[..4]).fold(0u32, |r, &b| {
        if b.is_ascii_digit() {
            (r * 10 + (b - b'0') as u32) % 97
        } else {
            (r * 100 + (b - b'A') as u32 + 10) % 97
        }
    }) == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(text: &str) -> Vec<String> {
        Detector::new(&[], &[])
            .scan(text)
            .into_iter()
            .map(|f| f.rule)
            .collect()
    }
    fn masked(text: &str) -> String {
        mask(text, &Detector::new(&[], &[]).scan(text), &[])
    }

    #[test]
    fn masks_the_example_from_the_specification() {
        assert_eq!(
            masked("API_KEY=sk-example-secret-value"),
            "API_KEY=sk-***************"
        );
    }

    #[test]
    fn detects_every_built_in_category() {
        for (text, want) in [
            ("-----BEGIN RSA PRIVATE KEY-----\nMIIabc\n-----END RSA PRIVATE KEY-----", "private-key"),
            ("key AKIAIOSFODNN7EXAMPLE here", "api-key"),
            ("ghp_0123456789abcdefghijABCDEFGHIJ012345", "api-key"),
            ("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.c2lnbmF0dXJl", "jwt"),
            ("Authorization: Bearer abcDEF123456ghiJKL789", "bearer"),
            ("postgres://admin:hunter22@db.local/app", "url-credentials"),
            ("password: Tr0ub4dor&3", "assignment"),
            ("\"client_secret\": \"a1b2c3d4e5\"", "assignment"),
            ("legal winner thank year wave sausage worth useful legal winner thank yellow", "recovery-phrase"),
            ("1. legal\n2. winner\n3. thank\n4. year\n5. wave\n6. sausage\n7. worth\n8. useful\n9. legal\n10. winner\n11. thank\n12. yellow", "recovery-phrase"),
            ("4242 4242 4242 4242", "card"),
            ("SSN 219-09-9999", "national-id"),
            ("GB82 WEST 1234 5698 7654 32", "national-id"),
            ("ABCPE1234F", "national-id"),
            ("2341 2341 2346", "national-id"),
        ] {
            assert_eq!(rules(text), [want], "{text}");
        }
    }

    #[test]
    fn leaves_ordinary_text_and_code_alone() {
        for text in [
            "The quick brown fox jumps over the lazy dog.",
            "const password = getPassword();",
            "password: string;",
            "let token = self.token.clone();",
            "API_KEY=${API_KEY}",
            "password = \"********\"",
            "Forgot your password? Reset it here.",
            "Order 1234567890123456 shipped",
            "I have a basic understanding of chemistry",
            "call me on 98765 43210",
            "git commit 9fceb02d0ae598e95dc970b74767f19372d61af8",
            "a@b.co",
        ] {
            assert!(rules(text).is_empty(), "{text}: {:?}", rules(text));
        }
    }

    #[test]
    fn masking_never_leaks_and_respects_reviewed_choices() {
        let text = "é user=bob password=\"p@ss wörd\" card 4242-4242-4242-4242 é";
        let found = Detector::new(&[], &[]).scan(text);
        let m = mask(text, &found, &[]);
        assert!(!m.contains("p@ss") && !m.contains("4242-"));
        assert!(m.contains("4242 é") && m.starts_with("é user=bob"));
        assert!(mask(text, &found, &[1]).contains("4242-4242-4242-4242"));
        let key =
            masked("-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n-----END OPENSSH PRIVATE KEY-----");
        assert!(!key.contains("AAAA") && key.ends_with("-----END OPENSSH PRIVATE KEY-----"));
        // A truncated key is still a key.
        assert!(!masked("-----BEGIN PRIVATE KEY-----\nMIIEvAIBADANBg").contains("MIIE"));
    }

    #[test]
    fn overlapping_matches_are_merged_not_leaked() {
        let custom = vec![CustomRule {
            id: 1,
            name: "tail".into(),
            pattern: "3456zz+".into(),
            enabled: true,
        }];
        let text = "password=abcD123456zzzz end";
        let d = Detector::new(&[], &custom);
        let m = mask(text, &d.scan(text), &[]);
        assert_eq!(m, "password=*************** end");
    }

    #[test]
    fn rules_are_configurable() {
        let off = Detector::new(&[("card".into(), false), ("email".into(), true)], &[]);
        assert!(off.scan("4242 4242 4242 4242").is_empty());
        assert_eq!(off.scan("write to a@example.com").len(), 1);
        let custom = vec![CustomRule {
            id: 1,
            name: "Badge".into(),
            pattern: r"EMP-\d{5}".into(),
            enabled: true,
        }];
        let d = Detector::new(&[], &custom);
        assert_eq!(d.scan("badge EMP-12345")[0].label, "Badge");
        assert!(compile_custom("(").is_err());
        assert!(compile_custom("a*").is_err());
        assert!(compile_custom(&"a".repeat(501)).is_err());
    }
}

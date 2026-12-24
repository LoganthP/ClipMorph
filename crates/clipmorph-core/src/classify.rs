//! Decides what a piece of text is: a colour, a link, code (and which language), or prose.

use crate::color;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Rich,
    Code,
    Url,
    Color,
    Image,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Text,
        Kind::Rich,
        Kind::Code,
        Kind::Url,
        Kind::Color,
        Kind::Image,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Rich => "rich",
            Kind::Code => "code",
            Kind::Url => "url",
            Kind::Color => "color",
            Kind::Image => "image",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_lowercase().as_str() {
            "text" => Kind::Text,
            "rich" | "richtext" => Kind::Rich,
            "code" | "snippet" => Kind::Code,
            "url" | "link" | "links" => Kind::Url,
            "color" | "colour" => Kind::Color,
            "image" | "screenshot" | "photo" => Kind::Image,
            _ => return None,
        })
    }
}

pub struct Classified {
    pub kind: Kind,
    pub language: Option<&'static str>,
    pub title: String,
}

/// `has_formatting` is true when the sanitised HTML carries more than plain text.
pub fn classify(text: &str, has_formatting: bool) -> Classified {
    if let Some(c) = color::parse_clip(text) {
        return Classified {
            kind: Kind::Color,
            language: None,
            title: c.hex(),
        };
    }
    if let Some(url) = single_url(text) {
        let host = url.host_str().unwrap_or(url.scheme());
        let path = url.path().trim_end_matches('/');
        return Classified {
            kind: Kind::Url,
            language: None,
            title: clip_title(&format!("{}{path}", host.trim_start_matches("www."))),
        };
    }
    if let Some(language) = detect_language(text) {
        return Classified {
            kind: Kind::Code,
            language: Some(language),
            title: title_of(text),
        };
    }
    Classified {
        kind: if has_formatting {
            Kind::Rich
        } else {
            Kind::Text
        },
        language: None,
        title: title_of(text),
    }
}

pub fn single_url(text: &str) -> Option<url::Url> {
    let t = text.trim();
    if t.len() > 4096 || t.contains(char::is_whitespace) {
        return None;
    }
    let candidate = if t.starts_with("www.") && t[4..].contains('.') {
        format!("https://{t}")
    } else {
        t.to_string()
    };
    let url = url::Url::parse(&candidate).ok()?;
    match url.scheme() {
        "http" | "https" | "ftp" => url.host_str().map(|_| ())?,
        "mailto" if url.path().contains('@') => {}
        _ => return None,
    }
    Some(url)
}

pub fn title_of(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    clip_title(line.unwrap_or("Blank text"))
}

fn clip_title(s: &str) -> String {
    let mut out: String = s.chars().take(120).collect();
    if s.chars().nth(120).is_some() {
        out.push('…');
    }
    out
}

struct Signal(&'static str, Regex, u32);

static SIGNALS: LazyLock<Vec<Signal>> = LazyLock::new(|| {
    [
        // (language, pattern, weight per match, up to three matches)
        ("rust", r"(?m)^\s*(?:pub(?:\([a-z]+\))? )?(?:fn|impl|struct|enum|trait|mod) \w+", 4),
        ("rust", r"\blet mut \w|::<|&mut |\bmatch \w+ \{|\.unwrap\(\)|println!\(|#\[derive", 4),
        ("python", r"(?m)^\s*(?:def \w+\(.*\).*:|class \w+.*:|from [\w.]+ import |import \w+(?: as \w+)?$|elif .*:|except.*:)", 4),
        ("python", r#"\bself\.\w|__\w+__|\bprint\(f?["']|(?m)^\s*(?:for|while|if) .*:$|\blambda \w+:"#, 3),
        ("typescript", r"(?m)^\s*(?:export )?(?:interface|type) \w+(?:<.*>)? ?[={]|: (?:string|number|boolean|unknown|void)\b[^\n]*[;,)=]|\bas const\b", 5),
        ("javascript", r"\b(?:const|let|var) [\w{\[][^\n=]*=|=> ?[{(\w]|\bfunction\s*\w*\(|\bconsole\.log\(|\brequire\(|(?m)^import .* from ['\x22]", 3),
        ("java", r"\bpublic (?:static |final |abstract )*(?:class|void|interface|int|String)\b|System\.out\.print|(?m)^import java", 5),
        ("csharp", r"(?m)^using [\w.]+;|\bnamespace [\w.]+|Console\.Write|\bpublic (?:async )?Task\b|\{ get; (?:set|init); \}", 5),
        ("cpp", r"#include <(?:iostream|vector|string|map|memory|algorithm)>|\bstd::\w|\bcout ?<<|\btemplate ?<", 5),
        ("c", r"#include [<\x22][\w/]+\.h[>\x22]|\bint main\((?:void|int argc)|\bprintf\(\x22|\b(?:malloc|sizeof)\(", 4),
        ("go", r"(?m)^package \w+$|^func (?:\(\w+ \*?\w+\) )?\w+\(|:= |\bfmt\.\w+\(|\bgo func\(", 4),
        ("php", r"<\?php|\$\w+ ?= ?[^=]|\$this->|\becho ['\x22$]", 5),
        ("ruby", r"(?m)^\s*(?:def \w+[?!]?(?:\(.*\))?$|end$|require ['\x22]|puts )|\bdo \|\w+\|", 3),
        ("kotlin", r"\bfun \w+\(|\bval \w+(?:: \w+)? =|\bdata class ", 4),
        ("swift", r"\bfunc \w+\(.*\) (?:-> \w+ )?\{|\bguard let |\bif let \w+ =|import (?:SwiftUI|UIKit|Foundation)", 5),
        ("sql", r"(?is)\bselect\s+(?:distinct\s+)?[\w.*()`\x22]+(?:\s+as\s+\w+)?(?:\s*,\s*[\w.*()`\x22]+(?:\s+as\s+\w+)?)*\s+from\s+[\w.`\x22\[]+|\binsert into\b .+\bvalues\b|\bcreate (?:table|index|view)\b|\bupdate \w+ set\b|\bdelete from\b", 7),
        ("css", r"(?m)^\s*[.#@:]?[\w-][\w\s.#:>,()\[\]='-]*\{\s*$|^\s*(?:--)?[a-z-]+: [^;{}]+;\s*$|@media|@import", 3),
        ("html", r"(?i)<!doctype html|<(?:html|head|body|div|span|script|section|button|table|ul|p|a|h[1-6])(?:\s[^>]*)?>[\s\S]*?</|<(?:img|input|link|meta)\s[^>]+>", 7),
        ("shell", r"(?m)^#!/(?:usr/)?bin/(?:env )?(?:ba|z)?sh|^\s*\$ \w|^\s*(?:sudo |npm |npx |yarn |pnpm |git |cargo |docker |kubectl |pip3? |apt(?:-get)? |brew |curl |cd |mkdir |chmod |export \w+=)\S", 5),
        ("powershell", r"(?i)\b(?:Get|Set|New|Remove|Write|Start|Stop|Invoke)-[A-Z]\w+|\$env:|\$PSScriptRoot|\bparam\(", 5),
        ("yaml", r"(?m)^[\w-]+:\s*$|^\s*- [\w-]+: \S|^\s{2,}[\w-]+: \S", 2),
        ("toml", r"(?m)^\[{1,2}[\w.-]+\]{1,2}$|^[\w-]+ = (?:\x22|\[|\{|\d|true|false)", 3),
        ("dockerfile", r"(?m)^(?:FROM \S+(?::\S+)?(?: AS \w+)?$|RUN |COPY \S+ \S|ENTRYPOINT |CMD \[|WORKDIR /)", 4),
        ("diff", r"(?m)^diff --git |^@@ -\d+(?:,\d+)? \+\d+|^(?:---|\+\+\+) [ab]/", 7),
    ]
    .into_iter()
    .map(|(l, p, w)| Signal(l, Regex::new(p).expect("built-in pattern"), w))
    .collect()
});

const THRESHOLD: u32 = 6;

pub fn detect_language(text: &str) -> Option<&'static str> {
    let trimmed = text.trim();
    if trimmed.len() < 6 {
        return None;
    }
    if trimmed.starts_with(['{', '['])
        && trimmed.len() < 1_000_000
        && serde_json::from_str::<serde_json::Value>(trimmed).is_ok_and(|v| {
            v.as_object().map_or(
                v.as_array()
                    .is_some_and(|a| a.iter().any(|x| x.is_object() || x.is_string())),
                |o| !o.is_empty(),
            )
        })
    {
        return Some("json");
    }
    let end = (0..=trimmed.len().min(12_000))
        .rev()
        .find(|i| trimmed.is_char_boundary(*i))
        .unwrap_or(0);
    let sample = &trimmed[..end];

    let mut scores: Vec<(&'static str, u32)> = Vec::new();
    for Signal(lang, re, weight) in SIGNALS.iter() {
        let hits = re.find_iter(sample).take(3).count() as u32;
        if hits > 0 {
            match scores.iter_mut().find(|s| s.0 == *lang) {
                Some(s) => s.1 += hits * weight,
                None => scores.push((lang, hits * weight)),
            }
        }
    }
    let get = |l: &str| scores.iter().find(|s| s.0 == l).map_or(0, |s| s.1);
    // Supersets inherit their base language's evidence.
    let (js, ts, c, cpp) = (get("javascript"), get("typescript"), get("c"), get("cpp"));
    if ts > 0 {
        bump(&mut scores, "typescript", js);
    }
    if cpp > 0 {
        bump(&mut scores, "cpp", c);
    }
    let structure = structure_score(sample);
    let best = scores.iter().max_by_key(|s| s.1)?;
    // A lone weak signal in a sentence ("from X import Y") isn't code; punctuation settles it.
    (best.1 + structure >= THRESHOLD && (best.1 >= THRESHOLD || structure >= 2)).then_some(best.0)
}

fn bump(scores: &mut [(&'static str, u32)], lang: &str, by: u32) {
    if let Some(s) = scores.iter_mut().find(|s| s.0 == lang) {
        s.1 += by;
    }
}

fn structure_score(sample: &str) -> u32 {
    let lines: Vec<&str> = sample
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return 0;
    }
    let code_ends = lines
        .iter()
        .filter(|l| l.ends_with([';', '{', '}', ')', ',']) || l.ends_with("=>"))
        .count();
    let indented = lines
        .iter()
        .filter(|l| l.starts_with("  ") || l.starts_with('\t'))
        .count();
    let mut score = 0;
    if code_ends * 2 >= lines.len() {
        score += 2;
    }
    if lines.len() > 2 && indented * 3 >= lines.len() {
        score += 1;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_languages() {
        for (want, code) in [
            ("rust", "fn main() {\n    let mut x = 1;\n    println!(\"{x}\");\n}"),
            ("python", "def add(a, b):\n    return a + b\n\nprint(\"hi\")"),
            ("typescript", "export interface User {\n  id: number;\n  name: string;\n}"),
            ("javascript", "const total = items.reduce((a, b) => a + b, 0);\nconsole.log(total);"),
            ("java", "public class Main {\n  public static void main(String[] args) {\n    System.out.println(1);\n  }\n}"),
            ("csharp", "using System;\nnamespace App { class P { public int X { get; set; } } }"),
            ("cpp", "#include <iostream>\nint main() { std::cout << 1; }"),
            ("c", "#include <stdio.h>\nint main(void) { printf(\"hi\"); }"),
            ("go", "package main\n\nfunc main() {\n\tx := 1\n\tfmt.Println(x)\n}"),
            ("sql", "SELECT id, name FROM users WHERE age > 21 ORDER BY name;"),
            ("css", ".card {\n  color: #24372F;\n  padding: 8px;\n}"),
            ("html", "<div class=\"a\"><p>Hello</p></div>"),
            ("json", "{\"a\": 1, \"b\": [true]}"),
            ("shell", "git add -A\ngit commit -m \"x\""),
            ("shell", "npm install motion\nnpm run dev"),
            ("yaml", "services:\n  web:\n    image: nginx\n    ports:\n      - port: 80"),
            ("toml", "[package]\nname = \"x\"\nversion = \"1\""),
            ("diff", "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b"),
            ("php", "<?php\n$a = 1;\necho $a;"),
        ] {
            assert_eq!(detect_language(code), Some(want), "{code}");
        }
    }

    #[test]
    fn prose_is_not_code() {
        for t in [
            "Meeting moved to 3pm; please bring the report.",
            "Let me know if you want to select a gift from the list.",
            "Dear team,\n\nThanks for your work this week.\nSee you Monday,\nAsha",
            "Shopping: milk, eggs, bread",
            "[1] Smith et al., 2020",
            "I import goods from Italy and class them by size.",
            "Notes:\n- call the bank\n- book tickets",
        ] {
            assert_eq!(detect_language(t), None, "{t}");
        }
    }

    #[test]
    fn classifies_kinds() {
        let k = |s: &str| classify(s, false).kind;
        assert_eq!(k("#69B8AE"), Kind::Color);
        assert_eq!(k("https://github.com/LoganthP/IconMorph"), Kind::Url);
        assert_eq!(k("www.example.com/x"), Kind::Url);
        assert_eq!(k("see https://example.com for more"), Kind::Text);
        assert_eq!(k("javascript:alert(1)"), Kind::Text);
        assert_eq!(k("C:\\Users\\me"), Kind::Text);
        assert_eq!(classify("hello", true).kind, Kind::Rich);
        assert_eq!(
            classify("https://www.example.com/a/", false).title,
            "example.com/a"
        );
        assert_eq!(
            classify("\n\n  first line \nsecond", false).title,
            "first line"
        );
        assert_eq!(classify(&"é".repeat(300), false).title.chars().count(), 121);
    }
}

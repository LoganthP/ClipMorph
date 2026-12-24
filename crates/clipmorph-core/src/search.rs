//! Query parsing and search over the encrypted indexes.
//!
//! Text search widens in steps: whole words and prefixes (ranked by FTS5), then substrings, then
//! typo-tolerant matching. Each step runs only when the one before found little.

use crate::{
    classify::Kind,
    color::{self, delta_e, Rgb},
    Error, Result,
};
use regex::RegexBuilder;
use rusqlite::{types::Value, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use time::{macros::format_description, Date, OffsetDateTime, UtcOffset};

/// Text searches stop ranking here; the UI says "2,000+".
pub const MAX_HITS: usize = 2000;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub text: String,
    pub kinds: Vec<Kind>,
    pub tags: Vec<String>,
    pub apps: Vec<String>,
    pub language: Option<String>,
    pub collection_id: Option<i64>,
    /// Unix milliseconds, inclusive.
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub pinned: bool,
    pub favourite: bool,
    pub sort: Sort,
    /// Minutes east of UTC, so `after:2026-01-31` means the user's midnight.
    pub utc_offset_minutes: i32,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    /// Best match when there is text, otherwise newest.
    #[default]
    Auto,
    Newest,
    Oldest,
    MostUsed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchMode {
    All,
    Words,
    Contains,
    Similar,
}

pub struct Hits {
    pub ids: Vec<i64>,
    pub total: usize,
    pub capped: bool,
    pub mode: MatchMode,
    /// Terms to highlight.
    pub terms: Vec<String>,
}

impl Query {
    pub fn validate(&self) -> Result<()> {
        if self.text.len() > 1000
            || self.tags.len() > 50
            || self.apps.len() > 50
            || self.limit > 500
        {
            return Err(Error::Invalid("That search is too long.".into()));
        }
        Ok(())
    }

    /// Pulls `type:code tag:work is:pinned after:2026-01-31 …` out of the text.
    pub fn with_operators(mut self) -> Self {
        let mut rest = Vec::new();
        for token in tokenize(&self.text) {
            let Some((key, value)) = token.split_once(':').filter(|(_, v)| !v.is_empty()) else {
                rest.push(token);
                continue;
            };
            let value = value.trim_matches('"').to_string();
            match key.to_lowercase().as_str() {
                "type" | "kind" => match Kind::parse(&value) {
                    Some(k) => self.kinds.push(k),
                    None => rest.push(token),
                },
                "tag" => self.tags.push(value),
                "app" | "from" => self.apps.push(value),
                "lang" | "language" => self.language = Some(value.to_lowercase()),
                "is" if value.eq_ignore_ascii_case("pinned") => self.pinned = true,
                "is" if value.to_lowercase().starts_with("fav") => self.favourite = true,
                k @ ("after" | "before" | "on") => match parse_day(&value, self.utc_offset_minutes)
                {
                    Some(start) => {
                        const DAY: i64 = 86_400_000;
                        if k != "before" {
                            self.from = Some(start);
                        }
                        if k == "before" {
                            self.to = Some(start - 1);
                        } else if k == "on" {
                            self.to = Some(start + DAY - 1);
                        }
                    }
                    None => rest.push(token),
                },
                _ => rest.push(token),
            }
        }
        self.text = rest.join(" ");
        self
    }

    fn filters(&self) -> (String, Vec<Value>) {
        let mut sql = Vec::new();
        let mut args: Vec<Value> = Vec::new();
        if !self.kinds.is_empty() {
            sql.push(format!("c.kind IN ({})", marks(self.kinds.len())));
            args.extend(
                self.kinds
                    .iter()
                    .map(|k| Value::from(k.as_str().to_string())),
            );
        }
        for t in &self.tags {
            sql.push("EXISTS(SELECT 1 FROM clip_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.clip_id = c.id AND t.name = ?)".into());
            args.push(t.clone().into());
        }
        if !self.apps.is_empty() {
            sql.push(format!(
                "c.source_app COLLATE NOCASE IN ({})",
                marks(self.apps.len())
            ));
            args.extend(self.apps.iter().map(|a| Value::from(a.clone())));
        }
        if let Some(l) = &self.language {
            sql.push("c.language = ?".into());
            args.push(l.clone().into());
        }
        if let Some(f) = self.from {
            sql.push("c.captured_at >= ?".into());
            args.push(f.into());
        }
        if let Some(t) = self.to {
            sql.push("c.captured_at <= ?".into());
            args.push(t.into());
        }
        if self.pinned {
            sql.push("c.pinned = 1".into());
        }
        if self.favourite {
            sql.push("c.favourite = 1".into());
        }
        (sql.join(" AND "), args)
    }
}

pub fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}

fn parse_day(s: &str, offset_minutes: i32) -> Option<i64> {
    let offset = UtcOffset::from_whole_seconds(offset_minutes * 60).ok()?;
    let today = OffsetDateTime::now_utc().to_offset(offset).date();
    let date = match s.to_lowercase().as_str() {
        "today" => today,
        "yesterday" => today.previous_day()?,
        s => Date::parse(s, format_description!("[year]-[month]-[day]")).ok()?,
    };
    Some(date.midnight().assume_offset(offset).unix_timestamp() * 1000)
}

/// Splits on spaces but keeps `"quoted phrases"` (and `tag:"two words"`) together.
fn tokenize(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn terms_of(text: &str) -> Vec<String> {
    // Control characters can't be typed into the search box, and a NUL ends an FTS5 string early.
    tokenize(&text.replace(char::is_control, " "))
        .into_iter()
        .map(|t| t.trim_matches('"').trim().to_string())
        .filter(|t| !t.is_empty())
        .take(12)
        .collect()
}

/// User text is always quoted, so it can't inject FTS5 syntax.
fn fts_expression(terms: &[String]) -> Option<String> {
    let parts: Vec<String> = terms
        .iter()
        .filter(|t| t.chars().any(char::is_alphanumeric))
        .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" AND "))
}

fn trigrams(s: &str) -> Vec<String> {
    let c: Vec<char> = s.to_lowercase().chars().collect();
    let mut out: Vec<String> = c.windows(3).map(|w| w.iter().collect()).collect();
    out.sort();
    out.dedup();
    out
}

fn trigram_query(conn: &Connection, expr: &str, limit: usize) -> Result<Vec<i64>> {
    let mut st = conn.prepare_cached(
        "SELECT rowid FROM clips_tri WHERE clips_tri MATCH ?1 ORDER BY rowid DESC LIMIT ?2",
    )?;
    let rows = st.query_map((expr, limit as i64), |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn run(conn: &Connection, q: &Query) -> Result<Hits> {
    let q = q.clone().with_operators();
    q.validate()?;
    let (mut filter, mut args) = q.filters();
    if let Some(id) = q.collection_id {
        let (sql, more) = crate::organise::collection_filter(conn, id)?;
        if !filter.is_empty() {
            filter.push_str(" AND ");
        }
        filter.push_str(&sql);
        args.extend(more);
    }
    let limit = q.limit.clamp(1, 500);
    let terms = terms_of(&q.text);

    if terms.is_empty() {
        let clause = if filter.is_empty() {
            String::new()
        } else {
            format!("WHERE {filter}")
        };
        let order = match q.sort {
            Sort::Oldest => "c.captured_at, c.id",
            Sort::MostUsed => "c.use_count DESC, c.captured_at DESC",
            _ => "c.captured_at DESC, c.id DESC",
        };
        let total: i64 = if filter.is_empty() {
            conn.query_row("SELECT coalesce(sum(n), 0) FROM counters", [], |r| r.get(0))?
        } else {
            conn.prepare_cached(&format!("SELECT count(*) FROM clips c {clause}"))?
                .query_row(rusqlite::params_from_iter(&args), |r| r.get(0))?
        };
        args.push((limit as i64).into());
        args.push((q.offset as i64).into());
        let mut st = conn.prepare_cached(&format!(
            "SELECT c.id FROM clips c {clause} ORDER BY {order} LIMIT ? OFFSET ?"
        ))?;
        let ids = st
            .query_map(rusqlite::params_from_iter(&args), |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        return Ok(Hits {
            ids,
            total: total as usize,
            capped: false,
            mode: MatchMode::All,
            terms,
        });
    }

    let mut ids: Vec<i64> = Vec::new();
    let mut mode = MatchMode::Words;
    if let Some(c) = color::parse(&q.text) {
        ids.extend(clips_with_color(conn, c, 6.0)?);
    }
    if let Some(expr) = fts_expression(&terms) {
        let mut st = conn.prepare_cached(
            "SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?1
             ORDER BY bm25(clips_fts, 4.0, 1.0, 1.0, 3.0, 0.5), rowid DESC LIMIT ?2",
        )?;
        let rows = st.query_map((expr, MAX_HITS as i64), |r| r.get::<_, i64>(0))?;
        for id in rows {
            ids.push(id?);
        }
    }
    if ids.len() < 200 && terms.iter().all(|t| t.chars().count() >= 3) {
        let before = ids.len();
        ids.extend(contains(conn, &terms)?);
        if before == 0 && !ids.is_empty() {
            mode = MatchMode::Contains;
        }
    }
    let mut kept = dedupe_and_filter(conn, ids, &filter, &args)?;
    if kept.is_empty() {
        kept = dedupe_and_filter(conn, similar(conn, &terms)?, &filter, &args)?;
        if !kept.is_empty() {
            mode = MatchMode::Similar;
        }
    }
    let capped = kept.len() >= MAX_HITS;
    kept.truncate(MAX_HITS);
    match q.sort {
        Sort::Auto => {}
        Sort::Newest => kept.sort_by_key(|k| std::cmp::Reverse((k.1, k.0))),
        Sort::Oldest => kept.sort_by_key(|k| (k.1, k.0)),
        Sort::MostUsed => kept.sort_by_key(|k| std::cmp::Reverse((k.2, k.1))),
    }
    Ok(Hits {
        total: kept.len(),
        capped,
        mode,
        ids: kept
            .iter()
            .skip(q.offset)
            .take(limit)
            .map(|k| k.0)
            .collect(),
        terms,
    })
}

/// Keeps rank order; returns `(id, captured_at, use_count)`.
fn dedupe_and_filter(
    conn: &Connection,
    ids: Vec<i64>,
    filter: &str,
    args: &[Value],
) -> Result<Vec<(i64, i64, i64)>> {
    let mut seen = HashSet::new();
    let ids: Vec<i64> = ids.into_iter().filter(|i| seen.insert(*i)).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let and = if filter.is_empty() {
        String::new()
    } else {
        format!(" AND {filter}")
    };
    let list = serde_json::to_string(&ids).expect("numbers serialise");
    let mut st = conn.prepare_cached(&format!(
        "SELECT c.id, c.captured_at, c.use_count FROM clips c WHERE c.id IN (SELECT value FROM json_each(?)){and}"
    ))?;
    let all = std::iter::once(Value::from(list)).chain(args.iter().cloned());
    let found: HashMap<i64, (i64, i64)> = st
        .query_map(rusqlite::params_from_iter(all), |r| {
            Ok((r.get(0)?, (r.get(1)?, r.get(2)?)))
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(ids
        .into_iter()
        .filter_map(|id| found.get(&id).map(|(at, n)| (id, *at, *n)))
        .collect())
}

fn searchable_text(conn: &Connection, id: i64) -> Result<String> {
    Ok(conn
        .prepare_cached(
            "SELECT c.title || char(10) || c.body || char(10) || coalesce(o.text, '')
             FROM clips c LEFT JOIN clip_ocr o ON o.clip_id = c.id WHERE c.id = ?1",
        )?
        .query_row([id], |r| r.get::<_, String>(0))?)
}

fn contains(conn: &Connection, terms: &[String]) -> Result<Vec<i64>> {
    let expr: Vec<String> = terms
        .iter()
        .flat_map(|t| trigrams(t))
        .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
        .collect();
    let mut out = Vec::new();
    // The trigram index has no positions, so candidates are confirmed against the real text.
    for id in trigram_query(conn, &expr.join(" AND "), 600)? {
        let text = searchable_text(conn, id)?.to_lowercase();
        if terms.iter().all(|t| text.contains(&t.to_lowercase())) {
            out.push(id);
        }
    }
    Ok(out)
}

fn similar(conn: &Connection, terms: &[String]) -> Result<Vec<i64>> {
    let long: Vec<String> = terms
        .iter()
        .map(|t| t.to_lowercase())
        .filter(|t| t.chars().count() >= 4)
        .collect();
    if long.is_empty() {
        return Ok(vec![]);
    }
    let mut votes: HashMap<i64, u32> = HashMap::new();
    let grams: Vec<String> = long.iter().flat_map(|t| trigrams(t)).take(40).collect();
    for g in &grams {
        for id in trigram_query(conn, &format!("\"{}\"", g.replace('"', "\"\"")), 3000)? {
            *votes.entry(id).or_default() += 1;
        }
    }
    let mut candidates: Vec<(u32, i64)> = votes.into_iter().map(|(id, n)| (n, id)).collect();
    candidates.sort_by(|a, b| b.cmp(a));
    let mut out: Vec<(usize, i64)> = Vec::new();
    for (_, id) in candidates.into_iter().take(400) {
        let text = searchable_text(conn, id)?.to_lowercase();
        let words: HashSet<&str> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 3)
            .take(3000)
            .collect();
        let mut cost = 0;
        let ok = long.iter().all(|t| {
            let allowed = (t.chars().count() / 4).clamp(1, 3);
            match words.iter().map(|w| edit_distance(t, w, allowed)).min() {
                Some(d) if d <= allowed => {
                    cost += d;
                    true
                }
                _ => false,
            }
        });
        if ok {
            out.push((cost, id));
        }
    }
    out.sort_by_key(|(c, id)| (*c, std::cmp::Reverse(*id)));
    Ok(out.into_iter().map(|o| o.1).collect())
}

/// Damerau–Levenshtein (adjacent swaps count once); gives up early once `max` is exceeded.
fn edit_distance(a: &str, b: &str, max: usize) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    let mut before: Vec<usize> = vec![0; b.len() + 1];
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let sub = prev[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            cur[j] = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                cur[j] = cur[j].min(before[j - 2] + 1);
            }
        }
        if cur.iter().min().is_some_and(|m| *m > max) {
            return max + 1;
        }
        before = std::mem::replace(&mut prev, cur);
    }
    prev[b.len()]
}

/// Clips containing a colour within `max` ΔE of the target, closest first.
pub fn clips_with_color(conn: &Connection, target: Rgb, max: f64) -> Result<Vec<i64>> {
    let lab = target.lab();
    let mut near: Vec<(f64, u32)> = distinct_colors(conn)?
        .into_iter()
        .map(|rgb| (delta_e(lab, Rgb::from_u32(rgb).lab()), rgb))
        .filter(|(d, _)| *d <= max)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut st = conn.prepare_cached(
        "SELECT clip_id FROM clip_colors WHERE rgb = ?1 ORDER BY weight DESC, clip_id DESC LIMIT 200",
    )?;
    let mut out = Vec::new();
    for (_, rgb) in near.into_iter().take(100) {
        for id in st.query_map([rgb], |r| r.get(0))? {
            out.push(id?);
        }
    }
    Ok(out)
}

pub fn distinct_colors(conn: &Connection) -> Result<Vec<u32>> {
    let mut st = conn.prepare_cached("SELECT DISTINCT rgb FROM clip_colors")?;
    let rows = st.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Highlight markers. They are control characters, so they can't be confused with content, and the
/// UI turns them into elements instead of HTML.
pub const MARK_START: char = '\u{1}';
pub const MARK_END: char = '\u{2}';

/// A short excerpt around the first match, with every match marked. `None` when nothing matches.
pub fn snippet(text: &str, terms: &[String]) -> Option<String> {
    let alternatives: Vec<String> = terms.iter().map(|t| regex::escape(t)).collect();
    let re = RegexBuilder::new(&alternatives.join("|"))
        .case_insensitive(true)
        .build()
        .ok()?;
    let first = re.find(text)?;
    let start = text[..first.start()]
        .char_indices()
        .rev()
        .nth(60)
        .map_or(0, |(i, _)| i);
    let window: String = text[start..]
        .chars()
        .take(280)
        .filter(|c| *c != MARK_START && *c != MARK_END)
        .collect();
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    let mut at = 0;
    for m in re.find_iter(&window) {
        out.push_str(&window[at..m.start()]);
        out.push(MARK_START);
        out.push_str(m.as_str());
        out.push(MARK_END);
        at = m.end();
    }
    out.push_str(&window[at..]);
    Some(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub kind: &'static str,
    pub value: String,
}

pub fn suggest(conn: &Connection, prefix: &str) -> Result<Vec<Suggestion>> {
    let p = prefix.trim().to_lowercase();
    let mut out: Vec<Suggestion> = Vec::new();
    let mut add = |kind: &'static str, sql: &str, arg: String, limit: i64| -> Result<()> {
        let mut st = conn.prepare_cached(sql)?;
        let rows = st.query_map((arg, limit), |r| r.get::<_, String>(0))?;
        for v in rows {
            let value = v?;
            if !out.iter().any(|s| s.value.eq_ignore_ascii_case(&value)) {
                out.push(Suggestion { kind, value });
            }
        }
        Ok(())
    };
    let like = format!("{}%", p.replace(['%', '_', '\\'], ""));
    add(
        "recent",
        "SELECT query FROM recent_searches WHERE lower(query) LIKE ?1 ORDER BY at DESC LIMIT ?2",
        like.clone(),
        if p.is_empty() { 8 } else { 3 },
    )?;
    if p.is_empty() || p.len() > 60 {
        return Ok(out);
    }
    add(
        "tag",
        "SELECT name FROM tags WHERE lower(name) LIKE ?1 ORDER BY name LIMIT ?2",
        like.clone(),
        3,
    )?;
    add(
        "collection",
        "SELECT name FROM collections WHERE lower(name) LIKE ?1 ORDER BY name LIMIT ?2",
        like,
        3,
    )?;
    let last = p
        .split_whitespace()
        .next_back()
        .unwrap_or_default()
        .to_string();
    if last.chars().count() >= 2 {
        conn.execute_batch("CREATE VIRTUAL TABLE IF NOT EXISTS temp.vocabulary USING fts5vocab(main, clips_fts, 'row')")?;
        let mut st = conn.prepare_cached(
            "SELECT term FROM (SELECT term, doc FROM temp.vocabulary WHERE term >= ?1 AND term < ?1 || char(1114111) LIMIT 2000)
             WHERE length(term) BETWEEN 3 AND 40 AND term <> ?1 ORDER BY doc DESC LIMIT 5",
        )?;
        let rows = st.query_map([&last], |r| r.get::<_, String>(0))?;
        for term in rows {
            out.push(Suggestion {
                kind: "word",
                value: term?,
            });
        }
    }
    Ok(out)
}

pub fn remember(conn: &Connection, query: &str) -> Result<()> {
    let q = query.trim();
    if q.chars().count() < 2 || q.len() > 200 {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO recent_searches VALUES(?1, ?2) ON CONFLICT(query) DO UPDATE SET at = excluded.at",
        (q, crate::now_ms()),
    )?;
    conn.execute(
        "DELETE FROM recent_searches WHERE query NOT IN (SELECT query FROM recent_searches ORDER BY at DESC LIMIT 20)",
        [],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operators_are_parsed_and_unknown_ones_stay_text() {
        let q = Query {
            text: r#"type:code tag:"side project" is:pinned after:2026-01-31 fn main http://x.dev type:nonsense"#.into(),
            ..Default::default()
        }
        .with_operators();
        assert_eq!(q.kinds, [Kind::Code]);
        assert_eq!(q.tags, ["side project"]);
        assert!(q.pinned);
        assert_eq!(q.from, Some(1_769_817_600_000));
        assert_eq!(q.text, "fn main http://x.dev type:nonsense");
        assert_eq!(
            parse_day("2026-01-31", 330),
            Some(1_769_817_600_000 - 330 * 60_000)
        );
    }

    #[test]
    fn fts_input_is_always_quoted() {
        let t = terms_of(r#"a" OR b* NEAR( "exact phrase""#);
        let e = fts_expression(&t).unwrap();
        assert_eq!(e.matches('"').count() % 2, 0);
        assert!(fts_expression(&["--".into()]).is_none());
    }

    #[test]
    fn typo_distance() {
        assert_eq!(edit_distance("clipboard", "clipbaord", 2), 1);
        assert_eq!(edit_distance("clipboard", "clpboard", 2), 1);
        assert!(edit_distance("clipboard", "keyboard", 2) > 2);
    }

    #[test]
    fn snippets_mark_matches_safely() {
        let s = snippet(
            &format!("{} Größe <b>Clip</b> clip", "x ".repeat(80)),
            &["clip".into(), "größe".into()],
        )
        .unwrap();
        assert!(s.starts_with('…'));
        assert_eq!(s.matches(MARK_START).count(), 3);
        assert!(s.contains("<b>"));
        assert!(snippet("nothing", &["zzz".into()]).is_none());
    }
}

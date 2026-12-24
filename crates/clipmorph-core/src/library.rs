//! Reading and changing saved clips.

use crate::{
    classify::Kind,
    color::{self, delta_e, ColorInfo, Rgb},
    imaging,
    organise::{self, Tag},
    search::{self, marks, MatchMode, Query},
    Engine, Error, Result, Settings,
};
use clipmorph_platform::WriteRequest;
use rusqlite::{types::Value, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

const PREVIEW_CHARS: usize = 420;
/// How much of a clip is searchable. Longer clips are stored whole but indexed up to here.
const INDEX_CHARS: usize = 200_000;
const TRIGRAM_CHARS: usize = 20_000;
pub const MAX_BULK: usize = 5000;

pub(crate) struct NewClip {
    pub uid: String,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub html: Option<String>,
    pub language: Option<String>,
    pub mime: &'static str,
    pub byte_length: i64,
    pub size: Option<(u32, u32)>,
    pub phash: Option<u64>,
    pub fingerprint: [u8; 32],
    pub created_at: i64,
    pub captured_at: i64,
    pub copy_count: i64,
    pub use_count: i64,
    pub source_app: Option<String>,
    pub pinned: bool,
    pub favourite: bool,
    pub collection_id: Option<i64>,
    pub sensitivity: String,
    pub ocr_state: &'static str,
    pub ocr: Option<(String, String, bool)>,
    pub colors: Vec<(Rgb, f32, &'static str)>,
    pub image: Option<(Vec<u8>, Vec<u8>)>,
}

impl NewClip {
    pub fn new(fingerprint: [u8; 32]) -> Self {
        let now = crate::now_ms();
        Self {
            uid: uuid::Uuid::new_v4().to_string(),
            kind: Kind::Text,
            title: String::new(),
            body: String::new(),
            html: None,
            language: None,
            mime: "text/plain",
            byte_length: 0,
            size: None,
            phash: None,
            fingerprint,
            created_at: now,
            captured_at: now,
            copy_count: 1,
            use_count: 0,
            source_app: None,
            pinned: false,
            favourite: false,
            collection_id: None,
            sensitivity: "safe".into(),
            ocr_state: "none",
            ocr: None,
            colors: vec![],
            image: None,
        }
    }
}

pub(crate) fn insert(conn: &mut Connection, c: NewClip) -> Result<i64> {
    let tx = conn.transaction()?;
    let id = insert_in(&tx, c)?;
    tx.commit()?;
    Ok(id)
}

pub(crate) fn insert_in(tx: &Connection, c: NewClip) -> Result<i64> {
    tx.prepare_cached(
        "INSERT INTO clips(uid, kind, title, body, html, language, mime, byte_length, width, height, phash,
           fingerprint, created_at, captured_at, copy_count, use_count, source_app, pinned, favourite,
           collection_id, sensitivity, ocr_state)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)",
    )?
    .execute(rusqlite::params![
        c.uid,
        c.kind.as_str(),
        c.title,
        c.body,
        c.html,
        c.language,
        c.mime,
        c.byte_length,
        c.size.map(|s| s.0),
        c.size.map(|s| s.1),
        c.phash.map(|h| h as i64),
        c.fingerprint.as_slice(),
        c.created_at,
        c.captured_at,
        c.copy_count,
        c.use_count,
        c.source_app,
        c.pinned,
        c.favourite,
        c.collection_id,
        c.sensitivity,
        if c.ocr.is_some() { "done" } else { c.ocr_state },
    ])?;
    let id = tx.last_insert_rowid();
    if let Some((png, thumb)) = c.image {
        tx.prepare_cached("INSERT INTO clip_images VALUES(?1, ?2, ?3)")?
            .execute((id, png, thumb))?;
    }
    for (rgb, weight, origin) in c.colors {
        tx.prepare_cached("INSERT OR IGNORE INTO clip_colors VALUES(?1, ?2, ?3, ?4)")?
            .execute((id, rgb.to_u32(), weight, origin))?;
    }
    let ocr = c.ocr.as_ref().map(|o| o.0.as_str()).unwrap_or_default();
    tx.prepare_cached("INSERT INTO clips_fts(rowid, title, body, ocr, tags, source) VALUES(?1, ?2, ?3, ?4, '', ?5)")?
        .execute((id, &c.title, head(&c.body, INDEX_CHARS), head(ocr, INDEX_CHARS), c.source_app.as_deref().unwrap_or("")))?;
    tx.prepare_cached("INSERT INTO clips_tri(rowid, text) VALUES(?1, ?2)")?
        .execute((id, trigram_text(&c.title, &c.body, ocr)))?;
    if let Some((text, engine, masked)) = c.ocr {
        tx.execute(
            "INSERT INTO clip_ocr VALUES(?1, ?2, ?3, ?4)",
            (id, text, engine, masked),
        )?;
    }
    Ok(id)
}

fn head(s: &str, chars: usize) -> &str {
    s.char_indices().nth(chars).map_or(s, |(i, _)| &s[..i])
}

fn trigram_text(title: &str, body: &str, ocr: &str) -> String {
    format!(
        "{title}\n{}\n{}",
        head(body, TRIGRAM_CHARS),
        head(ocr, TRIGRAM_CHARS)
    )
}

pub(crate) fn store_ocr(
    conn: &mut Connection,
    id: i64,
    text: &str,
    engine: &str,
    masked: bool,
) -> Result<()> {
    let tx = conn.transaction()?;
    let title: String =
        tx.query_row("SELECT title FROM clips WHERE id = ?1", [id], |r| r.get(0))?;
    tx.execute(
        "INSERT OR REPLACE INTO clip_ocr VALUES(?1, ?2, ?3, ?4)",
        (id, text, engine, masked),
    )?;
    tx.execute(
        "UPDATE clips SET ocr_state = 'done', sensitivity = CASE WHEN ?2 THEN 'flagged' ELSE sensitivity END WHERE id = ?1",
        (id, masked),
    )?;
    tx.execute(
        "UPDATE clips_fts SET ocr = ?2 WHERE rowid = ?1",
        (id, head(text, INDEX_CHARS)),
    )?;
    tx.execute("DELETE FROM clips_tri WHERE rowid = ?1", [id])?;
    tx.execute(
        "INSERT INTO clips_tri(rowid, text) VALUES(?1, ?2)",
        (id, trigram_text(&title, "", text)),
    )?;
    tx.commit()?;
    Ok(())
}

/// Removes expired clips. Pinned, favourite and collected clips are kept on purpose.
pub(crate) fn apply_retention(conn: &mut Connection, s: &Settings, now: i64) -> Result<usize> {
    const FREE: &str = "pinned = 0 AND favourite = 0 AND collection_id IS NULL";
    let tx = conn.transaction()?;
    let mut removed = 0;
    if s.retention_days > 0 {
        removed += tx.execute(
            &format!("DELETE FROM clips WHERE {FREE} AND captured_at < ?1"),
            [now - s.retention_days as i64 * 86_400_000],
        )?;
    }
    if s.retention_clips > 0 {
        let total: i64 =
            tx.query_row("SELECT coalesce(sum(n), 0) FROM counters", [], |r| r.get(0))?;
        let extra = total - s.retention_clips as i64;
        if extra > 0 {
            removed += tx.execute(
                &format!("DELETE FROM clips WHERE id IN (SELECT id FROM clips WHERE {FREE} ORDER BY captured_at LIMIT ?1)"),
                [extra],
            )?;
        }
    }
    if s.retention_mb > 0 {
        let total: i64 = tx.query_row("SELECT coalesce(sum(bytes), 0) FROM counters", [], |r| {
            r.get(0)
        })?;
        let extra = total - s.retention_mb as i64 * 1_048_576;
        if extra > 0 {
            removed += tx.execute(
                &format!(
                    "DELETE FROM clips WHERE id IN (SELECT id FROM (
                       SELECT id, sum(byte_length) OVER (ORDER BY captured_at, id) - byte_length AS before
                       FROM clips WHERE {FREE}) WHERE before < ?1)"
                ),
                [extra],
            )?;
        }
    }
    tx.commit()?;
    if removed > 0 {
        conn.execute_batch("PRAGMA incremental_vacuum(2000)")?;
    }
    Ok(removed)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipSummary {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub preview: String,
    pub language: Option<String>,
    pub byte_length: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub created_at: i64,
    pub captured_at: i64,
    pub copy_count: i64,
    pub use_count: i64,
    pub source_app: Option<String>,
    pub pinned: bool,
    pub favourite: bool,
    pub collection_id: Option<i64>,
    pub sensitivity: String,
    pub ocr_state: String,
    pub has_html: bool,
    pub tags: Vec<TagRef>,
    pub colors: Vec<String>,
    /// Excerpt with matches between \u{1} and \u{2}; only in search results.
    pub snippet: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct TagRef {
    pub name: String,
    pub color: String,
}

const SUMMARY_COLUMNS: &str = "c.id, c.kind, c.title, substr(c.body, 1, 420), c.language, c.byte_length, c.width, c.height,
    c.created_at, c.captured_at, c.copy_count, c.use_count, c.source_app, c.pinned, c.favourite, c.collection_id,
    c.sensitivity, c.ocr_state, c.html IS NOT NULL";

fn summary(r: &Row) -> rusqlite::Result<ClipSummary> {
    Ok(ClipSummary {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        preview: r.get(3)?,
        language: r.get(4)?,
        byte_length: r.get(5)?,
        width: r.get(6)?,
        height: r.get(7)?,
        created_at: r.get(8)?,
        captured_at: r.get(9)?,
        copy_count: r.get(10)?,
        use_count: r.get(11)?,
        source_app: r.get(12)?,
        pinned: r.get(13)?,
        favourite: r.get(14)?,
        collection_id: r.get(15)?,
        sensitivity: r.get(16)?,
        ocr_state: r.get(17)?,
        has_html: r.get(18)?,
        tags: vec![],
        colors: vec![],
        snippet: None,
    })
}

/// Loads summaries in the order of `ids`.
fn summaries(conn: &Connection, ids: &[i64]) -> Result<Vec<ClipSummary>> {
    let mut out = Vec::with_capacity(ids.len());
    let mut row = conn.prepare_cached(&format!(
        "SELECT {SUMMARY_COLUMNS} FROM clips c WHERE c.id = ?1"
    ))?;
    let mut tags = conn.prepare_cached(
        "SELECT t.name, t.color FROM clip_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.clip_id = ?1 ORDER BY t.name",
    )?;
    let mut colors = conn.prepare_cached(
        "SELECT rgb FROM clip_colors WHERE clip_id = ?1 ORDER BY weight DESC LIMIT 6",
    )?;
    for id in ids {
        let Some(mut c) = row.query_row([id], summary).optional()? else {
            continue;
        };
        c.tags = tags
            .query_map([id], |r| {
                Ok(TagRef {
                    name: r.get(0)?,
                    color: r.get(1)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        c.colors = colors
            .query_map([id], |r| r.get::<_, u32>(0).map(|v| Rgb::from_u32(v).hex()))?
            .collect::<std::result::Result<_, _>>()?;
        out.push(c);
    }
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub items: Vec<ClipSummary>,
    pub total: usize,
    pub capped: bool,
    pub mode: MatchMode,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipDetail {
    pub summary: ClipSummary,
    pub body: String,
    /// The body was cut for display; copying still uses all of it.
    pub truncated: bool,
    pub html: Option<String>,
    pub ocr_text: Option<String>,
    pub ocr_masked: bool,
    pub palette: Vec<PaletteColor>,
    pub near_duplicates: Vec<ClipSummary>,
}

#[derive(Serialize)]
pub struct PaletteColor {
    #[serde(flatten)]
    pub info: ColorInfo,
    pub weight: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub total: i64,
    pub text: i64,
    pub code: i64,
    pub images: i64,
    pub urls: i64,
    pub colors: i64,
    pub pinned: i64,
    pub storage_bytes: u64,
    pub oldest_at: Option<i64>,
    pub recent: Vec<ClipSummary>,
    pub frequent: Vec<ClipSummary>,
    pub pinned_clips: Vec<ClipSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorHit {
    #[serde(flatten)]
    pub info: ColorInfo,
    pub clips: i64,
    pub from_images: bool,
    pub distance: Option<f64>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CopyAs {
    Original,
    PlainText,
    OcrText,
}

const MAX_DISPLAY_CHARS: usize = 200_000;

fn check_ids(ids: &[i64]) -> Result<()> {
    if ids.is_empty() || ids.len() > MAX_BULK {
        return Err(Error::Invalid(format!(
            "Select between 1 and {MAX_BULK} clips."
        )));
    }
    Ok(())
}

impl Engine {
    pub fn search(&self, q: &Query) -> Result<Page> {
        self.with(|v| {
            let hits = search::run(&v.conn, q)?;
            let mut items = summaries(&v.conn, &hits.ids)?;
            if !hits.terms.is_empty() {
                let mut text = v.conn.prepare_cached(
                    "SELECT substr(c.body, 1, 200000), o.text FROM clips c LEFT JOIN clip_ocr o ON o.clip_id = c.id WHERE c.id = ?1",
                )?;
                for item in &mut items {
                    let (body, ocr): (String, Option<String>) = text.query_row([item.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
                    item.snippet = search::snippet(&body, &hits.terms)
                        .or_else(|| ocr.and_then(|o| search::snippet(&o, &hits.terms)));
                }
            }
            Ok(Page {
                items,
                total: hits.total,
                capped: hits.capped,
                mode: hits.mode,
            })
        })
    }

    pub fn suggest(&self, prefix: &str) -> Result<Vec<search::Suggestion>> {
        self.with(|v| search::suggest(&v.conn, prefix))
    }

    pub fn remember_search(&self, query: &str) -> Result<()> {
        // Private Mode promises no new traces, and a search can be as revealing as a clip.
        if self.settings().private_mode {
            return Ok(());
        }
        self.with(|v| search::remember(&v.conn, query))
    }

    pub fn clear_recent_searches(&self) -> Result<()> {
        self.with(|v| {
            Ok(v.conn
                .execute("DELETE FROM recent_searches", [])
                .map(|_| ())?)
        })
    }

    pub fn overview(&self) -> Result<Overview> {
        let storage_bytes = self.storage_bytes();
        self.with(|v| {
            let c = &v.conn;
            let mut counts = std::collections::HashMap::<String, i64>::new();
            let mut st = c.prepare_cached("SELECT kind, n FROM counters")?;
            for row in st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
                let (k, n) = row?;
                counts.insert(k, n);
            }
            let n = |k: &str| counts.get(k).copied().unwrap_or(0);
            let ids = |sql: &str| -> Result<Vec<i64>> {
                let mut st = c.prepare_cached(sql)?;
                let rows = st.query_map([], |r| r.get(0))?;
                Ok(rows.collect::<std::result::Result<_, _>>()?)
            };
            Ok(Overview {
                total: counts.values().sum(),
                text: n("text") + n("rich"),
                code: n("code"),
                images: n("image"),
                urls: n("url"),
                colors: c.query_row("SELECT count(DISTINCT rgb) FROM clip_colors", [], |r| r.get(0))?,
                pinned: c.query_row("SELECT count(*) FROM clips WHERE pinned = 1", [], |r| r.get(0))?,
                storage_bytes,
                oldest_at: c.query_row("SELECT min(captured_at) FROM clips", [], |r| r.get(0))?,
                recent: summaries(c, &ids("SELECT id FROM clips ORDER BY captured_at DESC, id DESC LIMIT 7")?)?,
                frequent: summaries(c, &ids("SELECT id FROM clips WHERE use_count > 0 ORDER BY use_count DESC, last_used_at DESC LIMIT 5")?)?,
                pinned_clips: summaries(c, &ids("SELECT id FROM clips WHERE pinned = 1 ORDER BY captured_at DESC LIMIT 6")?)?,
            })
        })
    }

    pub fn clip(&self, id: i64) -> Result<ClipDetail> {
        self.with(|v| {
            let c = &v.conn;
            let summary = summaries(c, &[id])?.pop().ok_or(Error::NotFound)?;
            let (body, html, phash): (String, Option<String>, Option<i64>) = c.query_row(
                "SELECT body, html, phash FROM clips WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let ocr: Option<(String, bool)> = c
                .query_row(
                    "SELECT text, masked FROM clip_ocr WHERE clip_id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let mut st = c.prepare_cached(
                "SELECT rgb, weight FROM clip_colors WHERE clip_id = ?1 ORDER BY weight DESC",
            )?;
            let palette = st
                .query_map([id], |r| {
                    Ok(PaletteColor {
                        info: Rgb::from_u32(r.get(0)?).info(),
                        weight: r.get(1)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
            let near = match phash {
                Some(h) => near_duplicates(c, id, h as u64, summary.width, summary.height)?,
                None => vec![],
            };
            let shown = head(&body, MAX_DISPLAY_CHARS);
            Ok(ClipDetail {
                truncated: shown.len() < body.len(),
                body: shown.to_string(),
                html,
                ocr_masked: ocr.as_ref().is_some_and(|o| o.1),
                ocr_text: ocr.map(|o| o.0),
                palette,
                near_duplicates: summaries(c, &near)?,
                summary,
            })
        })
    }

    pub fn thumbnail(&self, id: i64) -> Result<Vec<u8>> {
        self.with(|v| {
            Ok(v.conn
                .prepare_cached("SELECT thumb FROM clip_images WHERE clip_id = ?1")?
                .query_row([id], |r| r.get(0))?)
        })
    }

    pub fn full_image(&self, id: i64) -> Result<Vec<u8>> {
        self.with(|v| {
            Ok(v.conn.query_row(
                "SELECT png FROM clip_images WHERE clip_id = ?1",
                [id],
                |r| r.get(0),
            )?)
        })
    }

    pub fn copy_clip(&self, id: i64, how: CopyAs) -> Result<()> {
        let (kind, body, html): (String, String, Option<String>) = self.with(|v| {
            Ok(v.conn.query_row(
                "SELECT kind, body, html FROM clips WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })?;
        let request = match how {
            CopyAs::OcrText => WriteRequest::Text(self.with(|v| {
                Ok(v.conn
                    .query_row("SELECT text FROM clip_ocr WHERE clip_id = ?1", [id], |r| {
                        r.get(0)
                    })?)
            })?),
            _ if kind == "image" => {
                WriteRequest::Image(imaging::decode_png(&self.full_image(id)?)?)
            }
            CopyAs::Original if html.is_some() => WriteRequest::Html {
                html: html.unwrap_or_default(),
                plain: body,
            },
            _ => WriteRequest::Text(body),
        };
        self.write_clipboard(request)?;
        self.with(|v| {
            v.conn.execute(
                "UPDATE clips SET use_count = use_count + 1, last_used_at = ?2 WHERE id = ?1",
                (id, crate::now_ms()),
            )?;
            Ok(())
        })
    }

    pub fn delete_clips(&self, ids: &[i64]) -> Result<usize> {
        check_ids(ids)?;
        self.with(|v| {
            let n = v.conn.execute(
                &format!("DELETE FROM clips WHERE id IN ({})", marks(ids.len())),
                rusqlite::params_from_iter(ids),
            )?;
            v.conn.execute_batch("PRAGMA incremental_vacuum(500)")?;
            Ok(n)
        })
    }

    /// Deletes every clip (or every clip that isn't pinned or a favourite) and compacts the file.
    pub fn clear_history(&self, keep_pinned: bool) -> Result<usize> {
        let _ = self.cancel_ocr(None);
        self.with(|v| {
            let tx = v.conn.transaction()?;
            let n = tx.execute(
                if keep_pinned {
                    "DELETE FROM clips WHERE pinned = 0 AND favourite = 0"
                } else {
                    "DELETE FROM clips"
                },
                [],
            )?;
            tx.execute("DELETE FROM recent_searches", [])?;
            tx.commit()?;
            v.conn.execute_batch(
                "INSERT INTO clips_fts(clips_fts) VALUES('optimize');
                 INSERT INTO clips_tri(clips_tri) VALUES('optimize');
                 VACUUM; PRAGMA wal_checkpoint(TRUNCATE);",
            )?;
            Ok(n)
        })
    }

    pub fn set_flag(&self, ids: &[i64], flag: &str, on: bool) -> Result<()> {
        check_ids(ids)?;
        let column = match flag {
            "pinned" => "pinned",
            "favourite" => "favourite",
            _ => return Err(Error::Invalid("Unknown flag.".into())),
        };
        self.with(|v| {
            let mut args: Vec<Value> = vec![(on as i64).into()];
            args.extend(ids.iter().map(|i| Value::from(*i)));
            v.conn.execute(
                &format!(
                    "UPDATE clips SET {column} = ? WHERE id IN ({})",
                    marks(ids.len())
                ),
                rusqlite::params_from_iter(args),
            )?;
            Ok(())
        })
    }

    // ---------------------------------------------------------------- organisation

    pub fn collections(&self) -> Result<Vec<organise::Collection>> {
        self.with(|v| organise::collections(&v.conn))
    }
    pub fn save_collection(
        &self,
        id: Option<i64>,
        input: &organise::CollectionInput,
    ) -> Result<i64> {
        self.with(|v| organise::save_collection(&mut v.conn, id, input))
    }
    pub fn delete_collection(&self, id: i64) -> Result<()> {
        self.with(|v| organise::delete_collection(&v.conn, id))
    }
    pub fn reorder_collections(&self, ids: &[i64]) -> Result<()> {
        self.with(|v| organise::reorder_collections(&mut v.conn, ids))
    }
    pub fn move_clips(&self, ids: &[i64], collection: Option<i64>) -> Result<usize> {
        check_ids(ids)?;
        self.with(|v| organise::move_clips(&mut v.conn, ids, collection))
    }
    pub fn tags(&self) -> Result<Vec<Tag>> {
        self.with(|v| organise::tags(&v.conn))
    }
    pub fn update_tag(&self, id: i64, name: &str, color: &str) -> Result<()> {
        self.with(|v| organise::update_tag(&v.conn, id, name, color))
    }
    pub fn delete_tag(&self, id: i64) -> Result<()> {
        self.with(|v| organise::delete_tag(&mut v.conn, id))
    }
    pub fn tag_clips(&self, ids: &[i64], name: &str, add: bool) -> Result<()> {
        check_ids(ids)?;
        self.with(|v| organise::tag_clips(&mut v.conn, ids, name, add))
    }
    pub fn source_apps(&self) -> Result<Vec<String>> {
        self.with(|v| {
            let mut st = v.conn.prepare_cached(
                "SELECT source_app FROM clips WHERE source_app IS NOT NULL GROUP BY source_app ORDER BY count(*) DESC LIMIT 100",
            )?;
            let rows = st.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<std::result::Result<_, _>>()?)
        })
    }

    // ---------------------------------------------------------------- colours

    /// All saved colours, or the ones close to `query` (a colour value or name).
    pub fn colors(&self, query: &str, tolerance: f64, images_only: bool) -> Result<Vec<ColorHit>> {
        let q = query.trim();
        let target = color::parse(q);
        let tolerance = tolerance.clamp(0.0, 50.0);
        self.with(|v| {
            let mut st = v.conn.prepare_cached(
                "SELECT rgb, count(*), max(origin = 'image'), max(clip_id) AS latest FROM clip_colors
                 WHERE ?1 = 0 OR origin = 'image' GROUP BY rgb ORDER BY latest DESC, sum(weight) DESC",
            )?;
            let rows = st.query_map([images_only], |r| {
                Ok((r.get::<_, u32>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?))
            })?;
            let lab = target.map(Rgb::lab);
            let word = q.to_lowercase().replace(' ', "");
            let mut out = Vec::new();
            for row in rows {
                let (rgb, clips, from_images) = row?;
                let c = Rgb::from_u32(rgb);
                let distance = lab.map(|l| delta_e(l, c.lab()));
                if distance.is_some_and(|d| d > tolerance) {
                    continue;
                }
                let info = c.info();
                if lab.is_none() && !word.is_empty() && !info.name.contains(&word)
                    && !info.hex.to_lowercase().contains(word.trim_start_matches('#'))
                {
                    continue;
                }
                out.push(ColorHit { info, clips, from_images, distance });
                if out.len() == 1000 && lab.is_none() {
                    break;
                }
            }
            if lab.is_some() {
                out.sort_by(|a, b| a.distance.unwrap_or(0.0).total_cmp(&b.distance.unwrap_or(0.0)));
                out.truncate(1000);
            }
            Ok(out)
        })
    }

    pub fn clips_with_color(&self, hex: &str) -> Result<Vec<ClipSummary>> {
        let c =
            color::parse(hex).ok_or_else(|| Error::Invalid("That isn't a valid colour.".into()))?;
        self.with(|v| {
            let mut ids = search::clips_with_color(&v.conn, c, 0.01)?;
            ids.truncate(50);
            summaries(&v.conn, &ids)
        })
    }
}

fn near_duplicates(
    conn: &Connection,
    id: i64,
    hash: u64,
    w: Option<u32>,
    h: Option<u32>,
) -> Result<Vec<i64>> {
    let ratio = |w: u32, h: u32| w as f64 / h.max(1) as f64;
    let own = ratio(w.unwrap_or(1), h.unwrap_or(1));
    let mut st = conn.prepare_cached(
        "SELECT id, phash, width, height FROM clips WHERE kind = 'image' AND phash IS NOT NULL AND id <> ?1",
    )?;
    let rows = st.query_map([id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)? as u64,
            r.get::<_, u32>(2)?,
            r.get::<_, u32>(3)?,
        ))
    })?;
    let mut near = Vec::new();
    for row in rows {
        let (other, ph, w, h) = row?;
        let d = (ph ^ hash).count_ones();
        if d <= imaging::NEAR_DUPLICATE && (ratio(w, h) / own).ln().abs() < 0.15 {
            near.push((d, other));
        }
    }
    near.sort();
    near.truncate(12);
    Ok(near.into_iter().map(|n| n.1).collect())
}

const _: () = assert!(PREVIEW_CHARS == 420, "keep SUMMARY_COLUMNS in step");

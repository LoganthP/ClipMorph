//! Finished translations, kept inside the vault until the user deletes them.
//!
//! The same promises as for clips apply: nothing is written in Private Mode, and text that looks
//! like a secret is not kept.

use crate::{Engine, Error, Result};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// The oldest entries make room for new ones beyond this.
pub const KEEP: i64 = 1000;
const MAX_CHARS: usize = 100_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTranslation {
    pub source: String,
    pub result: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Translation {
    pub id: i64,
    pub source: String,
    pub result: String,
    pub from: String,
    pub to: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationPage {
    pub items: Vec<Translation>,
    pub total: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kept {
    Saved,
    /// History is switched off, or Private Mode is on.
    Off,
    LooksSecret,
}

/// Saving the same translation again moves it to the top instead of repeating it.
pub(crate) fn insert(conn: &Connection, t: &NewTranslation, at: i64) -> Result<()> {
    conn.prepare_cached(
        "DELETE FROM translations WHERE source = ?1 AND from_lang = ?2 AND to_lang = ?3",
    )?
    .execute((&t.source, &t.from, &t.to))?;
    conn.prepare_cached(
        "INSERT INTO translations(source, result, from_lang, to_lang, created_at) VALUES(?1, ?2, ?3, ?4, ?5)",
    )?
    .execute((&t.source, &t.result, &t.from, &t.to, at))?;
    conn.prepare_cached(
        "DELETE FROM translations WHERE id IN
         (SELECT id FROM translations ORDER BY created_at DESC, id DESC LIMIT -1 OFFSET ?1)",
    )?
    .execute([KEEP])?;
    Ok(())
}

impl Engine {
    pub fn save_translation(&self, t: NewTranslation) -> Result<Kept> {
        if t.source.trim().is_empty() || t.result.trim().is_empty() {
            return Err(Error::Invalid("There is nothing to save.".into()));
        }
        let code = |c: &str| {
            !c.is_empty()
                && c.len() <= 12
                && c.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        };
        if t.source.chars().count() > MAX_CHARS
            || t.result.chars().count() > MAX_CHARS
            || !code(&t.from)
            || !code(&t.to)
        {
            return Err(Error::Invalid("That translation can't be saved.".into()));
        }
        let s = self.settings();
        if s.private_mode || !s.keep_translations {
            return Ok(Kept::Off);
        }
        if s.protect_sensitive && (self.looks_secret(&t.source) || self.looks_secret(&t.result)) {
            return Ok(Kept::LooksSecret);
        }
        self.with(|v| {
            let tx = v.conn.transaction()?;
            insert(&tx, &t, crate::now_ms())?;
            tx.commit()?;
            Ok(Kept::Saved)
        })
    }

    /// Newest first. `search` matches either side, wherever it occurs.
    pub fn translations(&self, search: &str, offset: u32, limit: u32) -> Result<TranslationPage> {
        let like = format!(
            "%{}%",
            search
                .trim()
                .chars()
                .take(200)
                .collect::<String>()
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        const MATCH: &str = "source LIKE ?1 ESCAPE '\\' OR result LIKE ?1 ESCAPE '\\'";
        self.with(|v| {
            let total = v.conn.query_row(
                &format!("SELECT count(*) FROM translations WHERE {MATCH}"),
                [&like],
                |r| r.get(0),
            )?;
            let mut st = v.conn.prepare_cached(&format!(
                "SELECT id, source, result, from_lang, to_lang, created_at FROM translations
                 WHERE {MATCH} ORDER BY created_at DESC, id DESC LIMIT ?2 OFFSET ?3"
            ))?;
            let items = st
                .query_map((&like, limit.clamp(1, 100), offset), |r| {
                    Ok(Translation {
                        id: r.get(0)?,
                        source: r.get(1)?,
                        result: r.get(2)?,
                        from: r.get(3)?,
                        to: r.get(4)?,
                        created_at: r.get(5)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
            Ok(TranslationPage { items, total })
        })
    }

    pub fn delete_translations(&self, ids: &[i64]) -> Result<usize> {
        if ids.is_empty() || ids.len() as i64 > KEEP {
            return Err(Error::Invalid(format!(
                "Select between 1 and {KEEP} translations."
            )));
        }
        self.with(|v| {
            let tx = v.conn.transaction()?;
            let mut n = 0;
            for id in ids {
                n += tx
                    .prepare_cached("DELETE FROM translations WHERE id = ?1")?
                    .execute([id])?;
            }
            tx.commit()?;
            Ok(n)
        })
    }

    pub fn clear_translations(&self) -> Result<usize> {
        self.with(|v| Ok(v.conn.execute("DELETE FROM translations", [])?))
    }
}

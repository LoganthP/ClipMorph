//! SQLCipher connection setup and versioned migrations.
//!
//! Everything derived from a clip (text, FTS index, thumbnails, OCR, colours, tags, settings) lives
//! in this one encrypted file. SQLCipher encrypts and authenticates every page, including the WAL.

use crate::{crypto::Key, Error, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use zeroize::Zeroizing;

pub const MIGRATIONS: &[&str] = &[
    // 1: initial schema
    r#"
    CREATE TABLE collections(
      id INTEGER PRIMARY KEY,
      name TEXT NOT NULL COLLATE NOCASE UNIQUE,
      color TEXT NOT NULL DEFAULT '#69B8AE',
      position INTEGER NOT NULL DEFAULT 0,
      smart INTEGER NOT NULL DEFAULT 0,
      match_all INTEGER NOT NULL DEFAULT 1
    );
    CREATE TABLE collection_rules(
      id INTEGER PRIMARY KEY,
      collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
      field TEXT NOT NULL, op TEXT NOT NULL, value TEXT NOT NULL
    );
    CREATE TABLE clips(
      id INTEGER PRIMARY KEY,
      uid TEXT NOT NULL UNIQUE,
      kind TEXT NOT NULL,
      title TEXT NOT NULL,
      body TEXT NOT NULL DEFAULT '',
      html TEXT,
      language TEXT,
      mime TEXT NOT NULL,
      byte_length INTEGER NOT NULL,
      width INTEGER, height INTEGER,
      phash INTEGER,
      fingerprint BLOB NOT NULL UNIQUE,
      created_at INTEGER NOT NULL,
      captured_at INTEGER NOT NULL,
      copy_count INTEGER NOT NULL DEFAULT 1,
      use_count INTEGER NOT NULL DEFAULT 0,
      last_used_at INTEGER,
      source_app TEXT,
      pinned INTEGER NOT NULL DEFAULT 0,
      favourite INTEGER NOT NULL DEFAULT 0,
      collection_id INTEGER REFERENCES collections(id) ON DELETE SET NULL,
      sensitivity TEXT NOT NULL DEFAULT 'safe',
      ocr_state TEXT NOT NULL DEFAULT 'none'
    );
    CREATE INDEX clips_captured ON clips(captured_at DESC, id DESC);
    CREATE INDEX clips_kind ON clips(kind, captured_at DESC);
    CREATE INDEX clips_pinned ON clips(captured_at DESC) WHERE pinned = 1;
    CREATE INDEX clips_favourite ON clips(captured_at DESC) WHERE favourite = 1;
    CREATE INDEX clips_collection ON clips(collection_id, captured_at DESC);
    CREATE INDEX clips_used ON clips(use_count DESC) WHERE use_count > 0;
    CREATE TABLE clip_images(
      clip_id INTEGER PRIMARY KEY REFERENCES clips(id) ON DELETE CASCADE,
      png BLOB NOT NULL, thumb BLOB NOT NULL
    );
    CREATE TABLE clip_ocr(
      clip_id INTEGER PRIMARY KEY REFERENCES clips(id) ON DELETE CASCADE,
      text TEXT NOT NULL, engine TEXT NOT NULL, masked INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE clip_colors(
      clip_id INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
      rgb INTEGER NOT NULL, weight REAL NOT NULL, origin TEXT NOT NULL,
      PRIMARY KEY(clip_id, rgb)
    ) WITHOUT ROWID;
    CREATE INDEX clip_colors_rgb ON clip_colors(rgb);
    CREATE TABLE tags(
      id INTEGER PRIMARY KEY,
      name TEXT NOT NULL COLLATE NOCASE UNIQUE,
      color TEXT NOT NULL DEFAULT '#AFC6B2'
    );
    CREATE TABLE clip_tags(
      clip_id INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
      tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
      PRIMARY KEY(clip_id, tag_id)
    ) WITHOUT ROWID;
    CREATE INDEX clip_tags_tag ON clip_tags(tag_id);
    CREATE TABLE settings(key TEXT PRIMARY KEY, value BLOB NOT NULL);
    CREATE TABLE excluded_apps(name TEXT PRIMARY KEY COLLATE NOCASE);
    CREATE TABLE sensitive_rules(
      id INTEGER PRIMARY KEY, name TEXT NOT NULL, pattern TEXT NOT NULL,
      enabled INTEGER NOT NULL DEFAULT 1
    );
    CREATE TABLE recent_searches(query TEXT PRIMARY KEY, at INTEGER NOT NULL);
    -- Word index for ranking and prefixes; trigram index for substrings and typo tolerance.
    CREATE VIRTUAL TABLE clips_fts USING fts5(
      title, body, ocr, tags, source,
      tokenize = "unicode61 remove_diacritics 2 tokenchars '_'", prefix = '2 3');
    CREATE VIRTUAL TABLE clips_tri USING fts5(
      text, tokenize = 'trigram', content = '', contentless_delete = 1, detail = 'none');
    "#,
    // 2: counters kept by triggers, so the overview never scans the whole history
    r#"
    CREATE TABLE counters(kind TEXT PRIMARY KEY, n INTEGER NOT NULL, bytes INTEGER NOT NULL) WITHOUT ROWID;
    INSERT INTO counters SELECT kind, count(*), sum(byte_length) FROM clips GROUP BY kind;
    CREATE TRIGGER clips_count_add AFTER INSERT ON clips BEGIN
      INSERT INTO counters VALUES(new.kind, 1, new.byte_length)
        ON CONFLICT(kind) DO UPDATE SET n = n + 1, bytes = bytes + excluded.bytes;
    END;
    CREATE TRIGGER clips_count_del AFTER DELETE ON clips BEGIN
      UPDATE counters SET n = n - 1, bytes = bytes - old.byte_length WHERE kind = old.kind;
      DELETE FROM clips_fts WHERE rowid = old.id;
      DELETE FROM clips_tri WHERE rowid = old.id;
    END;
    "#,
    // 3: finished translations
    r#"
    CREATE TABLE translations(
      id INTEGER PRIMARY KEY,
      source TEXT NOT NULL, result TEXT NOT NULL,
      from_lang TEXT NOT NULL, to_lang TEXT NOT NULL,
      created_at INTEGER NOT NULL
    );
    CREATE INDEX translations_recent ON translations(created_at);
    "#,
];

pub fn open_file(path: &Path, key: &Key) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    // SQLCipher would otherwise print its own diagnostics to stderr on a wrong key.
    conn.execute_batch("PRAGMA cipher_log_level = NONE;")?;
    apply_key(&conn, "key", key)?;
    // The first read is what proves the key: a wrong key fails page authentication.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
        r.get::<_, i64>(0)
    })?;
    configure(&conn)?;
    // Only takes effect on a brand-new file; lets deleted space be given back gradually.
    conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(conn)
}

pub fn open_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    configure(&conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    // Temporary b-trees stay in memory: SQLite's temp files would not be encrypted.
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "secure_delete", "ON")?;
    conn.pragma_update(None, "trusted_schema", "OFF")?;
    conn.pragma_update(None, "cache_size", -16_000)?;
    conn.set_prepared_statement_cache_capacity(64);
    Ok(())
}

/// `verb` is `key` or `rekey`. The raw 256-bit key is passed directly, so SQLCipher's
/// passphrase KDF isn't involved.
pub fn apply_key(conn: &Connection, verb: &str, key: &Key) -> Result<()> {
    conn.execute_batch(&Zeroizing::new(format!(
        "PRAGMA {verb} = \"x'{}'\";",
        *hex(key)
    )))
    .map_err(Into::into)
}

pub fn hex(key: &Key) -> Zeroizing<String> {
    let mut out = String::with_capacity(64);
    for b in key.expose() {
        out.push(char::from_digit((b >> 4) as u32, 16).unwrap());
        out.push(char::from_digit((b & 15) as u32, 16).unwrap());
    }
    Zeroizing::new(out)
}

pub fn migrate(conn: &mut Connection) -> Result<()> {
    migrate_to(conn, MIGRATIONS.len())
}

pub(crate) fn migrate_to(conn: &mut Connection, target: usize) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL)",
    )?;
    let current: i64 = conn.query_row(
        "SELECT coalesce(max(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
    let current = usize::try_from(current).map_err(|_| Error::Corrupted)?;
    if current > MIGRATIONS.len() {
        return Err(Error::NewerSchema);
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().take(target).skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES(?1, ?2)",
            (i as i64 + 1, crate::now_ms()),
        )?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn really_is_sqlcipher_with_fts5() {
        let c = open_memory().unwrap();
        let v: String = c
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .unwrap();
        assert!(!v.is_empty());
        // CVE-2026-119375 is fixed in SQLite 3.54.0. SQLCipher bundles its own copy of SQLite, which
        // cargo-audit doesn't see, so the version that is really linked is checked here.
        assert!(
            rusqlite::version_number() >= 3_054_000,
            "{}",
            rusqlite::version()
        );
        println!("SQLCipher {v}, SQLite {}", rusqlite::version());
        c.execute_batch("CREATE VIRTUAL TABLE t USING fts5(x)")
            .unwrap();
    }

    #[test]
    fn migrating_an_older_vault_keeps_its_data() {
        let mut c = open_memory().unwrap();
        migrate_to(&mut c, 1).unwrap();
        c.execute(
            "INSERT INTO clips(uid,kind,title,mime,byte_length,fingerprint,created_at,captured_at)
             VALUES('u','text','t','text/plain',7,x'00',1,1)",
            [],
        )
        .unwrap();
        migrate(&mut c).unwrap();
        migrate(&mut c).unwrap(); // idempotent
        let (n, b): (i64, i64) = c
            .query_row("SELECT n, bytes FROM counters WHERE kind='text'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((n, b), (1, 7));
        c.execute("DELETE FROM clips", []).unwrap();
        let n: i64 = c
            .query_row("SELECT n FROM counters WHERE kind='text'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn refuses_a_vault_from_the_future() {
        let mut c = open_memory().unwrap();
        migrate(&mut c).unwrap();
        c.execute("INSERT INTO schema_migrations VALUES(999, 0)", [])
            .unwrap();
        assert!(matches!(migrate(&mut c), Err(Error::NewerSchema)));
    }
}

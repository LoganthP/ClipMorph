//! Encrypted backups.
//!
//! A backup is a copy of the vault under its own random key, streamed through XChaCha20-Poly1305
//! (STREAM construction, so chunks can't be reordered, dropped or truncated) with a key derived
//! from the backup passphrase by Argon2id. The intermediate copy on disk is itself encrypted, so
//! plaintext never touches the disk.
//!
//! Layout: `CLIPMORPH-BACKUP-1\n` · u32 header length · JSON header · 64 KiB sealed chunks.
//! The first chunk is the copy's database key; the rest is the database file.

use crate::{
    classify::Kind,
    color::Rgb,
    crypto::{self, KdfParams, Key},
    db,
    library::{self, NewClip},
    organise,
    vault::Vault,
    Engine, Error, Event, Result,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chacha20poly1305::{
    aead::{
        stream::{DecryptorBE32, EncryptorBE32},
        KeyInit, Payload,
    },
    XChaCha20Poly1305,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAGIC: &[u8] = b"CLIPMORPH-BACKUP-1\n";
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;

#[derive(Serialize, Deserialize)]
struct Header {
    kdf: KdfParams,
    salt: String,
    nonce: String,
    created_at: i64,
    app: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub added: usize,
    pub already_present: usize,
}

/// Removes its file when dropped, including on every error path.
struct TempFile(PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn sibling(path: &Path) -> Result<TempFile> {
    let dir = path
        .parent()
        .filter(|d| d.is_dir())
        .ok_or_else(|| Error::Io("folder not found".into()))?;
    Ok(TempFile(
        dir.join(format!(".clipmorph-{}.tmp", uuid::Uuid::new_v4())),
    ))
}

impl Engine {
    pub fn backup(&self, to: &Path, passphrase: &str, kdf: &KdfParams) -> Result<u64> {
        crypto::check_passphrase(passphrase)?;
        let copy = sibling(to)?;
        let partial = sibling(to)?;
        let copy_key = Key::random();
        self.with(|v| export(v, &copy.0, &copy_key))?;

        let salt: [u8; 16] = crypto::random();
        let nonce: [u8; 19] = crypto::random();
        let header = serde_json::to_vec(&Header {
            kdf: kdf.clone(),
            salt: B64.encode(salt),
            nonce: B64.encode(nonce),
            created_at: crate::now_ms(),
            app: env!("CARGO_PKG_VERSION").into(),
        })
        .expect("header serialises");
        let key = crypto::derive(passphrase, &salt, kdf)?;
        let mut stream =
            EncryptorBE32::from_aead(XChaCha20Poly1305::new(key.expose().into()), &nonce.into());
        let failed = |_| Error::Invalid("Encryption failed.".into());

        let mut out = BufWriter::new(File::create(&partial.0)?);
        out.write_all(MAGIC)?;
        out.write_all(&(header.len() as u32).to_le_bytes())?;
        out.write_all(&header)?;
        // The header is authenticated with the first chunk.
        out.write_all(
            &stream
                .encrypt_next(Payload {
                    msg: copy_key.expose(),
                    aad: &header,
                })
                .map_err(failed)?,
        )?;
        let mut input = File::open(&copy.0)?;
        let mut buf = vec![0u8; CHUNK];
        let mut len = fill(&mut input, &mut buf)?;
        loop {
            let mut next = vec![0u8; CHUNK];
            let next_len = if len == CHUNK {
                fill(&mut input, &mut next)?
            } else {
                0
            };
            if next_len == 0 {
                out.write_all(&stream.encrypt_last(&buf[..len]).map_err(failed)?)?;
                break;
            }
            out.write_all(&stream.encrypt_next(&buf[..len]).map_err(failed)?)?;
            (buf, len) = (next, next_len);
        }
        let file = out.into_inner().map_err(|e| Error::from(e.into_error()))?;
        file.sync_all()?;
        let size = file.metadata()?.len();
        drop(file);
        // The finished file appears in one step; an interrupted backup never looks complete.
        fs::rename(&partial.0, to)?;
        self.note(format!("backup-created {} KB", size / 1024));
        Ok(size)
    }

    /// Merges a backup into the open vault. Everything happens in one transaction: an interrupted
    /// or invalid restore changes nothing.
    pub fn restore(
        &self,
        from: &Path,
        passphrase: &str,
        scratch_dir: &Path,
    ) -> Result<RestoreReport> {
        let copy = TempFile(scratch_dir.join(format!(".clipmorph-{}.tmp", uuid::Uuid::new_v4())));
        let key = unpack(from, passphrase, &copy.0)?;
        let mut source = db::open_file(&copy.0, &key)
            .map_err(|_| Error::InvalidBackup("its contents are damaged."))?;
        source.pragma_update(None, "journal_mode", "DELETE")?;
        let ok: String = source.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
        if ok != "ok" {
            return Err(Error::InvalidBackup("its contents are damaged."));
        }
        db::migrate(&mut source)?;
        let report = self.with(|v| merge(v, &source))?;
        drop(source);
        self.reload_rules()?;
        self.note(format!("backup-restored {} clips", report.added));
        self.emit(Event::LibraryChanged);
        Ok(report)
    }
}

fn fill(r: &mut impl Read, buf: &mut [u8]) -> Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

fn export(v: &Vault, to: &Path, key: &Key) -> Result<()> {
    // Created by SQLCipher itself, so the copy is encrypted from its first byte.
    v.conn.execute(
        &Zeroizing::new(format!(
            "ATTACH DATABASE ?1 AS copy KEY \"x'{}'\"",
            *db::hex(key)
        )),
        [to.to_str()
            .ok_or_else(|| Error::Io("unsupported file name".into()))?],
    )?;
    let result = (|| -> Result<()> {
        // Virtual tables are rebuilt on restore; copying the content tables is enough.
        v.conn.execute_batch("BEGIN")?;
        let mut st = v.conn.prepare(
            "SELECT name, sql FROM main.sqlite_master WHERE type = 'table' AND sql IS NOT NULL
             AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'clips_fts%' AND name NOT LIKE 'clips_tri%'",
        )?;
        let tables: Vec<(String, String)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (name, sql) in tables {
            let body = sql.split_once('(').map(|s| s.1).ok_or(Error::Corrupted)?;
            v.conn.execute_batch(&format!(
                "CREATE TABLE copy.\"{name}\"({body}; INSERT INTO copy.\"{name}\" SELECT * FROM main.\"{name}\";"
            ))?;
        }
        // Belongs to this vault only.
        v.conn
            .execute_batch("DELETE FROM copy.settings WHERE key = 'fingerprint-key'; COMMIT")?;
        Ok(())
    })();
    if result.is_err() {
        let _ = v.conn.execute_batch("ROLLBACK");
    }
    v.conn.execute_batch("DETACH DATABASE copy")?;
    result
}

fn unpack(from: &Path, passphrase: &str, to: &Path) -> Result<Key> {
    const DAMAGED: Error = Error::InvalidBackup("the file is damaged or incomplete.");
    let mut input = BufReader::new(File::open(from)?);
    let mut magic = [0u8; MAGIC.len()];
    if fill(&mut input, &mut magic)? != MAGIC.len() || magic != MAGIC {
        return Err(Error::InvalidBackup("it isn't a ClipMorph backup."));
    }
    let mut len = [0u8; 4];
    fill(&mut input, &mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len == 0 || len > 4096 {
        return Err(DAMAGED);
    }
    let mut raw = vec![0u8; len];
    if fill(&mut input, &mut raw)? != len {
        return Err(DAMAGED);
    }
    let header: Header = serde_json::from_slice(&raw).map_err(|_| DAMAGED)?;
    let salt = B64.decode(&header.salt).map_err(|_| DAMAGED)?;
    let nonce: [u8; 19] = B64
        .decode(&header.nonce)
        .ok()
        .and_then(|n| n.try_into().ok())
        .ok_or(DAMAGED)?;
    if salt.len() != 16 || !header.kdf.is_sane() {
        return Err(DAMAGED);
    }
    let key = crypto::derive(passphrase, &salt, &header.kdf)?;
    let mut stream =
        DecryptorBE32::from_aead(XChaCha20Poly1305::new(key.expose().into()), &nonce.into());
    let mut first = vec![0u8; crypto::KEY_LEN + TAG];
    if fill(&mut input, &mut first)? != first.len() {
        return Err(DAMAGED);
    }
    let copy_key = Zeroizing::new(
        stream
            .decrypt_next(Payload {
                msg: &first,
                aad: &raw,
            })
            .map_err(|_| Error::WrongPassphrase)?,
    );
    let mut out = BufWriter::new(File::create(to)?);
    let mut buf = vec![0u8; CHUNK + TAG];
    let mut n = fill(&mut input, &mut buf)?;
    loop {
        let mut next = vec![0u8; CHUNK + TAG];
        let m = if n == buf.len() {
            fill(&mut input, &mut next)?
        } else {
            0
        };
        if m == 0 {
            out.write_all(&stream.decrypt_last(&buf[..n]).map_err(|_| DAMAGED)?)?;
            break;
        }
        out.write_all(&stream.decrypt_next(&buf[..n]).map_err(|_| DAMAGED)?)?;
        (buf, n) = (next, m);
    }
    out.flush()?;
    Key::from_slice(&copy_key)
}

fn merge(v: &mut Vault, source: &Connection) -> Result<RestoreReport> {
    let mut report = RestoreReport {
        added: 0,
        already_present: 0,
    };
    let fingerprints = v.fingerprint_key.clone();
    let tx = v.conn.transaction()?;

    let mut collections: HashMap<i64, i64> = HashMap::new();
    let mut st = source.prepare(
        "SELECT id, name, color, smart, match_all, position FROM collections ORDER BY position",
    )?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let (old, name): (i64, String) = (r.get(0)?, r.get(1)?);
        let (color, smart, all): (String, bool, bool) = (r.get(2)?, r.get(3)?, r.get(4)?);
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM collections WHERE name = ?1 AND smart = ?2",
                (&name, smart),
                |r| r.get(0),
            )
            .optional()?;
        let id = match existing {
            Some(id) => id,
            None => {
                let taken: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM collections WHERE name = ?1)",
                    [&name],
                    |r| r.get(0),
                )?;
                let name = if taken {
                    format!("{name} (restored)")
                } else {
                    name
                };
                tx.execute(
                    "INSERT OR IGNORE INTO collections(name, color, smart, match_all, position) VALUES(?1, ?2, ?3, ?4, 1000 + ?5)",
                    (&name, color, smart, all, r.get::<_, i64>(5)?),
                )?;
                let id =
                    tx.query_row("SELECT id FROM collections WHERE name = ?1", [&name], |r| {
                        r.get(0)
                    })?;
                let mut rules = source.prepare_cached(
                    "SELECT field, op, value FROM collection_rules WHERE collection_id = ?1",
                )?;
                let mut rr = rules.query([old])?;
                while let Some(x) = rr.next()? {
                    tx.execute(
                        "INSERT INTO collection_rules(collection_id, field, op, value) VALUES(?1, ?2, ?3, ?4)",
                        (id, x.get::<_, String>(0)?, x.get::<_, String>(1)?, x.get::<_, String>(2)?),
                    )?;
                }
                id
            }
        };
        collections.insert(old, id);
    }

    let mut st = source.prepare(
        "SELECT c.id, c.kind, c.title, c.body, c.html, c.language, c.byte_length, c.width, c.height, c.phash,
                c.created_at, c.captured_at, c.copy_count, c.use_count, c.source_app, c.pinned, c.favourite,
                c.collection_id, c.sensitivity, i.png, i.thumb, o.text, o.engine, o.masked
         FROM clips c LEFT JOIN clip_images i ON i.clip_id = c.id LEFT JOIN clip_ocr o ON o.clip_id = c.id ORDER BY c.id",
    )?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let old: i64 = r.get(0)?;
        let Some(kind) = Kind::parse(&r.get::<_, String>(1)?) else {
            continue;
        };
        let body: String = r.get(3)?;
        let image: Option<(Vec<u8>, Vec<u8>)> = match (r.get(19)?, r.get(20)?) {
            (Some(p), Some(t)) => Some((p, t)),
            _ => None,
        };
        // Fingerprints are keyed per vault, so they are recomputed rather than copied.
        let fp = match &image {
            Some((png, _)) => {
                let i = crate::imaging::decode_png(png)?;
                let size = [i.width.to_le_bytes(), i.height.to_le_bytes()].concat();
                crypto::fingerprint(&fingerprints, "image", &[&size, &i.rgba])
            }
            None => crypto::fingerprint(
                &fingerprints,
                "text",
                &[body.replace("\r\n", "\n").trim_end().as_bytes()],
            ),
        };
        let known: bool = tx
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM clips WHERE fingerprint = ?1)")?
            .query_row([fp.as_slice()], |r| r.get(0))?;
        if known {
            report.already_present += 1;
            continue;
        }
        let mut colors = Vec::new();
        let mut cs = source
            .prepare_cached("SELECT rgb, weight, origin FROM clip_colors WHERE clip_id = ?1")?;
        let mut cr = cs.query([old])?;
        while let Some(x) = cr.next()? {
            let origin = if x.get::<_, String>(2)? == "image" {
                "image"
            } else {
                "text"
            };
            colors.push((Rgb::from_u32(x.get(0)?), x.get(1)?, origin));
        }
        let id = library::insert_in(
            &tx,
            NewClip {
                kind,
                title: r.get(2)?,
                body,
                // Cleaned again: a backup file is untrusted input.
                html: r
                    .get::<_, Option<String>>(4)?
                    .map(|h| crate::sanitize::clean(&h)),
                language: r.get(5)?,
                mime: if image.is_some() {
                    "image/png"
                } else {
                    "text/plain"
                },
                byte_length: r.get(6)?,
                size: r.get::<_, Option<u32>>(7)?.zip(r.get(8)?),
                phash: r.get::<_, Option<i64>>(9)?.map(|h| h as u64),
                created_at: r.get(10)?,
                captured_at: r.get(11)?,
                copy_count: r.get(12)?,
                use_count: r.get(13)?,
                source_app: r.get(14)?,
                pinned: r.get(15)?,
                favourite: r.get(16)?,
                collection_id: r
                    .get::<_, Option<i64>>(17)?
                    .and_then(|c| collections.get(&c).copied()),
                sensitivity: r.get(18)?,
                ocr: match (r.get(21)?, r.get(22)?) {
                    (Some(t), Some(e)) => {
                        Some((t, e, r.get::<_, Option<bool>>(23)?.unwrap_or(false)))
                    }
                    _ => None,
                },
                colors,
                image,
                ..NewClip::new(fp)
            },
        )?;
        let mut ts = source.prepare_cached(
            "SELECT t.name, t.color FROM clip_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.clip_id = ?1",
        )?;
        let mut tr = ts.query([old])?;
        while let Some(x) = tr.next()? {
            let name = organise::check_name(&x.get::<_, String>(0)?)?;
            tx.execute(
                "INSERT OR IGNORE INTO tags(name, color) VALUES(?1, ?2)",
                (&name, x.get::<_, String>(1)?),
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO clip_tags SELECT ?1, id FROM tags WHERE name = ?2",
                (id, &name),
            )?;
        }
        organise::refresh_tag_index(&tx, "SELECT ?1", id)?;
        report.added += 1;
    }
    let mut st = source.prepare(
        "SELECT source, result, from_lang, to_lang, created_at FROM translations ORDER BY created_at",
    )?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let t = crate::history::NewTranslation {
            source: r.get(0)?,
            result: r.get(1)?,
            from: r.get(2)?,
            to: r.get(3)?,
        };
        let known: bool = tx
            .prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM translations WHERE source = ?1 AND from_lang = ?2 AND to_lang = ?3)",
            )?
            .query_row((&t.source, &t.from, &t.to), |r| r.get(0))?;
        if !known {
            crate::history::insert(&tx, &t, r.get(4)?)?;
        }
    }
    drop(rows);
    drop(st);
    let mut st = source.prepare("SELECT name FROM excluded_apps")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        tx.execute(
            "INSERT OR IGNORE INTO excluded_apps VALUES(?1)",
            [r.get::<_, String>(0)?],
        )?;
    }
    drop(rows);
    drop(st);
    tx.commit()?;
    Ok(report)
}

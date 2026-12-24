//! Vault lifecycle: creating, unlocking, changing protection and rotating keys.
//!
//! `vault.json` sits next to the database and holds no secrets: only the protection mode, a random
//! id and, for passphrase vaults, the Argon2id parameters and the wrapped key.

use crate::{
    crypto::{self, KdfParams, Key},
    db,
    secrets::SecretStore,
    Error, Result,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Protection {
    /// Random key held by the OS credential store.
    Keychain,
    /// Random key wrapped with an Argon2id-derived key.
    Passphrase,
    /// In-memory vault; everything is gone when the app closes.
    Session,
}

#[derive(Clone, Serialize, Deserialize)]
struct Wrapped {
    kdf: KdfParams,
    salt: String,
    key: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Header {
    version: u32,
    id: String,
    protection: Protection,
    #[serde(skip_serializing_if = "Option::is_none")]
    wrapped: Option<Wrapped>,
    /// Present only while a key rotation is in flight.
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<Wrapped>,
}

pub struct Files {
    dir: PathBuf,
}

impl Files {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    pub fn database(&self) -> PathBuf {
        self.dir.join("clipmorph.vault")
    }
    fn header(&self) -> PathBuf {
        self.dir.join("vault.json")
    }

    fn read_header(&self) -> Result<Option<Header>> {
        match fs::read(self.header()) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| Error::Corrupted),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // A database without its header must never be mistaken for "no vault yet".
                if self.database().exists() {
                    return Err(Error::Corrupted);
                }
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    fn write_header(&self, header: &Header) -> Result<()> {
        let tmp = self.dir.join("vault.json.new");
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec_pretty(header).expect("header serialises"))?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, self.header())?;
        Ok(())
    }

    pub fn protection(&self) -> Result<Option<Protection>> {
        Ok(self.read_header()?.map(|h| h.protection))
    }

    pub fn size_on_disk(&self) -> u64 {
        ["clipmorph.vault", "clipmorph.vault-wal"]
            .iter()
            .filter_map(|n| fs::metadata(self.dir.join(n)).ok())
            .map(|m| m.len())
            .sum()
    }
}

fn entry(id: &str) -> String {
    format!("vault-key:{id}")
}
fn next_entry(id: &str) -> String {
    format!("vault-key-next:{id}")
}

fn wrap(id: &str, passphrase: &str, kdf: &KdfParams, key: &Key) -> Result<Wrapped> {
    let salt: [u8; 16] = crypto::random();
    let kek = crypto::derive(passphrase, &salt, kdf)?;
    Ok(Wrapped {
        kdf: kdf.clone(),
        salt: B64.encode(salt),
        key: B64.encode(crypto::seal(&kek, id.as_bytes(), key.expose())?),
    })
}

fn unwrap(id: &str, passphrase: &str, w: &Wrapped) -> Result<Key> {
    let salt = B64.decode(&w.salt).map_err(|_| Error::Corrupted)?;
    let sealed = B64.decode(&w.key).map_err(|_| Error::Corrupted)?;
    let kek = crypto::derive(passphrase, &salt, &w.kdf)?;
    let raw = zeroize::Zeroizing::new(
        crypto::open(&kek, id.as_bytes(), &sealed).ok_or(Error::WrongPassphrase)?,
    );
    Key::from_slice(&raw)
}

/// An open, migrated vault.
pub struct Vault {
    pub conn: Connection,
    pub protection: Protection,
    pub(crate) fingerprint_key: Key,
}

impl Vault {
    fn ready(mut conn: Connection, protection: Protection) -> Result<Self> {
        db::migrate(&mut conn)?;
        // Independent of the vault key, so rotation doesn't invalidate duplicate detection.
        let stored: Option<Vec<u8>> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'fingerprint-key'",
                [],
                |r| r.get(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                e => Err(e),
            })?;
        let fingerprint_key = match stored {
            Some(v) => Key::from_slice(&v)?,
            None => {
                let k = Key::random();
                conn.execute(
                    "INSERT INTO settings VALUES('fingerprint-key', ?1)",
                    [k.expose().as_slice()],
                )?;
                k
            }
        };
        Ok(Self {
            conn,
            protection,
            fingerprint_key,
        })
    }

    pub fn session() -> Result<Self> {
        Self::ready(db::open_memory()?, Protection::Session)
    }

    pub fn create(
        files: &Files,
        store: &dyn SecretStore,
        protection: Protection,
        passphrase: Option<&str>,
        kdf: &KdfParams,
    ) -> Result<Self> {
        if protection == Protection::Session {
            return Self::session();
        }
        if files.read_header()?.is_some() {
            return Err(Error::Invalid("A vault already exists.".into()));
        }
        fs::create_dir_all(files.dir())?;
        restrict_permissions(files.dir());
        let key = Key::random();
        let id = uuid::Uuid::new_v4().to_string();
        let mut header = Header {
            version: 1,
            id: id.clone(),
            protection,
            wrapped: None,
            next: None,
        };
        match protection {
            Protection::Keychain => {
                store.probe()?;
                store.set(&entry(&id), key.expose())?;
            }
            Protection::Passphrase => {
                let p = passphrase.unwrap_or_default();
                crypto::check_passphrase(p)?;
                header.wrapped = Some(wrap(&id, p, kdf, &key)?);
            }
            Protection::Session => unreachable!(),
        }
        files.write_header(&header)?;
        Self::ready(db::open_file(&files.database(), &key)?, protection)
    }

    pub fn unlock(
        files: &Files,
        store: &dyn SecretStore,
        passphrase: Option<&str>,
    ) -> Result<Self> {
        let mut header = files.read_header()?.ok_or(Error::NotInitialised)?;
        if header.version != 1 {
            return Err(Error::NewerSchema);
        }
        let id = header.id.clone();
        let (key, next) = match header.protection {
            Protection::Keychain => {
                let read = |name: String| -> Result<Option<Key>> {
                    store.get(&name)?.map(|v| Key::from_slice(&v)).transpose()
                };
                (
                    read(entry(&id))?.ok_or(Error::KeyMissing)?,
                    read(next_entry(&id))?,
                )
            }
            Protection::Passphrase => {
                let p = passphrase.unwrap_or_default();
                let w = header.wrapped.as_ref().ok_or(Error::Corrupted)?;
                let next = header
                    .next
                    .as_ref()
                    .map(|n| unwrap(&id, p, n))
                    .transpose()?;
                (unwrap(&id, p, w)?, next)
            }
            Protection::Session => return Err(Error::Corrupted),
        };
        let conn = match (db::open_file(&files.database(), &key), next) {
            (Ok(c), None) => c,
            (Ok(c), Some(_)) => {
                // Rotation was interrupted before the database changed: forget the unused key.
                header.next = None;
                files.write_header(&header)?;
                let _ = store.delete(&next_entry(&id));
                c
            }
            (Err(Error::Corrupted), Some(next)) => {
                // Rotation was interrupted after the database changed: finish it.
                let c = db::open_file(&files.database(), &next)?;
                promote(files, store, &mut header, &next)?;
                c
            }
            (Err(e), _) => return Err(e),
        };
        Self::ready(conn, header.protection)
    }

    /// Replaces the key that encrypts the database. The new key is stored before the database is
    /// rewritten, so a crash at any point leaves a vault that still opens.
    pub fn rotate_key(
        &mut self,
        files: &Files,
        store: &dyn SecretStore,
        passphrase: Option<&str>,
        kdf: &KdfParams,
    ) -> Result<()> {
        let mut header = files.read_header()?.ok_or(Error::NotInitialised)?;
        let new = Key::random();
        match header.protection {
            Protection::Keychain => store.set(&next_entry(&header.id), new.expose())?,
            Protection::Passphrase => {
                let p = passphrase.unwrap_or_default();
                // Proves the passphrase before anything changes.
                unwrap(
                    &header.id,
                    p,
                    header.wrapped.as_ref().ok_or(Error::Corrupted)?,
                )?;
                header.next = Some(wrap(&header.id, p, kdf, &new)?);
                files.write_header(&header)?;
            }
            Protection::Session => return Ok(()),
        }
        self.rekey(&new)?;
        promote(files, store, &mut header, &new)
    }

    fn rekey(&self, key: &Key) -> Result<()> {
        self.conn.pragma_update(None, "journal_mode", "DELETE")?;
        let result = db::apply_key(&self.conn, "rekey", key);
        self.conn.pragma_update(None, "journal_mode", "WAL")?;
        result
    }

    /// Switches between keychain and passphrase, or changes the passphrase. The database itself is
    /// not touched; only where its key is kept changes.
    pub fn change_protection(
        &mut self,
        files: &Files,
        store: &dyn SecretStore,
        current: Option<&str>,
        to: Protection,
        new_passphrase: Option<&str>,
        kdf: &KdfParams,
    ) -> Result<()> {
        let mut header = files.read_header()?.ok_or(Error::NotInitialised)?;
        let id = header.id.clone();
        let key = match header.protection {
            Protection::Keychain => {
                Key::from_slice(&store.get(&entry(&id))?.ok_or(Error::KeyMissing)?)?
            }
            Protection::Passphrase => unwrap(
                &id,
                current.unwrap_or_default(),
                header.wrapped.as_ref().ok_or(Error::Corrupted)?,
            )?,
            Protection::Session => return Err(Error::Corrupted),
        };
        match to {
            Protection::Keychain => {
                store.probe()?;
                store.set(&entry(&id), key.expose())?;
                header.wrapped = None;
                header.protection = to;
                files.write_header(&header)?;
            }
            Protection::Passphrase => {
                let p = new_passphrase.unwrap_or_default();
                crypto::check_passphrase(p)?;
                header.wrapped = Some(wrap(&id, p, kdf, &key)?);
                header.protection = to;
                files.write_header(&header)?;
                store.delete(&entry(&id)).or_else(|e| match e {
                    // Nothing to remove when the store never held this key.
                    Error::KeyStore(_) => Ok(()),
                    e => Err(e),
                })?;
            }
            Protection::Session => {
                return Err(Error::Invalid(
                    "A saved vault can't become session-only. Erase it instead.".into(),
                ))
            }
        }
        self.protection = to;
        Ok(())
    }
}

fn promote(files: &Files, store: &dyn SecretStore, header: &mut Header, key: &Key) -> Result<()> {
    match header.protection {
        Protection::Keychain => {
            store.set(&entry(&header.id), key.expose())?;
            store.delete(&next_entry(&header.id))?;
        }
        _ => {
            header.wrapped = header.next.take();
            files.write_header(header)?;
        }
    }
    Ok(())
}

/// Deletes the vault and its key. The key goes first: without it the file is unreadable noise.
pub fn erase(files: &Files, store: &dyn SecretStore) -> Result<()> {
    if let Ok(Some(header)) = files.read_header() {
        if header.protection == Protection::Keychain {
            store.delete(&entry(&header.id))?;
            let _ = store.delete(&next_entry(&header.id));
        }
    }
    for name in [
        "clipmorph.vault-wal",
        "clipmorph.vault-shm",
        "clipmorph.vault",
        "vault.json",
    ] {
        match fs::remove_file(files.dir().join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(unix)]
fn restrict_permissions(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
}
#[cfg(not(unix))]
fn restrict_permissions(_: &Path) {}

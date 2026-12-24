//! Access to the operating system credential store.

use crate::{Error, Result};
use std::{collections::HashMap, sync::Mutex};

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<Vec<u8>>>;
    fn set(&self, name: &str, value: &[u8]) -> Result<()>;
    fn delete(&self, name: &str) -> Result<()>;
    fn label(&self) -> &'static str;

    /// Writes, reads and deletes a throwaway value, so "available" means it really works.
    fn probe(&self) -> Result<()> {
        let name = format!("probe-{}", uuid::Uuid::new_v4());
        let value = crate::crypto::random::<16>();
        self.set(&name, &value)?;
        let read = self.get(&name)?;
        self.delete(&name)?;
        if read.as_deref() != Some(&value[..]) {
            return Err(Error::KeyStore("a test value didn't come back".into()));
        }
        Ok(())
    }
}

/// Windows Credential Manager, macOS Keychain or a Linux Secret Service provider.
pub struct OsStore {
    service: String,
}

impl OsStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
    fn entry(&self, name: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, name).map_err(describe)
    }
}

fn describe(e: keyring::Error) -> Error {
    let reason = match e {
        keyring::Error::NoStorageAccess(_) => "it is locked or access was refused",
        keyring::Error::PlatformFailure(_) => "it didn't respond",
        keyring::Error::TooLong(..) => "the value is too long",
        _ => "it returned an error",
    };
    Error::KeyStore(reason.into())
}

impl SecretStore for OsStore {
    fn get(&self, name: &str) -> Result<Option<Vec<u8>>> {
        match self.entry(name)?.get_secret() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(describe(e)),
        }
    }
    fn set(&self, name: &str, value: &[u8]) -> Result<()> {
        self.entry(name)?.set_secret(value).map_err(describe)
    }
    fn delete(&self, name: &str) -> Result<()> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(describe(e)),
        }
    }
    fn label(&self) -> &'static str {
        if cfg!(windows) {
            "Windows Credential Manager"
        } else if cfg!(target_os = "macos") {
            "macOS Keychain"
        } else {
            "Secret Service"
        }
    }
}

/// In-memory store for tests.
#[derive(Default)]
pub struct MemoryStore {
    values: Mutex<HashMap<String, Vec<u8>>>,
    pub broken: std::sync::atomic::AtomicBool,
}

impl MemoryStore {
    fn check(&self) -> Result<()> {
        if self.broken.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Error::KeyStore("it didn't respond".into()));
        }
        Ok(())
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, name: &str) -> Result<Option<Vec<u8>>> {
        self.check()?;
        Ok(self.values.lock().unwrap().get(name).cloned())
    }
    fn set(&self, name: &str, value: &[u8]) -> Result<()> {
        self.check()?;
        self.values
            .lock()
            .unwrap()
            .insert(name.into(), value.to_vec());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<()> {
        self.check()?;
        self.values.lock().unwrap().remove(name);
        Ok(())
    }
    fn label(&self) -> &'static str {
        "in-memory test store"
    }
}

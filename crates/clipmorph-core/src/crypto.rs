//! Thin, boring wrappers around audited primitives. No custom constructions.

use crate::{Error, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 24;
pub const MIN_PASSPHRASE: usize = 10;

/// 256-bit key that is wiped when dropped and never printed.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Key([u8; KEY_LEN]);

impl Key {
    pub fn random() -> Self {
        Self(random())
    }
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        bytes.try_into().map(Self).map_err(|_| Error::Corrupted)
    }
    pub fn expose(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(..)")
    }
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).expect("the operating system random generator failed");
    out
}

/// Encrypts with XChaCha20-Poly1305 under a fresh random 192-bit nonce, returned in front of the
/// ciphertext. `aad` binds the result to its purpose.
pub fn seal(key: &Key, aad: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
    let nonce: [u8; NONCE_LEN] = random();
    let sealed = XChaCha20Poly1305::new(key.expose().into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad })
        .map_err(|_| Error::Invalid("Encryption failed.".into()))?;
    Ok([&nonce[..], &sealed].concat())
}

/// `None` when the key is wrong or a single bit was changed.
pub fn open(key: &Key, aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, body) = sealed.split_at_checked(NONCE_LEN)?;
    XChaCha20Poly1305::new(key.expose().into())
        .decrypt(XNonce::from_slice(nonce), Payload { msg: body, aad })
        .ok()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub lanes: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        // Above the OWASP Argon2id baseline; roughly a quarter second on a laptop.
        Self {
            memory_kib: 64 * 1024,
            iterations: 3,
            lanes: 1,
        }
    }
}

impl KdfParams {
    /// Parameters can come from an untrusted backup header, so they are bounded before use.
    pub fn is_sane(&self) -> bool {
        (8..=1024 * 1024).contains(&self.memory_kib)
            && (1..=20).contains(&self.iterations)
            && (1..=8).contains(&self.lanes)
    }
}

pub fn derive(passphrase: &str, salt: &[u8], params: &KdfParams) -> Result<Key> {
    if !params.is_sane() {
        return Err(Error::Corrupted);
    }
    let params = Params::new(
        params.memory_kib,
        params.iterations,
        params.lanes,
        Some(KEY_LEN),
    )
    .map_err(|_| Error::Corrupted)?;
    let mut out = [0u8; KEY_LEN];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(passphrase.as_bytes(), salt, &mut out)
        .map_err(|_| Error::Corrupted)?;
    let key = Key(out);
    out.zeroize();
    Ok(key)
}

pub fn check_passphrase(passphrase: &str) -> Result<()> {
    if passphrase.chars().count() < MIN_PASSPHRASE {
        return Err(Error::WeakPassphrase(MIN_PASSPHRASE));
    }
    Ok(())
}

/// Keyed fingerprint for duplicate detection: equal content gives equal output, but the value is
/// useless without the vault's key.
pub fn fingerprint(key: &Key, domain: &str, parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key.expose()).expect("any length is fine");
    mac.update(&(domain.len() as u64).to_le_bytes());
    mac.update(domain.as_bytes());
    for part in parts {
        mac.update(&(part.len() as u64).to_le_bytes());
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn fast() -> KdfParams {
        KdfParams {
            memory_kib: 64,
            iterations: 1,
            lanes: 1,
        }
    }

    #[test]
    fn seal_open_round_trip_and_unique_nonces() {
        let key = Key::random();
        let a = seal(&key, b"x", b"hello").unwrap();
        let b = seal(&key, b"x", b"hello").unwrap();
        assert_ne!(a, b);
        assert_eq!(open(&key, b"x", &a).unwrap(), b"hello");
    }

    #[test]
    fn every_kind_of_tampering_fails() {
        let key = Key::random();
        let sealed = seal(&key, b"ctx", b"hello world").unwrap();
        for i in 0..sealed.len() {
            let mut bad = sealed.clone();
            bad[i] ^= 1;
            assert!(open(&key, b"ctx", &bad).is_none(), "byte {i}");
        }
        assert!(open(&key, b"other", &sealed).is_none());
        assert!(open(&Key::random(), b"ctx", &sealed).is_none());
        assert!(open(&key, b"ctx", &sealed[..sealed.len() - 1]).is_none());
        assert!(open(&key, b"ctx", b"short").is_none());
    }

    #[test]
    fn argon2_depends_on_everything_and_rejects_hostile_parameters() {
        let p = fast();
        let a = derive("correct horse", b"saltsaltsaltsalt", &p).unwrap();
        assert_eq!(
            a.expose(),
            derive("correct horse", b"saltsaltsaltsalt", &p)
                .unwrap()
                .expose()
        );
        assert_ne!(
            a.expose(),
            derive("correct horsf", b"saltsaltsaltsalt", &p)
                .unwrap()
                .expose()
        );
        assert_ne!(
            a.expose(),
            derive("correct horse", b"saltsaltsaltsalu", &p)
                .unwrap()
                .expose()
        );
        let hostile = KdfParams {
            memory_kib: u32::MAX,
            iterations: 1,
            lanes: 1,
        };
        assert!(derive("x", b"saltsaltsaltsalt", &hostile).is_err());
    }

    #[test]
    fn fingerprints_are_keyed_and_unambiguous() {
        let k = Key::random();
        assert_eq!(
            fingerprint(&k, "t", &[b"ab"]),
            fingerprint(&k, "t", &[b"ab"])
        );
        assert_ne!(
            fingerprint(&k, "t", &[b"ab"]),
            fingerprint(&k, "t", &[b"a", b"b"])
        );
        assert_ne!(
            fingerprint(&k, "t", &[b"ab"]),
            fingerprint(&Key::random(), "t", &[b"ab"])
        );
        assert_eq!(format!("{k:?}"), "Key(..)");
    }
}

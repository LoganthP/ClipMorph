//! Language packs for the built-in, offline translator.
//!
//! The models are the ones Firefox uses. They are downloaded only when the user asks, from one fixed
//! address, and every file must match a checksum compiled into the app. Text is never sent anywhere:
//! translation itself runs in the app's own window.

use crate::{translate, Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        LazyLock,
    },
    time::Duration,
};

#[derive(Deserialize)]
struct Catalogue {
    base: String,
    pairs: Vec<Pair>,
}

#[derive(Deserialize)]
struct Pair {
    from: String,
    to: String,
    files: BTreeMap<String, FileInfo>,
}

#[derive(Deserialize)]
struct FileInfo {
    path: String,
    size: u64,
    unpacked: u64,
    sha256: String,
}

static CATALOGUE: LazyLock<Catalogue> = LazyLock::new(|| {
    serde_json::from_str(include_str!("translation_models.json")).expect("checked by a test")
});

/// One direction, such as English to Tamil.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub from: String,
    pub to: String,
    pub download_bytes: u64,
    pub installed_bytes: u64,
    pub installed: bool,
    pub files: Vec<String>,
}

fn find(from: &str, to: &str) -> Result<&'static Pair> {
    CATALOGUE
        .pairs
        .iter()
        .find(|p| p.from == from && p.to == to)
        .ok_or_else(|| Error::Translation("There is no language pack for that direction.".into()))
}

fn folder(root: &Path, p: &Pair) -> PathBuf {
    // Built from catalogue values, never from the caller's strings.
    root.join("translation")
        .join(format!("{}-{}", p.from, p.to))
}

fn installed(root: &Path, p: &Pair) -> bool {
    p.files.iter().all(|(kind, f)| {
        fs::metadata(folder(root, p).join(kind)).is_ok_and(|m| m.len() == f.unpacked)
    })
}

pub fn list(root: &Path) -> Vec<Pack> {
    CATALOGUE
        .pairs
        .iter()
        .map(|p| Pack {
            from: p.from.clone(),
            to: p.to.clone(),
            download_bytes: p.files.values().map(|f| f.size).sum(),
            installed_bytes: p.files.values().map(|f| f.unpacked).sum(),
            installed: installed(root, p),
            files: p.files.keys().cloned().collect(),
        })
        .collect()
}

pub fn read(root: &Path, from: &str, to: &str, kind: &str) -> Result<Vec<u8>> {
    let p = find(from, to)?;
    let (kind, _) = p.files.get_key_value(kind).ok_or(Error::NotFound)?;
    fs::read(folder(root, p).join(kind)).map_err(|_| Error::NotFound)
}

pub fn remove(root: &Path, from: &str, to: &str) -> Result<()> {
    match fs::remove_dir_all(folder(root, find(from, to)?)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Downloads one direction. The pack appears only once every file has been verified.
pub fn download(
    root: &Path,
    from: &str,
    to: &str,
    cancel: &AtomicBool,
    progress: impl FnMut(u64, u64),
) -> Result<()> {
    install(&CATALOGUE.base, find(from, to)?, root, cancel, progress)
}

fn install(
    base: &str,
    p: &Pair,
    root: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<()> {
    if installed(root, p) {
        return Ok(());
    }
    let total: u64 = p.files.values().map(|f| f.size).sum();
    let mut done = 0;
    let target = folder(root, p);
    let partial = target.with_extension("partial");
    let _ = fs::remove_dir_all(&partial);
    fs::create_dir_all(&partial)?;
    let result = (|| {
        for (kind, info) in &p.files {
            let packed = fetch(&format!("{base}/{}", info.path), info, cancel, |n| {
                done += n;
                progress(done, total);
            })?;
            let mut plain = Vec::with_capacity(info.unpacked as usize);
            flate2::read::GzDecoder::new(&packed[..])
                // One byte over the limit is enough to notice a wrong size.
                .take(info.unpacked + 1)
                .read_to_end(&mut plain)
                .map_err(|_| damaged())?;
            if plain.len() as u64 != info.unpacked {
                return Err(damaged());
            }
            let mut f = fs::File::create(partial.join(kind))?;
            f.write_all(&plain)?;
            f.sync_all()?;
        }
        let _ = fs::remove_dir_all(&target);
        fs::rename(&partial, &target)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&partial);
    }
    result
}

fn damaged() -> Error {
    Error::Translation(
        "The language pack arrived damaged, so it wasn't installed. Try again.".into(),
    )
}

fn fetch(
    url: &str,
    info: &FileInfo,
    cancel: &AtomicBool,
    mut step: impl FnMut(u64),
) -> Result<Vec<u8>> {
    let offline = || {
        Error::Translation(
            "The language pack couldn't be downloaded. Check your internet connection and try again.".into(),
        )
    };
    let response = translate::agent(Duration::from_secs(20 * 60), false)
        .get(url)
        .call()
        .map_err(|_| offline())?;
    if !response.status().is_success() {
        return Err(Error::Translation(format!(
            "The language pack server answered with an error ({}). Try again later.",
            response.status().as_u16()
        )));
    }
    let mut body = response.into_body().into_reader().take(info.size + 1);
    let mut out = Vec::with_capacity(info.size as usize);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        match body.read(&mut buf).map_err(|_| offline())? {
            0 => break,
            n => {
                out.extend_from_slice(&buf[..n]);
                step(n as u64);
            }
        }
    }
    let hash: String = Sha256::digest(&out)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if hash != info.sha256 {
        return Err(damaged());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn catalogue_is_complete_and_safe() {
        assert!(CATALOGUE.base.starts_with("https://"));
        assert!(CATALOGUE.pairs.len() > 80);
        for lang in ["hi", "ta", "te", "kn", "es", "fr", "de"] {
            assert!(
                find("en", lang).is_ok() && find(lang, "en").is_ok(),
                "{lang}"
            );
        }
        for p in &CATALOGUE.pairs {
            assert!([&p.from, &p.to]
                .iter()
                .all(|l| l.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')));
            assert!(p.from == "en" || p.to == "en");
            let kinds: Vec<&str> = p.files.keys().map(String::as_str).collect();
            assert!(
                matches!(
                    kinds[..],
                    ["lex", "model", "vocab"] | ["lex", "model", "srcvocab", "trgvocab"]
                ),
                "{kinds:?}"
            );
            for f in p.files.values() {
                assert!(f.sha256.len() == 64 && f.size > 0 && f.unpacked < 200_000_000);
            }
        }
    }

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    fn serve(bodies: Vec<Vec<u8>>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for body in bodies {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(&body);
            }
        });
        base
    }

    fn pair(content: &[u8]) -> (Pair, Vec<u8>) {
        let packed = gz(content);
        let info = FileInfo {
            path: "m.gz".into(),
            size: packed.len() as u64,
            unpacked: content.len() as u64,
            sha256: Sha256::digest(&packed)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
        };
        let p = Pair {
            from: "en".into(),
            to: "xx".into(),
            files: [("model".to_string(), info)].into(),
        };
        (p, packed)
    }

    #[test]
    fn installs_only_verified_files() {
        let dir = tempfile::tempdir().unwrap();
        let go = AtomicBool::new(false);
        let (p, good) = pair(b"model data model data");
        let mut bad = good.clone();
        *bad.last_mut().unwrap() ^= 1;
        let long = [good.clone(), vec![0; 50]].concat();
        for body in [
            bad,
            good[..good.len() - 3].to_vec(),
            long,
            b"<html>login</html>".to_vec(),
        ] {
            assert!(install(&serve(vec![body]), &p, dir.path(), &go, |_, _| {}).is_err());
            assert!(!installed(dir.path(), &p));
        }
        assert_eq!(
            fs::read_dir(dir.path().join("translation"))
                .unwrap()
                .count(),
            0,
            "nothing is left behind"
        );
        let mut last = (0, 0);
        install(&serve(vec![good]), &p, dir.path(), &go, |a, b| {
            last = (a, b)
        })
        .unwrap();
        assert!(installed(dir.path(), &p) && last.0 == last.1 && last.0 > 0);
        // Already there: no server needed.
        install("http://127.0.0.1:9", &p, dir.path(), &go, |_, _| {}).unwrap();
    }

    #[test]
    fn cancelling_leaves_nothing_and_odd_requests_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (p, good) = pair(b"abc");
        let r = install(
            &serve(vec![good]),
            &p,
            dir.path(),
            &AtomicBool::new(true),
            |_, _| {},
        );
        assert!(matches!(r, Err(Error::Cancelled)));
        assert!(!installed(dir.path(), &p));
        assert!(read(dir.path(), "..", "en", "model").is_err());
        assert!(read(dir.path(), "en", "hi", "../../vault.json").is_err());
        assert!(remove(dir.path(), "en", "hi").is_ok());
    }

    /// Uses the internet, so it only runs with `CLIPMORPH_NETWORK_TESTS` set.
    #[test]
    fn a_real_pack_downloads_over_https() {
        if std::env::var_os("CLIPMORPH_NETWORK_TESTS").is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let mut last = (0, 1);
        let go = AtomicBool::new(false);
        download(dir.path(), "en", "hi", &go, |d, t| last = (d, t)).unwrap();
        assert_eq!(last.0, last.1);
        assert!(installed(dir.path(), find("en", "hi").unwrap()));
    }
}

//! Measures the engine on this machine. Every number printed here is measured, not estimated.
//!
//!     cargo run --release -p clipmorph-core --example bench [-- 1000 10000 50000]

use clipmorph_core::{
    crypto::KdfParams, imaging, search::Query, secrets::MemoryStore, CaptureOutcome, Engine,
    EngineOptions, Origin, Protection,
};
use clipmorph_platform::{RawClip, RawImage};
use std::{sync::Arc, time::Instant};

const WORDS: &[&str] = &[
    "harbour",
    "invoice",
    "palette",
    "render",
    "commit",
    "festival",
    "lighting",
    "budget",
    "deploy",
    "clipboard",
    "vector",
    "schedule",
    "window",
    "review",
    "index",
    "garden",
    "signal",
    "folder",
    "travel",
    "ticket",
    "server",
    "module",
    "design",
    "account",
    "sample",
    "report",
    "camera",
    "letter",
    "engine",
    "market",
];

/// Small deterministic generator, so runs are comparable.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize
    }
    fn words(&mut self, n: usize) -> String {
        (0..n)
            .map(|i| match i % 5 {
                // Breaks up runs that would look like a wallet recovery phrase.
                4 => "the",
                _ => WORDS[self.next() % WORDS.len()],
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn clip(r: &mut Rng, i: usize) -> String {
    match i % 10 {
        0..=5 => { let n = 6 + r.next() % 60; format!("{} #{i}", r.words(n)) }
        6 | 7 => format!("fn {}_{i}(input: &str) -> Result<(), Error> {{\n    let mut out = Vec::new();\n    out.push(\"{}\");\n    Ok(())\n}}", WORDS[r.next() % WORDS.len()], r.words(8)),
        8 => format!("https://example.com/{}/{i}", WORDS[r.next() % WORDS.len()]),
        _ => format!(".{} {{\n  color: #{:06X};\n  margin: {i}px;\n}}", WORDS[r.next() % WORDS.len()], r.next() % 0xFFFFFF),
    }
}

fn percentiles(mut ms: Vec<f64>) -> String {
    ms.sort_by(f64::total_cmp);
    let at = |p: f64| ms[((ms.len() - 1) as f64 * p) as usize];
    format!("median {:.2} ms, p95 {:.2} ms", at(0.5), at(0.95))
}

fn time<T>(mut f: impl FnMut() -> T) -> f64 {
    let t = Instant::now();
    f();
    t.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let sizes: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let sizes = if sizes.is_empty() {
        vec![1_000, 10_000, 50_000]
    } else {
        sizes
    };
    for n in sizes {
        let dir = std::env::temp_dir().join(format!("clipmorph-bench-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(MemoryStore::default());
        let make = || {
            Engine::new(EngineOptions {
                data_dir: dir.clone(),
                store: store.clone(),
                kdf: KdfParams::default(),
                on_event: Box::new(|_| {}),
            })
        };
        let e = make();
        e.create_vault(Protection::Keychain, None).unwrap();
        let mut r = Rng(0x9E37_79B9_7F4A_7C15);
        let mut capture = Vec::new();
        for i in 0..n {
            let text = clip(&mut r, i);
            capture.push(time(|| {
                match e
                    .ingest(
                        RawClip {
                            text: Some(text.clone()),
                            ..Default::default()
                        },
                        Origin::Automatic,
                    )
                    .unwrap()
                {
                    CaptureOutcome::Saved { .. } => {}
                    CaptureOutcome::Duplicate { .. } => panic!("duplicate: {text}"),
                    CaptureOutcome::Blocked { review } => panic!("blocked: {}", review.masked),
                    CaptureOutcome::Skipped { message, .. } => panic!("skipped: {message}"),
                }
            }));
        }
        println!("\n## {n} clips");
        println!(
            "capture (last 500): {}",
            percentiles(capture.split_off(n - 500))
        );
        e.shutdown();
        drop(e);
        let e = make();
        println!("open vault: {:.1} ms", time(|| e.unlock(None).unwrap()));
        println!("vault size: {:.1} MB", e.storage_bytes() as f64 / 1e6);
        let query = |text: &str, offset| Query {
            text: text.into(),
            limit: 60,
            offset,
            ..Default::default()
        };
        for (label, text, offset) in [
            ("newest page", "", 0),
            ("page at the end", "", n - 60),
            ("one common word", "harbour", 0),
            ("two words", "festival budget", 0),
            ("prefix", "clipb", 0),
            ("inside a word", "lipboar", 0),
            ("typo", "festivla", 0),
            ("type:code + word", "type:code engine", 0),
            ("no match", "xylophonist", 0),
        ] {
            let q = query(text, offset);
            println!(
                "search, {label}: {}",
                percentiles((0..30).map(|_| time(|| e.search(&q).unwrap())).collect())
            );
        }
        println!(
            "overview: {}",
            percentiles((0..20).map(|_| time(|| e.overview().unwrap())).collect())
        );
        println!(
            "similar colours: {}",
            percentiles(
                (0..10)
                    .map(|_| time(|| e.colors("#69B8AE", 12.0, false).unwrap()))
                    .collect()
            )
        );
        e.shutdown();
        std::fs::remove_dir_all(&dir).unwrap();
    }
    println!("\n## Images (process = thumbnail, palette, perceptual hash, PNG)");
    for (w, h) in [(1280u32, 720u32), (1920, 1080), (3840, 2160)] {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                rgba.extend([
                    (x * 255 / w) as u8,
                    (y * 255 / h) as u8,
                    ((x / 40 + y / 40) % 2 * 90) as u8,
                    255,
                ]);
            }
        }
        let raw = RawImage {
            width: w,
            height: h,
            rgba,
        };
        println!(
            "{w} × {h}: {}",
            percentiles(
                (0..8)
                    .map(|_| time(|| imaging::process(&raw).unwrap()))
                    .collect()
            )
        );
    }
}

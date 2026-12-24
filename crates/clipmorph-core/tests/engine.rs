//! End-to-end tests of the engine: real SQLCipher files, real encryption, no mocks except the
//! credential store.

use clipmorph_core::{
    classify::Kind,
    crypto::KdfParams,
    organise::{CollectionInput, Rule},
    search::{MatchMode, Query, Sort},
    secrets::{MemoryStore, SecretStore},
    CaptureOutcome, Engine, EngineOptions, Error, Event, MonitorState, Origin, Protection,
    SensitiveChoice, VaultState,
};
use clipmorph_platform::{RawClip, RawImage};
use std::{
    path::Path,
    sync::{atomic::Ordering, Arc, Mutex},
};

const PASS: &str = "correct horse battery";

fn kdf() -> KdfParams {
    KdfParams {
        memory_kib: 64,
        iterations: 1,
        lanes: 1,
    }
}

struct Rig {
    dir: tempfile::TempDir,
    store: Arc<MemoryStore>,
    engine: Arc<Engine>,
    events: Arc<Mutex<Vec<Event>>>,
}

fn engine_in(dir: &Path, store: Arc<MemoryStore>, events: Arc<Mutex<Vec<Event>>>) -> Arc<Engine> {
    Engine::new(EngineOptions {
        data_dir: dir.into(),
        store,
        kdf: kdf(),
        on_event: Box::new(move |e| events.lock().unwrap().push(e)),
    })
}

fn rig(p: Protection) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(MemoryStore::default());
    let events = Arc::default();
    let engine = engine_in(dir.path(), store.clone(), Arc::clone(&events));
    engine.create_vault(p, Some(PASS)).unwrap();
    // Images in these tests shouldn't start OCR unless a test asks for it.
    let mut s = engine.settings();
    s.ocr_automatic = false;
    engine.update_settings(s).unwrap();
    Rig {
        dir,
        store,
        engine,
        events,
    }
}

fn text(t: &str) -> RawClip {
    RawClip {
        text: Some(t.into()),
        ..Default::default()
    }
}
fn save(e: &Engine, t: &str) -> i64 {
    match e.ingest(text(t), Origin::Automatic).unwrap() {
        CaptureOutcome::Saved { id, .. } => id,
        CaptureOutcome::Duplicate { .. } => panic!("duplicate: {t}"),
        CaptureOutcome::Blocked { .. } => panic!("blocked: {t}"),
        CaptureOutcome::Skipped { message, .. } => panic!("skipped: {message}"),
    }
}
fn find(e: &Engine, t: &str) -> Vec<i64> {
    let page = e
        .search(&Query {
            text: t.into(),
            limit: 50,
            ..Default::default()
        })
        .unwrap();
    page.items.iter().map(|i| i.id).collect()
}
fn picture(w: u32, h: u32, seed: u32) -> RawImage {
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x * 3 / w, y * 3 / h);
            let n = (fx * 7 + fy * 13 + seed * 31).wrapping_mul(2_654_435_761) >> 20;
            let v = (n * 37 % 256) as u8;
            rgba.extend([v, 184, 255 - v, 255]);
        }
    }
    RawImage {
        width: w,
        height: h,
        rgba,
    }
}
fn files_contain(dir: &Path, needle: &[u8]) -> Vec<String> {
    let mut hits = vec![];
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        if f.path().is_dir() {
            hits.extend(files_contain(&f.path(), needle));
        } else {
            let bytes = std::fs::read(f.path()).unwrap();
            if bytes
                .windows(needle.len())
                .any(|w| w.eq_ignore_ascii_case(needle))
            {
                hits.push(f.file_name().to_string_lossy().into_owned());
            }
        }
    }
    hits
}

// ------------------------------------------------------------------ vault

#[test]
fn first_run_is_uninitialised_and_monitoring_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let e = engine_in(dir.path(), Arc::default(), Arc::default());
    assert_eq!(e.status().vault, VaultState::Uninitialised);
    assert!(matches!(
        e.ingest(text("x"), Origin::Manual),
        Err(Error::Locked)
    ));
    e.create_vault(Protection::Keychain, None).unwrap();
    assert_eq!(e.status().monitor, MonitorState::Off);
    assert!(!e.settings().monitoring);
}

#[test]
fn history_survives_restart_for_both_protections() {
    for p in [Protection::Keychain, Protection::Passphrase] {
        let r = rig(p);
        let id = save(&r.engine, "remember the milk");
        r.engine.shutdown();
        let e = engine_in(r.dir.path(), r.store.clone(), Arc::default());
        assert_eq!(e.status().vault, VaultState::Locked);
        if p == Protection::Passphrase {
            assert!(matches!(
                e.unlock(Some("wrong wrong wrong")),
                Err(Error::WrongPassphrase)
            ));
            assert!(matches!(e.unlock(None), Err(Error::WrongPassphrase)));
        }
        e.unlock(Some(PASS)).unwrap();
        assert_eq!(e.clip(id).unwrap().body, "remember the milk");
    }
}

#[test]
fn never_falls_back_to_plaintext() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(MemoryStore::default());
    store.broken.store(true, Ordering::SeqCst);
    let e = engine_in(dir.path(), store.clone(), Arc::default());
    assert!(matches!(
        e.create_vault(Protection::Keychain, None),
        Err(Error::KeyStore(_))
    ));
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        0,
        "nothing may be written"
    );
    assert!(matches!(
        e.create_vault(Protection::Passphrase, Some("short")),
        Err(Error::WeakPassphrase(_))
    ));
    // Session-only works without any key store and leaves nothing behind.
    e.create_vault(Protection::Session, None).unwrap();
    save(&e, "ephemeral");
    assert!(e.lock().is_err());
    e.shutdown();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn lost_key_and_damaged_files_are_reported_and_preserved() {
    let r = rig(Protection::Keychain);
    save(&r.engine, "x marks the spot");
    r.engine.shutdown();
    let db = r.dir.path().join("clipmorph.vault");
    let original = std::fs::read(&db).unwrap();

    let empty = engine_in(r.dir.path(), Arc::default(), Arc::default());
    assert!(matches!(empty.unlock(None), Err(Error::KeyMissing)));

    // One flipped bit in any page must be caught by page authentication.
    for at in [40, original.len() / 2, original.len() - 100] {
        let mut bad = original.clone();
        bad[at] ^= 1;
        std::fs::write(&db, &bad).unwrap();
        let e = engine_in(r.dir.path(), r.store.clone(), Arc::default());
        let failed = e.unlock(None).is_err()
            || e.search(&Query {
                limit: 10,
                ..Default::default()
            })
            .is_err()
            || e.backup(&r.dir.path().join("x.bak"), PASS, &kdf()).is_err();
        assert!(failed, "tampering at {at} went unnoticed");
        e.shutdown();
        let _ = std::fs::remove_file(r.dir.path().join("x.bak"));
    }
    std::fs::write(&db, &original).unwrap();
    let e = engine_in(r.dir.path(), r.store.clone(), Arc::default());
    e.unlock(None).unwrap();
    e.shutdown();

    // A database without its header isn't "no vault yet".
    std::fs::remove_file(r.dir.path().join("vault.json")).unwrap();
    let e = engine_in(r.dir.path(), r.store.clone(), Arc::default());
    assert!(matches!(e.unlock(None), Err(Error::Corrupted)));
    assert!(e.create_vault(Protection::Keychain, None).is_err());
    assert!(db.exists());
}

#[test]
fn rotation_and_protection_changes_keep_data() {
    for p in [Protection::Keychain, Protection::Passphrase] {
        let r = rig(p);
        let id = save(&r.engine, "before rotation");
        let old = std::fs::read(r.dir.path().join("clipmorph.vault")).unwrap();
        if p == Protection::Passphrase {
            assert!(matches!(
                r.engine.rotate_key(Some("wrong wrong wrong")),
                Err(Error::WrongPassphrase)
            ));
        }
        r.engine.rotate_key(Some(PASS)).unwrap();
        save(&r.engine, "after rotation");
        r.engine.lock().unwrap();
        assert_ne!(
            old,
            std::fs::read(r.dir.path().join("clipmorph.vault")).unwrap()
        );
        r.engine.unlock(Some(PASS)).unwrap();
        assert_eq!(r.engine.clip(id).unwrap().body, "before rotation");
        // Duplicate detection still works after the key changed.
        assert!(matches!(
            r.engine
                .ingest(text("before rotation"), Origin::Automatic)
                .unwrap(),
            CaptureOutcome::Duplicate { .. }
        ));

        let to = if p == Protection::Keychain {
            Protection::Passphrase
        } else {
            Protection::Keychain
        };
        r.engine
            .change_protection(Some(PASS), to, Some("a different passphrase"))
            .unwrap();
        r.engine.lock().unwrap();
        if to == Protection::Passphrase {
            assert!(r.engine.unlock(Some(PASS)).is_err());
        }
        r.engine.unlock(Some("a different passphrase")).unwrap();
        assert_eq!(r.engine.clip(id).unwrap().body, "before rotation");
    }
}

#[test]
fn erase_removes_files_and_key() {
    let r = rig(Protection::Keychain);
    save(&r.engine, "gone soon");
    let header = std::fs::read_to_string(r.dir.path().join("vault.json")).unwrap();
    let id = serde_json::from_str::<serde_json::Value>(&header).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(r.store.get(&format!("vault-key:{id}")).unwrap().is_some());
    r.engine.erase_vault().unwrap();
    assert_eq!(r.engine.status().vault, VaultState::Uninitialised);
    assert!(r.store.get(&format!("vault-key:{id}")).unwrap().is_none());
    assert_eq!(std::fs::read_dir(r.dir.path()).unwrap().count(), 0);
}

// ------------------------------------------------------------------ security

#[test]
fn no_plaintext_reaches_the_disk() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    let needles = [
        "zebrafinch",
        "quokkatag",
        "narwhalcollection",
        "axolotlquery",
        "pangolinapp",
    ];
    let mut s = e.settings();
    s.track_source = true;
    s.diagnostics = true;
    e.update_settings(s).unwrap();
    let mut clip = text("the zebrafinch sings");
    clip.source_app = Some("pangolinapp".into());
    e.ingest(clip, Origin::Manual).unwrap();
    let id = find(e, "zebrafinch")[0];
    e.tag_clips(&[id], "quokkatag", true).unwrap();
    e.save_collection(
        None,
        &CollectionInput {
            name: "narwhalcollection".into(),
            color: "#69B8AE".into(),
            smart: false,
            match_all: true,
            rules: vec![],
        },
    )
    .unwrap();
    e.remember_search("axolotlquery").unwrap();
    e.ingest(
        RawClip {
            image: Some(picture(300, 200, 1)),
            ..Default::default()
        },
        Origin::Manual,
    )
    .unwrap();
    // Enough data to spill to the WAL and force index merges.
    for i in 0..400 {
        save(
            e,
            &format!("zebrafinch number {i} {}", "filler ".repeat(200)),
        );
    }
    let bak = r.dir.path().join("b.clipmorph");
    e.backup(&bak, PASS, &kdf()).unwrap();
    let check = |when: &str| {
        for n in needles {
            assert_eq!(
                files_contain(r.dir.path(), n.as_bytes()),
                Vec::<String>::new(),
                "{n} {when}"
            );
        }
        for (what, magic) in [
            ("SQLite header", &b"SQLite format 3"[..]),
            ("PNG header", b"\x89PNG\r\n"),
        ] {
            assert_eq!(
                files_contain(r.dir.path(), magic),
                Vec::<String>::new(),
                "{what} {when}"
            );
        }
    };
    assert!(
        r.dir.path().join("clipmorph.vault-wal").exists(),
        "the WAL must be part of this test"
    );
    check("while open");
    assert!(!e.diagnostics().contains("zebrafinch") && !e.diagnostics().contains("pangolin"));
    e.shutdown();
    check("after closing");
}

#[test]
fn secrets_are_blocked_and_only_the_reviewed_version_is_saved() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    let secret = "API_KEY=sk-example-secret-value";
    let CaptureOutcome::Blocked { review } = e.ingest(text(secret), Origin::Automatic).unwrap()
    else {
        panic!("not blocked")
    };
    assert_eq!(review.masked, "API_KEY=sk-***************");
    assert_eq!(e.overview().unwrap().total, 0);
    assert_eq!(e.status().pending_reviews, 1);
    // The description sent to the UI must not carry the secret either.
    assert!(!serde_json::to_string(&review)
        .unwrap()
        .contains("example-secret"));
    // Copying it again doesn't pile up.
    e.ingest(text(secret), Origin::Automatic).unwrap();
    assert_eq!(e.status().pending_reviews, 1);
    let review = &e.reviews()[0];
    let Some(CaptureOutcome::Saved { id, .. }) = e
        .resolve_review(&review.id, SensitiveChoice::SaveMasked { keep: vec![] })
        .unwrap()
    else {
        panic!()
    };
    let clip = e.clip(id).unwrap();
    assert_eq!(clip.body, "API_KEY=sk-***************");
    assert_eq!(clip.summary.sensitivity, "masked");
    assert_eq!(e.status().pending_reviews, 0);
    assert!(find(e, "secret-value").is_empty());

    e.ingest(text("password: Tr0ub4dor&3"), Origin::Manual)
        .unwrap();
    let id = e.reviews()[0].id.clone();
    assert!(e
        .resolve_review(&id, SensitiveChoice::Discard)
        .unwrap()
        .is_none());
    assert!(matches!(
        e.resolve_review(&id, SensitiveChoice::Discard),
        Err(Error::NotFound)
    ));

    e.ingest(text("password: Tr0ub4dor&3"), Origin::Manual)
        .unwrap();
    let id = e.reviews()[0].id.clone();
    let Some(CaptureOutcome::Saved { id, .. }) = e
        .resolve_review(&id, SensitiveChoice::SaveOriginal)
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(e.clip(id).unwrap().summary.sensitivity, "approved");

    // Locking forgets blocked items.
    e.ingest(text(secret), Origin::Automatic).unwrap();
    e.lock().unwrap();
    e.unlock(None).unwrap();
    assert!(e.reviews().is_empty());
}

#[test]
fn html_is_sanitised_and_hidden_secrets_drop_the_formatting() {
    let r = rig(Protection::Keychain);
    let mut c = text("hello bold");
    c.html = Some("<b onclick=x()>hello</b> bold<script>alert(1)</script>".into());
    let CaptureOutcome::Saved { id, kind } = r.engine.ingest(c, Origin::Automatic).unwrap() else {
        panic!()
    };
    assert_eq!(kind, Kind::Rich);
    let html = r.engine.clip(id).unwrap().html.unwrap();
    assert_eq!(html, "<b>hello</b> bold");
    let only_html = RawClip {
        html: Some("<h2>Rota</h2><p>Doors at 17:30</p>".into()),
        ..Default::default()
    };
    let CaptureOutcome::Saved { id, .. } = r.engine.ingest(only_html, Origin::Automatic).unwrap()
    else {
        panic!()
    };
    assert_eq!(r.engine.clip(id).unwrap().body, "Rota\nDoors at 17:30");
    let mut c = text("click here");
    c.html = Some("<b>click here</b><p>password=Tr0ub4dor&amp;3</p>".into());
    let CaptureOutcome::Saved { id, .. } = r.engine.ingest(c, Origin::Automatic).unwrap() else {
        panic!()
    };
    assert!(r.engine.clip(id).unwrap().html.is_none());
}

#[test]
fn policy_private_mode_exclusions_and_concealed_items() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    let reason = |o: CaptureOutcome| match o {
        CaptureOutcome::Skipped { reason, .. } => reason,
        _ => "saved",
    };
    e.set_private_mode(true).unwrap();
    assert_eq!(e.status().monitor, MonitorState::Private);
    for o in [Origin::Automatic, Origin::Manual] {
        assert_eq!(reason(e.ingest(text("private"), o).unwrap()), "private");
    }
    e.remember_search("private thing").unwrap();
    assert!(e.suggest("").unwrap().is_empty());
    e.set_private_mode(false).unwrap();

    e.set_excluded_app("KeePassXC.exe", true).unwrap();
    let from = |app: &str, t: &str| RawClip {
        source_app: Some(app.into()),
        ..text(t)
    };
    assert_eq!(
        reason(e.ingest(from("keepassxc", "a"), Origin::Automatic).unwrap()),
        "excluded"
    );
    let CaptureOutcome::Saved { id, .. } =
        e.ingest(from("Notepad", "b"), Origin::Automatic).unwrap()
    else {
        panic!()
    };
    assert_eq!(
        e.clip(id).unwrap().summary.source_app,
        None,
        "source tracking is off by default"
    );

    let hidden = || RawClip {
        concealed: true,
        ..text("hunter2")
    };
    assert_eq!(
        reason(e.ingest(hidden(), Origin::Automatic).unwrap()),
        "concealed"
    );
    assert!(matches!(
        e.ingest(hidden(), Origin::Manual).unwrap(),
        CaptureOutcome::Blocked { .. }
    ));
}

// ------------------------------------------------------------------ library

#[test]
fn duplicates_are_counted_not_repeated() {
    let r = rig(Protection::Keychain);
    let id = save(&r.engine, "same\nthing");
    save(&r.engine, "other");
    std::thread::sleep(std::time::Duration::from_millis(5));
    let CaptureOutcome::Duplicate { id: again, .. } = r
        .engine
        .ingest(text("same\r\nthing"), Origin::Automatic)
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(id, again);
    let o = r.engine.overview().unwrap();
    assert_eq!(
        (o.total, o.recent[0].id, o.recent[0].copy_count),
        (2, id, 2)
    );
    let img = || RawClip {
        image: Some(picture(64, 64, 3)),
        ..Default::default()
    };
    assert!(matches!(
        r.engine.ingest(img(), Origin::Automatic).unwrap(),
        CaptureOutcome::Saved { .. }
    ));
    assert!(matches!(
        r.engine.ingest(img(), Origin::Automatic).unwrap(),
        CaptureOutcome::Duplicate { .. }
    ));
}

#[test]
fn search_words_substrings_typos_operators_and_hostile_input() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    let a = save(e, "The clipboard manager keeps everything encrypted");
    let b = save(
        e,
        "fn encrypt_page(key: &Key) -> Vec<u8> {\n    let mut out = vec![];\n    out\n}",
    );
    let c = save(e, "https://github.com/LoganthP/IconMorph");
    let mode = |t: &str| {
        e.search(&Query {
            text: t.into(),
            limit: 9,
            ..Default::default()
        })
        .unwrap()
        .mode
    };
    assert_eq!(find(e, "encrypted"), [a]);
    assert_eq!(find(e, "encry").len(), 2);
    assert_eq!(find(e, "encrypt_page"), [b]);
    assert_eq!(find(e, "board"), [a]);
    assert_eq!(mode("board"), MatchMode::Contains);
    assert_eq!(find(e, "clipbaord managr"), [a]);
    assert_eq!(mode("clipbaord"), MatchMode::Similar);
    assert_eq!(find(e, "type:url"), [c]);
    assert_eq!(find(e, "type:code encrypt"), [b]);
    assert_eq!(find(e, "lang:rust"), [b]);
    assert_eq!(find(e, "iconmorph"), [c]);
    assert!(find(e, "after:2999-01-01").is_empty());
    assert_eq!(find(e, "after:yesterday").len(), 3);
    for hostile in [
        "\"",
        "* OR 1",
        "'; DROP TABLE clips;--",
        "NEAR(a b)",
        "((((",
        "%_%",
        "a\u{0}b",
        "\u{1}",
        "-",
        "🦀🦀🦀",
        "body:x",
    ] {
        if let Err(err) = e.search(&Query {
            text: hostile.into(),
            limit: 5,
            ..Default::default()
        }) {
            panic!("{hostile:?}: {err}");
        }
        e.suggest(hostile).unwrap();
    }
    let hit = e
        .search(&Query {
            text: "manager".into(),
            limit: 1,
            ..Default::default()
        })
        .unwrap();
    assert!(hit.items[0]
        .snippet
        .as_ref()
        .unwrap()
        .contains("\u{1}manager\u{2}"));
    assert!(e
        .suggest("encr")
        .unwrap()
        .iter()
        .any(|s| s.value == "encrypted"));
    assert!(e
        .search(&Query {
            text: "x".repeat(2000),
            ..Default::default()
        })
        .is_err());
    // Deleting removes the clip from every index.
    e.delete_clips(&[a]).unwrap();
    assert!(find(e, "manager").is_empty() && find(e, "board").is_empty());
}

#[test]
fn paging_and_sorting() {
    let r = rig(Protection::Keychain);
    for i in 0..25 {
        save(&r.engine, &format!("note number {i}"));
    }
    let page = |offset, sort| {
        r.engine
            .search(&Query {
                offset,
                limit: 10,
                sort,
                ..Default::default()
            })
            .unwrap()
    };
    let p = page(20, Sort::Newest);
    assert_eq!((p.items.len(), p.total), (5, 25));
    assert_eq!(page(0, Sort::Oldest).items[0].preview, "note number 0");
    assert_eq!(page(0, Sort::Newest).items[0].preview, "note number 24");
}

#[test]
fn organising_with_tags_flags_and_smart_collections() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    let a = save(e, "alpha report 100%");
    let b = save(e, "beta report");
    e.tag_clips(&[a, b], "Work", true).unwrap();
    e.tag_clips(&[b], "work", false).unwrap();
    assert_eq!(find(e, "tag:work"), [a]);
    assert_eq!(find(e, "work"), [a], "tags are searchable as text");
    let tag = &e.tags().unwrap()[0];
    e.update_tag(tag.id, "Office", "#E98F72").unwrap();
    assert_eq!(find(e, "office"), [a]);
    assert!(find(e, "work").is_empty());

    let input = |name: &str, smart, rules: &[(&str, &str, &str)]| CollectionInput {
        name: name.into(),
        color: "#69B8AE".into(),
        smart,
        match_all: true,
        rules: rules
            .iter()
            .map(|(f, o, v)| Rule {
                field: (*f).into(),
                op: (*o).into(),
                value: (*v).into(),
            })
            .collect(),
    };
    let plain = e
        .save_collection(None, &input("Reports", false, &[]))
        .unwrap();
    assert!(e
        .save_collection(None, &input("reports", false, &[]))
        .is_err());
    e.move_clips(&[a, b], Some(plain)).unwrap();
    let smart = e
        .save_collection(
            None,
            &input(
                "Percent",
                true,
                &[("text", "contains", "100%"), ("tag", "is", "office")],
            ),
        )
        .unwrap();
    let list = e.collections().unwrap();
    assert_eq!(list.iter().map(|c| c.count).collect::<Vec<_>>(), [2, 1]);
    assert!(e.move_clips(&[a], Some(smart)).is_err());
    assert!(e
        .save_collection(None, &input("Bad", true, &[("text", "drop", "x")]))
        .is_err());
    assert!(e.save_collection(None, &input("Empty", true, &[])).is_err());
    let q = Query {
        collection_id: Some(smart),
        text: "alpha".into(),
        limit: 9,
        ..Default::default()
    };
    assert_eq!(e.search(&q).unwrap().total, 1);
    e.reorder_collections(&[smart, plain]).unwrap();
    assert_eq!(e.collections().unwrap()[0].id, smart);
    e.delete_collection(plain).unwrap();
    assert_eq!(
        e.overview().unwrap().total,
        2,
        "deleting a collection keeps its clips"
    );
    e.delete_tag(e.tags().unwrap()[0].id).unwrap();
    assert!(find(e, "office").is_empty());
    e.set_flag(&[a], "pinned", true).unwrap();
    assert_eq!(find(e, "is:pinned"), [a]);
    assert!(e.set_flag(&[a], "id", true).is_err());
}

#[test]
fn colours_from_text_and_images_are_explorable() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    save(e, "#69B8AE");
    let css = save(
        e,
        ".a {\n  color: #6AB9AF;\n  background: rgb(233, 143, 114);\n}",
    );
    e.ingest(
        RawClip {
            image: Some(picture(200, 200, 2)),
            ..Default::default()
        },
        Origin::Automatic,
    )
    .unwrap();
    let near = e.colors("rgb(105,184,174)", 5.0, false).unwrap();
    assert_eq!(near[0].info.hex, "#69B8AE");
    assert_eq!(near[1].info.hex, "#6AB9AF");
    assert!(e.colors("hsl(172, 36%, 57%)", 3.0, false).unwrap().len() >= 2);
    assert!(e
        .colors("salmon", 50.0, false)
        .unwrap()
        .iter()
        .any(|c| c.info.hex == "#E98F72"));
    assert!(e
        .colors("", 0.0, true)
        .unwrap()
        .iter()
        .all(|c| c.from_images));
    assert_eq!(e.clips_with_color("#6AB9AF").unwrap()[0].id, css);
    assert!(find(e, "#E98F72").contains(&css));
}

#[test]
fn images_keep_pixels_and_near_duplicates_are_linked() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    let mut ids = vec![];
    for (w, h, seed) in [(640, 480, 1), (320, 240, 1), (640, 480, 5)] {
        let CaptureOutcome::Saved { id, .. } = e
            .ingest(
                RawClip {
                    image: Some(picture(w, h, seed)),
                    ..Default::default()
                },
                Origin::Automatic,
            )
            .unwrap()
        else {
            panic!()
        };
        ids.push(id);
    }
    let d = e.clip(ids[0]).unwrap();
    assert_eq!(
        d.near_duplicates.iter().map(|c| c.id).collect::<Vec<_>>(),
        [ids[1]]
    );
    assert!(!d.palette.is_empty());
    let back = clipmorph_core::imaging::decode_png(&e.full_image(ids[0]).unwrap()).unwrap();
    assert!(back.rgba == picture(640, 480, 1).rgba);
    assert!(e.thumbnail(ids[0]).unwrap().starts_with(b"\x89PNG"));
}

#[test]
fn retention_removes_old_clips_but_keeps_what_was_kept_on_purpose() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    let ids: Vec<i64> = (0..10).map(|i| save(e, &format!("clip {i}"))).collect();
    e.set_flag(&[ids[0]], "pinned", true).unwrap();
    e.set_flag(&[ids[1]], "favourite", true).unwrap();
    let mut s = e.settings();
    s.retention_clips = 5;
    e.update_settings(s).unwrap();
    assert_eq!(e.overview().unwrap().total, 5);
    assert!(
        e.clip(ids[0]).is_ok()
            && e.clip(ids[1]).is_ok()
            && e.clip(ids[2]).is_err()
            && e.clip(ids[9]).is_ok()
    );
    assert_eq!(e.clear_history(true).unwrap(), 3);
    assert_eq!(e.clear_history(false).unwrap(), 2);
    assert_eq!(e.overview().unwrap().total, 0);
    assert!(find(e, "clip").is_empty());
}

#[test]
fn settings_persist_and_reject_nonsense() {
    let r = rig(Protection::Keychain);
    let mut s = r.engine.settings();
    s.theme = "dark".into();
    s.retention_days = 7;
    r.engine.update_settings(s.clone()).unwrap();
    s.theme = "neon".into();
    assert!(r.engine.update_settings(s).is_err());
    r.engine.lock().unwrap();
    r.engine.unlock(None).unwrap();
    assert_eq!(r.engine.settings().theme, "dark");
    assert_eq!(r.engine.settings().retention_days, 7);
}

fn translated(source: &str, result: &str) -> clipmorph_core::history::NewTranslation {
    clipmorph_core::history::NewTranslation {
        source: source.into(),
        result: result.into(),
        from: "en".into(),
        to: "hi".into(),
    }
}

#[test]
fn translation_history_is_private_searchable_and_deletable() {
    use clipmorph_core::history::Kept;
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    assert_eq!(
        e.save_translation(translated("harbour lights", "बंदरगाह"))
            .unwrap(),
        Kept::Saved
    );
    e.save_translation(translated("100% sure", "पक्का")).unwrap();
    // Saved again: moved up, not repeated.
    e.save_translation(translated("harbour lights", "बंदरगाह की रोशनी"))
        .unwrap();
    let all = e.translations("", 0, 50).unwrap();
    assert_eq!(all.total, 2);
    assert_eq!(all.items[0].result, "बंदरगाह की रोशनी");
    assert_eq!(e.translations("HARBOUR", 0, 50).unwrap().total, 1);
    assert_eq!(e.translations("रोशनी", 0, 50).unwrap().total, 1);
    // Wildcards in a search are plain text.
    assert_eq!(e.translations("0%", 0, 50).unwrap().total, 1);
    assert_eq!(e.translations("_", 0, 50).unwrap().total, 0);
    assert_eq!(e.translations("", 1, 50).unwrap().items.len(), 1);

    let key = "STRIPE_KEY=sk_live_51HxQ2eLkdIwHu7ixT";
    assert_eq!(
        e.save_translation(translated(key, "x")).unwrap(),
        Kept::LooksSecret
    );
    e.set_private_mode(true).unwrap();
    assert_eq!(
        e.save_translation(translated("private words", "x"))
            .unwrap(),
        Kept::Off
    );
    e.set_private_mode(false).unwrap();
    let mut s = e.settings();
    assert!(s.keep_translations);
    s.keep_translations = false;
    e.update_settings(s).unwrap();
    assert_eq!(
        e.save_translation(translated("history is off", "x"))
            .unwrap(),
        Kept::Off
    );
    assert!(e.save_translation(translated(" ", "x")).is_err());
    assert_eq!(e.translations("", 0, 50).unwrap().total, 2);
    assert_eq!(
        files_contain(r.dir.path(), b"harbour"),
        Vec::<String>::new()
    );

    assert!(e.delete_translations(&[]).is_err());
    assert_eq!(e.delete_translations(&[all.items[0].id]).unwrap(), 1);
    assert_eq!(
        e.translations("", 0, 50).unwrap().items[0].source,
        "100% sure"
    );
    // Deleting clips leaves translations alone, and the other way round.
    save(e, "a clip");
    e.clear_history(false).unwrap();
    assert_eq!(e.translations("", 0, 50).unwrap().total, 1);
    save(e, "another clip");
    assert_eq!(e.clear_translations().unwrap(), 1);
    assert_eq!(e.overview().unwrap().total, 1);
    e.lock().unwrap();
    assert!(e.translations("", 0, 50).is_err());
}

// ------------------------------------------------------------------ backups

#[test]
fn backup_restores_into_another_vault_and_merges() {
    let a = rig(Protection::Keychain);
    let id = save(&a.engine, "backed up text");
    a.engine.tag_clips(&[id], "keep", true).unwrap();
    let col = a
        .engine
        .save_collection(
            None,
            &CollectionInput {
                name: "Box".into(),
                color: "#69B8AE".into(),
                smart: false,
                match_all: true,
                rules: vec![],
            },
        )
        .unwrap();
    a.engine.move_clips(&[id], Some(col)).unwrap();
    // Large enough to need many encrypted chunks.
    a.engine
        .ingest(
            RawClip {
                image: Some(picture(1200, 900, 4)),
                ..Default::default()
            },
            Origin::Manual,
        )
        .unwrap();
    a.engine
        .save_translation(translated("good morning", "सुप्रभात"))
        .unwrap();
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("my.clipmorph");
    a.engine.backup(&file, PASS, &kdf()).unwrap();
    assert_eq!(
        std::fs::read_dir(out.path()).unwrap().count(),
        1,
        "temporary files must be gone"
    );

    let b = rig(Protection::Passphrase);
    save(&b.engine, "backed up text");
    save(&b.engine, "only in b");
    let rep = b.engine.restore(&file, PASS, b.dir.path()).unwrap();
    assert_eq!((rep.added, rep.already_present), (1, 1));
    assert_eq!(b.engine.translations("morning", 0, 9).unwrap().total, 1);
    b.engine.clear_history(false).unwrap();
    let rep = b.engine.restore(&file, PASS, b.dir.path()).unwrap();
    assert_eq!(rep.added, 2);
    let hit = find(&b.engine, "backed tag:keep");
    let clip = b.engine.clip(hit[0]).unwrap();
    assert_eq!(
        b.engine.collections().unwrap()[0].id,
        clip.summary.collection_id.unwrap()
    );
    assert_eq!(
        b.engine.restore(&file, PASS, b.dir.path()).unwrap().added,
        0
    );
    assert_eq!(
        files_contain(b.dir.path(), b"backed up"),
        Vec::<String>::new()
    );
}

#[test]
fn bad_backups_change_nothing() {
    let r = rig(Protection::Keychain);
    save(&r.engine, "original");
    let file = r.dir.path().join("x.clipmorph");
    r.engine.backup(&file, PASS, &kdf()).unwrap();
    let good = std::fs::read(&file).unwrap();
    let try_with = |bytes: &[u8], pass: &str| {
        std::fs::write(&file, bytes).unwrap();
        r.engine.restore(&file, pass, r.dir.path()).unwrap_err()
    };
    assert!(matches!(
        try_with(&good, "not the passphrase"),
        Error::WrongPassphrase
    ));
    assert!(matches!(try_with(b"hello", PASS), Error::InvalidBackup(_)));
    assert!(matches!(
        try_with(&good[..good.len() - 10], PASS),
        Error::InvalidBackup(_)
    ));
    assert!(matches!(
        try_with(&good[..good.len() / 2], PASS),
        Error::InvalidBackup(_)
    ));
    for at in [30, 200, good.len() / 2, good.len() - 1] {
        let mut bad = good.clone();
        bad[at] ^= 0x10;
        try_with(&bad, PASS);
    }
    assert_eq!(r.engine.overview().unwrap().total, 1);
    let left: Vec<_> = std::fs::read_dir(r.dir.path())
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "temporary files must be gone");
}

// ------------------------------------------------------------------ OCR and translation

#[test]
fn text_inside_images_becomes_searchable() {
    if !clipmorph_core::ocr::status().available {
        eprintln!("SKIPPED: no OCR engine");
        return;
    }
    let r = rig(Protection::Keychain);
    let png = include_bytes!("fixtures/invoice.png");
    let image = clipmorph_core::imaging::decode_png(png).unwrap();
    let CaptureOutcome::Saved { id, .. } = r
        .engine
        .ingest(
            RawClip {
                image: Some(image),
                ..Default::default()
            },
            Origin::Manual,
        )
        .unwrap()
    else {
        panic!()
    };
    assert!(find(&r.engine, "invoice").is_empty());
    r.engine.request_ocr(id).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while r.engine.clip(id).unwrap().summary.ocr_state == "queued" {
        assert!(std::time::Instant::now() < end, "OCR didn't finish");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let clip = r.engine.clip(id).unwrap();
    assert_eq!(clip.summary.ocr_state, "done");
    assert_eq!(find(&r.engine, "invoice"), [id]);
    // The fixture shows a password: the index must only hold the masked version.
    assert!(clip.ocr_masked, "{:?}", clip.ocr_text);
    assert!(!clip.ocr_text.unwrap().contains("Tr0ub4dor"));
    assert!(find(&r.engine, "Tr0ub4dor").is_empty());
    assert!(r
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|e| matches!(e, Event::OcrFinished { state: "done", .. })));
}

#[test]
fn translation_needs_setup_and_an_unused_ticket() {
    let r = rig(Protection::Keychain);
    let e = &r.engine;
    assert!(matches!(
        e.prepare_translation("hi".into(), "en", "es"),
        Err(Error::Translation(_))
    ));
    assert!(matches!(
        e.send_translation("made-up"),
        Err(Error::Translation(_))
    ));
    let mut s = e.settings();
    s.translation_provider = "libretranslate".into();
    s.translation_url = "http://127.0.0.1:9".into();
    e.update_settings(s).unwrap();
    let first = e.prepare_translation("hi".into(), "en", "es").unwrap();
    let second = e.prepare_translation("hi".into(), "en", "es").unwrap();
    assert!(e
        .send_translation(&first.ticket)
        .unwrap_err()
        .to_string()
        .contains("replaced"));
    assert!(e
        .send_translation(&second.ticket)
        .unwrap_err()
        .to_string()
        .contains("reach"));
    assert!(e
        .send_translation(&second.ticket)
        .unwrap_err()
        .to_string()
        .contains("already used"));
    e.set_translation_key(Some("abc")).unwrap();
    assert!(e.has_translation_key());
    e.set_translation_key(None).unwrap();
    assert!(!e.has_translation_key());
}

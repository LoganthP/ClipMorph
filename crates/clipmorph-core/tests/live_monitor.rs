//! Whole pipeline against the real system clipboard: native event → policy → encrypted vault.
//! Skipped where there is no clipboard unless `CLIPMORPH_NATIVE_TESTS` is set.

use clipmorph_core::{
    crypto::KdfParams, secrets::MemoryStore, CopyAs, Engine, EngineOptions, MonitorState,
    Protection,
};
use clipmorph_platform::{capabilities, ClipboardAccess, SupportLevel, WriteRequest};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

fn wait(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    false
}

#[test]
fn monitoring_captures_pauses_and_stops() {
    let level = capabilities().monitoring.level;
    let usable = matches!(level, SupportLevel::Supported | SupportLevel::Limited)
        && ClipboardAccess::new()
            .write(&WriteRequest::Text("probe".into()))
            .is_ok();
    if !usable {
        assert!(
            std::env::var_os("CLIPMORPH_NATIVE_TESTS").is_none(),
            "no clipboard"
        );
        eprintln!("SKIPPED: no clipboard in this environment");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let e = Engine::new(EngineOptions {
        data_dir: dir.path().into(),
        store: Arc::new(MemoryStore::default()),
        kdf: KdfParams::default(),
        on_event: Box::new(|_| {}),
    });
    e.create_vault(Protection::Keychain, None).unwrap();
    let other_app = ClipboardAccess::new();
    let copy = |t: &str| other_app.write(&WriteRequest::Text(t.into())).unwrap();
    let total = || e.overview().unwrap().total;

    copy("copied before consent");
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(
        total(),
        0,
        "nothing may be captured before the user opts in"
    );

    let mut s = e.settings();
    s.monitoring = true;
    e.update_settings(s).unwrap();
    assert_eq!(e.status().monitor, MonitorState::Active);
    copy("first automatic clip");
    assert!(wait(|| total() == 1));
    copy("password=Tr0ub4dor&3");
    assert!(wait(|| e.status().pending_reviews == 1));
    assert_eq!(total(), 1);

    e.set_paused(true);
    assert_eq!(e.status().monitor, MonitorState::Paused);
    copy("while paused");
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(total(), 1);
    e.set_paused(false);
    copy("after resume");
    assert!(wait(|| total() == 2));

    // Copying back works and doesn't capture itself again.
    let id = e.overview().unwrap().recent[1].id;
    e.copy_clip(id, CopyAs::Original).unwrap();
    std::thread::sleep(Duration::from_millis(900));
    let clip = e.clip(id).unwrap().summary;
    assert_eq!((clip.copy_count, clip.use_count), (1, 1));

    e.set_private_mode(true).unwrap();
    copy("in private");
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(total(), 2);
    e.set_private_mode(false).unwrap();
    assert_eq!(e.status().monitor, MonitorState::Active);

    let started = Instant::now();
    e.lock().unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    copy("while locked");
    std::thread::sleep(Duration::from_millis(700));
    e.unlock(None).unwrap();
    assert_eq!(total(), 2);
    e.shutdown();
}

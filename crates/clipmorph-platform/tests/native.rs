//! Real clipboard integration tests: they use the OS clipboard, so they run one at a time and only
//! where a clipboard exists. Set `CLIPMORPH_NATIVE_TESTS=1` to turn a missing clipboard from a
//! skip into a failure (CI does this).

use clipmorph_platform::*;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

static SERIAL: Mutex<()> = Mutex::new(());

fn available() -> bool {
    let ok = capabilities().monitoring.level != SupportLevel::Unavailable
        && ClipboardAccess::new()
            .write(&WriteRequest::Text("probe".into()))
            .is_ok();
    assert!(
        ok || std::env::var_os("CLIPMORPH_NATIVE_TESTS").is_none(),
        "native tests were required but there is no usable clipboard"
    );
    if !ok {
        eprintln!("SKIPPED: no clipboard in this environment");
    }
    ok
}

fn wait_for(count: &AtomicUsize, at_least: usize) -> bool {
    let end = Instant::now() + Duration::from_secs(4);
    while Instant::now() < end {
        if count.load(Ordering::SeqCst) >= at_least {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn text_html_and_images_round_trip() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !available() {
        return;
    }
    let clip = ClipboardAccess::new();
    let text = "Grüße — こんにちは 👋\nsecond line";
    clip.write(&WriteRequest::Text(text.into())).unwrap();
    let got = clip.read(ReadLimits::default()).unwrap();
    assert_eq!(got.text.unwrap().replace("\r\n", "\n"), text);
    assert!(got.image.is_none());

    clip.write(&WriteRequest::Html {
        html: "<b>bold</b> move".into(),
        plain: "bold move".into(),
    })
    .unwrap();
    let got = clip.read(ReadLimits::default()).unwrap();
    assert_eq!(got.text.as_deref(), Some("bold move"));
    assert!(got.html.unwrap().contains("<b>bold</b>"));

    let mut rgba = Vec::new();
    for i in 0..(16 * 9u32) {
        rgba.extend([(i % 256) as u8, 120, 200, 255]);
    }
    clip.write(&WriteRequest::Image(RawImage {
        width: 16,
        height: 9,
        rgba: rgba.clone(),
    }))
    .unwrap();
    let img = clip.read(ReadLimits::default()).unwrap().image.unwrap();
    assert_eq!((img.width, img.height), (16, 9));
    assert_eq!(img.rgba, rgba);
}

#[test]
fn oversized_content_is_refused_with_a_reason() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !available() {
        return;
    }
    let clip = ClipboardAccess::new();
    clip.write(&WriteRequest::Text("x".repeat(4096))).unwrap();
    let limits = ReadLimits {
        max_text_bytes: 1024,
        ..Default::default()
    };
    match clip.read(limits) {
        Err(e @ ClipboardError::TooLarge { .. }) => assert!(e.to_string().contains("too large")),
        Err(e) => panic!("wrong error: {e}"),
        Ok(_) => panic!("oversized text was accepted"),
    }
}

#[test]
fn listener_reports_changes_and_stops_completely() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    if !available() || capabilities().monitoring.level == SupportLevel::ManualOnly {
        return;
    }
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    let listener = Listener::start(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    })
    .unwrap();
    let clip = ClipboardAccess::new();
    clip.write(&WriteRequest::Text("first".into())).unwrap();
    assert!(wait_for(&count, 1), "no event for the first change");
    let before = count.load(Ordering::SeqCst);
    // A second owner, so the selection really changes hands on X11.
    let other = ClipboardAccess::new();
    other.write(&WriteRequest::Text("second".into())).unwrap();
    assert!(
        wait_for(&count, before + 1),
        "no event for the second change"
    );

    let started = Instant::now();
    drop(listener);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "stop must not hang"
    );
    let after = count.load(Ordering::SeqCst);
    clip.write(&WriteRequest::Text("after stop".into()))
        .unwrap();
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(count.load(Ordering::SeqCst), after, "event after stop");

    // Restarting must work (pause/resume).
    let seen = count.clone();
    let again = Listener::start(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    })
    .unwrap();
    other.write(&WriteRequest::Text("resumed".into())).unwrap();
    assert!(wait_for(&count, after + 1), "no event after resuming");
    drop(again);
}

#[cfg(target_os = "linux")]
#[test]
fn wayland_is_reported_as_manual_only() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "print_monitoring_level",
            "--nocapture",
            "--ignored",
        ])
        .env("WAYLAND_DISPLAY", "wayland-0")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("LEVEL=ManualOnly"));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "helper for wayland_is_reported_as_manual_only"]
fn print_monitoring_level() {
    println!("LEVEL={:?}", capabilities().monitoring.level);
    assert!(Listener::start(|| {}).is_err());
}

//! Local text recognition. Two providers, both on-device:
//! * Windows: the built-in Windows.Media.Ocr engine.
//! * Everywhere: a Tesseract installation, fed through pipes so no image touches the disk.

use crate::{imaging, Error, Result};
use clipmorph_platform::RawImage;
use serde::Serialize;
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    pub available: bool,
    pub engine: Option<String>,
    pub languages: Vec<String>,
    pub detail: String,
}

enum Provider {
    #[cfg(windows)]
    Windows,
    Tesseract(PathBuf),
}

const TIMEOUT: Duration = Duration::from_secs(90);

fn command(path: &PathBuf) -> Command {
    let mut c = Command::new(path);
    // One background thread is plenty; the default would use every core.
    c.env("OMP_THREAD_LIMIT", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn tesseract() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("CLIPMORPH_TESSERACT") {
        return Some(p.into()).filter(|p: &PathBuf| p.is_file());
    }
    let exe = if cfg!(windows) {
        "tesseract.exe"
    } else {
        "tesseract"
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| {
            std::env::split_paths(&p)
                .filter(|p| p.is_absolute())
                .collect()
        })
        .unwrap_or_default();
    // Apps started from the desktop often don't inherit the shell's PATH.
    if cfg!(windows) {
        for v in ["ProgramFiles", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(v) {
                dirs.push(PathBuf::from(&base).join("Tesseract-OCR"));
                dirs.push(PathBuf::from(&base).join("Programs/Tesseract-OCR"));
            }
        }
    } else {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    }
    dirs.into_iter().map(|d| d.join(exe)).find(|p| p.is_file())
}

fn tesseract_languages(path: &PathBuf) -> Vec<String> {
    let Ok(out) = command(path)
        .arg("--list-langs")
        .stdin(Stdio::null())
        .output()
    else {
        return vec![];
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "osd")
        .map(String::from)
        .collect()
}

pub fn status() -> OcrStatus {
    #[cfg(windows)]
    if let Some(languages) = windows_ocr::languages() {
        return OcrStatus {
            available: true,
            engine: Some("Windows text recognition".into()),
            languages,
            detail: "Built into Windows. Images never leave this PC.".into(),
        };
    }
    if let Some(path) = tesseract() {
        let languages = tesseract_languages(&path);
        if !languages.is_empty() {
            return OcrStatus {
                available: true,
                engine: Some("Tesseract".into()),
                languages,
                detail: "Installed on this computer. Images never leave it.".into(),
            };
        }
    }
    OcrStatus {
        available: false,
        engine: None,
        languages: vec![],
        detail: if cfg!(windows) {
            "No Windows OCR language pack was found. Add one in Windows Settings › Time & language › Language, or install Tesseract."
        } else if cfg!(target_os = "macos") {
            "Install Tesseract to search text in images: brew install tesseract"
        } else {
            "Install Tesseract to search text in images, for example: sudo apt install tesseract-ocr"
        }
        .into(),
    }
}

fn provider() -> Option<Provider> {
    #[cfg(windows)]
    if windows_ocr::languages().is_some() {
        return Some(Provider::Windows);
    }
    tesseract().map(Provider::Tesseract)
}

/// Returns `(text, engine)`. Checks `cancel` continuously and stops the engine when it is set.
pub fn recognise(
    image: &RawImage,
    language: &str,
    cancel: &AtomicBool,
) -> Result<(String, &'static str)> {
    let Some(provider) = provider() else {
        return Err(Error::OcrUnavailable(status().detail));
    };
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    match provider {
        #[cfg(windows)]
        Provider::Windows => {
            windows_ocr::recognise(image, language, cancel).map(|t| (t, "windows"))
        }
        Provider::Tesseract(path) => {
            run_tesseract(&path, image, language, cancel).map(|t| (t, "tesseract"))
        }
    }
}

fn run_tesseract(
    path: &PathBuf,
    image: &RawImage,
    language: &str,
    cancel: &AtomicBool,
) -> Result<String> {
    // The value reaches a command line, so only the shapes Tesseract uses are allowed.
    let valid = !language.is_empty()
        && language.len() <= 40
        && language
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'+');
    let language = if valid { language } else { "eng" };
    let mut buf = imaging::to_buffer(image)?;
    // Screen text is small; Tesseract was trained on roughly 300 dpi scans.
    if buf.width().max(buf.height()) < 2000 {
        buf = image::imageops::resize(
            &buf,
            buf.width() * 2,
            buf.height() * 2,
            image::imageops::FilterType::CatmullRom,
        );
    }
    let png = imaging::encode_png(&buf)?;
    drop(buf);
    let mut child = command(path)
        .args(["stdin", "stdout", "-l", language, "--psm", "3"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| {
            Error::OcrUnavailable("Tesseract is installed but couldn't be started.".into())
        })?;
    let mut stdin = child.stdin.take().expect("piped");
    let mut stdout = child.stdout.take().expect("piped");
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&png);
    });
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.by_ref().take(4 << 20).read_to_end(&mut out);
        out
    });
    let started = Instant::now();
    let result = loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break Ok(()),
            Ok(Some(_)) => break Err(Error::OcrUnavailable(format!(
                "Tesseract couldn't read this image. Check that its \"{language}\" language data is installed."
            ))),
            Ok(None) if cancel.load(Ordering::SeqCst) => break Err(Error::Cancelled),
            Ok(None) if started.elapsed() > TIMEOUT => {
                break Err(Error::OcrUnavailable("Reading text took too long and was stopped.".into()))
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => break Err(e.into()),
        }
    };
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = writer.join();
    let out = reader.join().unwrap_or_default();
    result?;
    Ok(tidy(&String::from_utf8_lossy(&out)))
}

fn tidy(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(windows)]
mod windows_ocr {
    use super::*;
    use windows::{
        core::HSTRING,
        Globalization::Language,
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
        Storage::Streams::DataWriter,
        Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
    };
    use windows_future::AsyncStatus;

    fn init() {
        // SAFETY: balanced by thread exit; repeated initialisation on one thread is allowed.
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
    }

    pub fn languages() -> Option<Vec<String>> {
        init();
        OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
        let list = OcrEngine::AvailableRecognizerLanguages().ok()?;
        let tags: Vec<String> = (0..list.Size().ok()?)
            .filter_map(|i| {
                list.GetAt(i)
                    .ok()?
                    .LanguageTag()
                    .ok()
                    .map(|t| t.to_string())
            })
            .collect();
        (!tags.is_empty()).then_some(tags)
    }

    pub fn recognise(image: &RawImage, language: &str, cancel: &AtomicBool) -> Result<String> {
        init();
        let fail = |_: windows::core::Error| {
            Error::OcrUnavailable("Windows couldn't read text in this image.".into())
        };
        let engine = Language::CreateLanguage(&HSTRING::from(language))
            .and_then(|l| OcrEngine::TryCreateFromLanguage(&l))
            .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())
            .map_err(fail)?;
        let max = OcrEngine::MaxImageDimension().map_err(fail)?;
        let mut buf = imaging::to_buffer(image)?;
        let edge = buf.width().max(buf.height());
        if edge > max {
            let s = max as f64 / edge as f64;
            let size = |v: u32| ((v as f64 * s) as u32).max(1);
            buf = image::imageops::thumbnail(&buf, size(buf.width()), size(buf.height()));
        }
        let (w, h) = buf.dimensions();
        let mut bgra = buf.into_raw();
        for p in bgra.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        let writer = DataWriter::new().map_err(fail)?;
        writer.WriteBytes(&bgra).map_err(fail)?;
        let buffer = writer.DetachBuffer().map_err(fail)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            w as i32,
            h as i32,
        )
        .map_err(fail)?;
        let op = engine.RecognizeAsync(&bitmap).map_err(fail)?;
        let started = Instant::now();
        while op.Status().map_err(fail)? == AsyncStatus::Started {
            if cancel.load(Ordering::SeqCst) || started.elapsed() > TIMEOUT {
                let _ = op.Cancel();
                return Err(Error::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let lines = op.GetResults().and_then(|r| r.Lines()).map_err(fail)?;
        let mut out = String::new();
        for i in 0..lines.Size().map_err(fail)? {
            out.push_str(
                &lines
                    .GetAt(i)
                    .and_then(|l| l.Text())
                    .map_err(fail)?
                    .to_string(),
            );
            out.push('\n');
        }
        Ok(tidy(&out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_stops_before_and_during_recognition() {
        if !status().available {
            eprintln!("SKIPPED: no OCR engine");
            return;
        }
        let img = imaging::tests::picture(1900, 1900, 7);
        let flag = std::sync::Arc::new(AtomicBool::new(true));
        assert!(matches!(
            recognise(&img, "eng", &flag),
            Err(Error::Cancelled)
        ));
        flag.store(false, Ordering::SeqCst);
        let f = flag.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            f.store(true, Ordering::SeqCst);
        });
        let started = Instant::now();
        let r = recognise(&img, "eng", &flag);
        // Fast machines may finish first; either way it must not run on.
        assert!(matches!(r, Err(Error::Cancelled) | Ok(_)));
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn hostile_language_values_never_reach_the_command_line() {
        if !status().available || cfg!(windows) {
            return;
        }
        let img = imaging::tests::picture(60, 30, 1);
        assert!(recognise(&img, "eng --psm 0; rm -rf", &AtomicBool::new(false)).is_ok());
    }
}

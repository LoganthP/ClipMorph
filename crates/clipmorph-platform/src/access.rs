use crate::{ClipboardError, Result};
use std::{borrow::Cow, sync::Mutex, time::Duration};

#[derive(Clone)]
pub struct RawImage {
    pub width: u32,
    pub height: u32,
    /// Straight-alpha RGBA, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// What was on the clipboard. `Debug` is intentionally not derived: contents must never reach a log.
#[derive(Clone, Default)]
pub struct RawClip {
    pub text: Option<String>,
    /// Can be present without `text` when the copying app offers only HTML.
    pub html: Option<String>,
    pub image: Option<RawImage>,
    pub source_app: Option<String>,
    pub concealed: bool,
}

#[derive(Clone, Copy)]
pub struct ReadLimits {
    pub max_text_bytes: usize,
    pub max_pixels: u64,
    pub rich_text: bool,
    pub images: bool,
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self {
            max_text_bytes: 2 * 1024 * 1024,
            max_pixels: 40_000_000,
            rich_text: true,
            images: true,
        }
    }
}

pub enum WriteRequest {
    Text(String),
    Html { html: String, plain: String },
    Image(RawImage),
}

/// Owns the OS clipboard handle. On X11/Wayland the copying process must stay alive to serve
/// pastes, so the app keeps one of these for its whole lifetime.
pub struct ClipboardAccess {
    inner: Mutex<Option<arboard::Clipboard>>,
}

impl Default for ClipboardAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardAccess {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    fn with<T>(
        &self,
        f: impl Fn(&mut arboard::Clipboard) -> std::result::Result<T, arboard::Error>,
    ) -> Result<T> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(arboard::Clipboard::new().map_err(map_error)?);
        }
        let clipboard = guard.as_mut().expect("just initialised");
        // Another process may hold the clipboard open for a few milliseconds. Back off, then give up
        // with an error the user can understand.
        let mut delay = 15;
        loop {
            match f(clipboard) {
                Err(arboard::Error::ClipboardOccupied) if delay <= 240 => {
                    std::thread::sleep(Duration::from_millis(delay));
                    delay *= 2;
                }
                other => return other.map_err(map_error),
            }
        }
    }

    pub fn read(&self, limits: ReadLimits) -> Result<RawClip> {
        let mut clip = RawClip {
            source_app: crate::source_app(),
            concealed: crate::is_concealed(),
            ..Default::default()
        };
        // Text wins over images: spreadsheets and office apps offer a rendered picture of the
        // same cells, and the text is what people mean to keep.
        match self.with(|c| c.get_text()) {
            Ok(text) if !text.trim().is_empty() => {
                if text.len() > limits.max_text_bytes {
                    return Err(ClipboardError::TooLarge {
                        actual: (text.len() as u64).div_ceil(1024),
                        limit: (limits.max_text_bytes / 1024) as u64,
                        unit: "KB",
                    });
                }
                if limits.rich_text {
                    clip.html = self
                        .with(|c| c.get().html())
                        .ok()
                        .filter(|h| !h.trim().is_empty() && h.len() <= limits.max_text_bytes * 4);
                }
                clip.text = Some(text);
                return Ok(clip);
            }
            Err(ClipboardError::Busy) => return Err(ClipboardError::Busy),
            // Some apps offer only a picture or only HTML, and answer a request for text with an
            // error or the wrong type. That isn't a failure yet: try the other formats.
            _ => {}
        }
        let image = match self.with(|c| c.get_image()) {
            Ok(image) => image,
            Err(image_error) => {
                let html = self
                    .with(|c| c.get().html())
                    .ok()
                    .filter(|h| !h.trim().is_empty());
                return match html {
                    Some(h) if h.len() <= limits.max_text_bytes * 4 => {
                        clip.html = Some(h);
                        Ok(clip)
                    }
                    Some(h) => Err(ClipboardError::TooLarge {
                        actual: (h.len() as u64).div_ceil(1024),
                        limit: (limits.max_text_bytes * 4 / 1024) as u64,
                        unit: "KB",
                    }),
                    None => Err(match image_error {
                        ClipboardError::Denied(_) => ClipboardError::Unsupported,
                        e => e,
                    }),
                };
            }
        };
        if !limits.images {
            return Err(ClipboardError::Unsupported);
        }
        let pixels = image.width as u64 * image.height as u64;
        if pixels > limits.max_pixels {
            return Err(ClipboardError::TooLarge {
                actual: pixels.div_ceil(1_000_000),
                limit: limits.max_pixels / 1_000_000,
                unit: "megapixels",
            });
        }
        if pixels == 0 || image.bytes.len() as u64 != pixels * 4 {
            return Err(ClipboardError::Unsupported);
        }
        clip.image = Some(RawImage {
            width: image.width as u32,
            height: image.height as u32,
            rgba: image.bytes.into_owned(),
        });
        Ok(clip)
    }

    pub fn write(&self, request: &WriteRequest) -> Result<()> {
        self.with(|c| match request {
            WriteRequest::Text(t) => c.set_text(t.as_str()),
            WriteRequest::Html { html, plain } => c.set().html(html.as_str(), Some(plain.as_str())),
            WriteRequest::Image(i) => c.set_image(arboard::ImageData {
                width: i.width as usize,
                height: i.height as usize,
                bytes: Cow::Borrowed(&i.rgba),
            }),
        })
    }
}

fn map_error(e: arboard::Error) -> ClipboardError {
    match e {
        arboard::Error::ClipboardOccupied => ClipboardError::Busy,
        arboard::Error::ContentNotAvailable => ClipboardError::Empty,
        arboard::Error::ConversionFailure => ClipboardError::Unsupported,
        arboard::Error::ClipboardNotSupported => {
            ClipboardError::Denied("No clipboard service was found for this session.".into())
        }
        // Do not forward arbitrary OS text blindly; it is only shown, never logged.
        other => ClipboardError::Denied(other.to_string()),
    }
}

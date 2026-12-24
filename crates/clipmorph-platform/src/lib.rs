//! Native clipboard access for ClipMorph.
//!
//! One small contract, three native implementations:
//! * Windows: `AddClipboardFormatListener` + `WM_CLIPBOARDUPDATE` on a message-only window.
//! * macOS: `NSPasteboard.changeCount` checked on a conservative interval (there is no event API).
//! * Linux/X11: XFixes selection-owner notifications.
//!
//! Wayland deliberately has no background clipboard access, so there the listener refuses to start
//! and the app offers manual capture instead.

mod access;
mod capability;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod native;
#[cfg(windows)]
#[path = "windows.rs"]
mod native;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "x11.rs"]
mod native;

pub use access::{ClipboardAccess, RawClip, RawImage, ReadLimits, WriteRequest};
pub use capability::{capabilities, Capabilities, Support, SupportLevel};
pub use native::{Listener, NAME as LISTENER_NAME};

#[derive(Debug, thiserror::Error)]
pub enum ClipboardError {
    #[error("Another app is using the clipboard right now. Try again in a moment.")]
    Busy,
    #[error("The clipboard is empty.")]
    Empty,
    #[error(
        "ClipMorph can't read this kind of clipboard content yet (for example, copied files)."
    )]
    Unsupported,
    #[error("This item is too large to capture ({actual} {unit}; the limit is {limit} {unit}).")]
    TooLarge {
        actual: u64,
        limit: u64,
        unit: &'static str,
    },
    #[error("The system didn't allow access to the clipboard. {0}")]
    Denied(String),
    #[error("Automatic monitoring isn't available here. {0}")]
    MonitoringUnavailable(String),
}

pub type Result<T> = std::result::Result<T, ClipboardError>;

/// The application that most likely put the current content on the clipboard. Best effort.
pub fn source_app() -> Option<String> {
    native::source_app()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// True when the copying application asked clipboard managers to leave this item alone
/// (password managers do this on every platform).
pub fn is_concealed() -> bool {
    native::is_concealed()
}

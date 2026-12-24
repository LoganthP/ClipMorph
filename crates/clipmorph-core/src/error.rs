use serde::Serialize;

/// Every variant's message is written for the person using the app. Messages never contain
/// clipboard content, keys or full paths.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("The vault is locked. Unlock it to continue.")]
    Locked,
    #[error("The vault hasn't been set up yet.")]
    NotInitialised,
    #[error("That passphrase isn't right. Nothing was changed.")]
    WrongPassphrase,
    #[error("Use at least {0} characters for the passphrase.")]
    WeakPassphrase(usize),
    #[error("The system credential store isn't available ({0}). ClipMorph won't store your history unencrypted. Use a passphrase or a session-only vault instead.")]
    KeyStore(String),
    #[error("The vault key is missing from the system credential store, so this vault can't be opened. If you have a backup, start a new vault and restore it.")]
    KeyMissing,
    #[error("The vault file is damaged or was changed outside ClipMorph. The original file has been left untouched.")]
    Corrupted,
    #[error("This vault was made by a newer version of ClipMorph. Update the app to open it.")]
    NewerSchema,
    #[error("This backup can't be read: {0}")]
    InvalidBackup(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error("That item no longer exists.")]
    NotFound,
    #[error("The operation was cancelled.")]
    Cancelled,
    #[error("This image can't be read. It may be damaged or in an unsupported format.")]
    BadImage,
    #[error("{0}")]
    OcrUnavailable(String),
    #[error("{0}")]
    Translation(String),
    #[error(transparent)]
    Clipboard(#[from] clipmorph_platform::ClipboardError),
    #[error("The vault database reported a problem ({0}).")]
    Database(String),
    #[error("A file couldn't be read or written ({0}).")]
    Io(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Stable identifier used by the UI and by diagnostics (which never include the message).
    pub fn code(&self) -> &'static str {
        match self {
            Error::Locked => "locked",
            Error::NotInitialised => "not-initialised",
            Error::WrongPassphrase => "wrong-passphrase",
            Error::WeakPassphrase(_) => "weak-passphrase",
            Error::KeyStore(_) => "key-store",
            Error::KeyMissing => "key-missing",
            Error::Corrupted => "corrupted",
            Error::NewerSchema => "newer-schema",
            Error::InvalidBackup(_) => "invalid-backup",
            Error::Invalid(_) => "invalid",
            Error::NotFound => "not-found",
            Error::Cancelled => "cancelled",
            Error::BadImage => "bad-image",
            Error::OcrUnavailable(_) => "ocr-unavailable",
            Error::Translation(_) => "translation",
            Error::Clipboard(_) => "clipboard",
            Error::Database(_) => "database",
            Error::Io(_) => "io",
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::*;
        match &e {
            rusqlite::Error::QueryReturnedNoRows => Error::NotFound,
            rusqlite::Error::SqliteFailure(f, _) => match f.code {
                NotADatabase | DatabaseCorrupt => Error::Corrupted,
                // Only the numeric code: SQLite messages can quote values.
                _ => Error::Database(format!("code {}", f.extended_code)),
            },
            _ => Error::Database("unexpected data".into()),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e.kind().to_string())
    }
}

#[derive(Serialize)]
pub struct WireError {
    pub code: &'static str,
    pub message: String,
}

impl From<Error> for WireError {
    fn from(e: Error) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

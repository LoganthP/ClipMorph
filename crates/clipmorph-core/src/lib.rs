//! ClipMorph's engine. The desktop shell and the UI only ever talk to [`Engine`].

pub mod backup;
pub mod classify;
pub mod color;
pub mod crypto;
pub mod db;
mod engine;
mod error;
pub mod history;
pub mod imaging;
mod library;
mod monitor;
pub mod ocr;
pub mod organise;
pub mod packs;
pub mod sanitize;
pub mod search;
pub mod secrets;
pub mod sensitive;
mod settings;
pub mod translate;
pub mod vault;

pub use engine::{
    CaptureOutcome, Engine, EngineOptions, Event, MonitorState, Origin, SensitiveChoice,
    SensitiveReview, Status, VaultState,
};
pub use error::{Error, Result, WireError};
pub use library::{ClipDetail, ClipSummary, ColorHit, CopyAs, Overview, Page};
pub use settings::Settings;
pub use vault::Protection;

pub fn now_ms() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

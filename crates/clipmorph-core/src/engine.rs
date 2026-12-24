//! The orchestrator: owns the vault, applies capture policy, and runs background work.

use crate::{
    classify::{self, Kind},
    color,
    crypto::{self, KdfParams},
    imaging,
    library::{self, NewClip},
    monitor::Monitor,
    ocr, packs, sanitize,
    secrets::SecretStore,
    sensitive::{self, CustomRule, Detector, Finding},
    translate,
    vault::{self, Files, Protection, Vault},
    Error, Result, Settings,
};
use clipmorph_platform::{ClipboardAccess, ClipboardError, RawClip, ReadLimits, SupportLevel};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering},
        mpsc, Arc, Mutex, MutexGuard, RwLock, Weak,
    },
    time::{Duration, Instant},
};
use zeroize::Zeroize;

const QUARANTINE_LIFETIME: Duration = Duration::from_secs(600);
const QUARANTINE_MAX: usize = 8;
const OCR_QUEUE: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultState {
    Uninitialised,
    Locked,
    Unlocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MonitorState {
    Off,
    Active,
    Paused,
    Private,
    Unavailable,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub vault: VaultState,
    pub protection: Option<Protection>,
    pub monitor: MonitorState,
    pub private_mode: bool,
    pub pending_reviews: usize,
    pub ocr_pending: i64,
    pub key_store: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Automatic,
    Manual,
}

/// A blocked item, described without its secret.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SensitiveReview {
    pub id: String,
    pub masked: String,
    pub findings: Vec<ReviewFinding>,
    pub source_app: Option<String>,
    pub expires_in_seconds: u64,
}

#[derive(Clone, Serialize)]
pub struct ReviewFinding {
    pub rule: String,
    pub label: String,
}

#[derive(Clone, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum SensitiveChoice {
    /// Save with everything masked except the findings the user marked as harmless.
    SaveMasked {
        #[serde(default)]
        keep: Vec<usize>,
    },
    /// Save the original. The UI asks for a second confirmation first.
    SaveOriginal,
    Discard,
}

#[derive(Clone, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum CaptureOutcome {
    Saved {
        id: i64,
        kind: Kind,
    },
    Duplicate {
        id: i64,
        kind: Kind,
    },
    Blocked {
        review: SensitiveReview,
    },
    Skipped {
        reason: &'static str,
        message: String,
    },
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    Captured {
        outcome: CaptureOutcome,
    },
    CaptureFailed {
        code: &'static str,
        message: String,
    },
    LibraryChanged,
    StatusChanged,
    PackProgress {
        from: String,
        to: String,
        done: u64,
        total: u64,
    },
    OcrFinished {
        id: i64,
        state: &'static str,
    },
}

struct Quarantined {
    id: String,
    text: String,
    html: Option<String>,
    findings: Vec<Finding>,
    source_app: Option<String>,
    at: Instant,
}

impl Drop for Quarantined {
    fn drop(&mut self) {
        self.text.zeroize();
        self.html.zeroize();
    }
}

impl Quarantined {
    fn review(&self) -> SensitiveReview {
        SensitiveReview {
            id: self.id.clone(),
            masked: sensitive::mask(&self.text, &self.findings, &[])
                .chars()
                .take(4000)
                .collect(),
            findings: self
                .findings
                .iter()
                .map(|f| ReviewFinding {
                    rule: f.rule.clone(),
                    label: f.label.clone(),
                })
                .collect(),
            source_app: self.source_app.clone(),
            expires_in_seconds: QUARANTINE_LIFETIME
                .saturating_sub(self.at.elapsed())
                .as_secs(),
        }
    }
}

type EventSink = Box<dyn Fn(Event) + Send + Sync>;

pub struct EngineOptions {
    pub data_dir: PathBuf,
    pub store: Arc<dyn SecretStore>,
    pub kdf: KdfParams,
    pub on_event: EventSink,
}

pub struct Engine {
    files: Files,
    pub(crate) store: Arc<dyn SecretStore>,
    kdf: KdfParams,
    vault: Mutex<Option<Vault>>,
    /// Held while a vault is being opened, so two callers can't open it twice.
    opening: Mutex<()>,
    settings: RwLock<Settings>,
    detector: RwLock<Arc<Detector>>,
    excluded: RwLock<Vec<String>>,
    quarantine: Mutex<VecDeque<Quarantined>>,
    clipboard: ClipboardAccess,
    /// Fingerprint of what ClipMorph itself last put on the clipboard.
    own_write: Mutex<Option<[u8; 32]>>,
    paused: AtomicBool,
    monitor: Mutex<Option<Monitor>>,
    ocr_queue: Mutex<Option<mpsc::SyncSender<i64>>>,
    ocr_cancel: Arc<AtomicBool>,
    ocr_current: AtomicI64,
    tickets: Mutex<Vec<translate::Ticket>>,
    pack_cancel: AtomicBool,
    pack_busy: Mutex<()>,
    diagnostics: Mutex<VecDeque<(i64, String)>>,
    last_retention: AtomicI64,
    on_event: EventSink,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    pub fn new(options: EngineOptions) -> Arc<Self> {
        Arc::new(Self {
            files: Files::new(options.data_dir),
            store: options.store,
            kdf: options.kdf,
            vault: Mutex::new(None),
            opening: Mutex::new(()),
            settings: RwLock::default(),
            detector: RwLock::new(Arc::new(Detector::new(&[], &[]))),
            excluded: RwLock::default(),
            quarantine: Mutex::default(),
            clipboard: ClipboardAccess::new(),
            own_write: Mutex::new(None),
            paused: AtomicBool::new(false),
            monitor: Mutex::new(None),
            ocr_queue: Mutex::new(None),
            ocr_cancel: Arc::default(),
            ocr_current: AtomicI64::new(0),
            tickets: Mutex::default(),
            pack_cancel: AtomicBool::new(false),
            pack_busy: Mutex::default(),
            diagnostics: Mutex::default(),
            last_retention: AtomicI64::new(0),
            on_event: options.on_event,
        })
    }

    pub(crate) fn emit(&self, e: Event) {
        (self.on_event)(e);
    }

    pub(crate) fn with<T>(&self, f: impl FnOnce(&mut Vault) -> Result<T>) -> Result<T> {
        f(lock(&self.vault).as_mut().ok_or(Error::Locked)?)
    }

    /// Records an event name and safe numbers, only when the user has turned diagnostics on.
    pub(crate) fn note(&self, entry: impl Into<String>) {
        if self.settings().diagnostics {
            let mut d = lock(&self.diagnostics);
            if d.len() == 300 {
                d.pop_front();
            }
            d.push_back((crate::now_ms(), entry.into()));
        }
    }

    // ---------------------------------------------------------------- vault

    pub fn status(&self) -> Status {
        let unlocked = lock(&self.vault).as_ref().map(|v| v.protection);
        let saved = self.files.protection();
        let settings = self.settings();
        let ocr_pending = self
            .with(|v| {
                Ok(v.conn.query_row(
                    "SELECT count(*) FROM clips WHERE ocr_state = 'queued'",
                    [],
                    |r| r.get(0),
                )?)
            })
            .unwrap_or(0);
        Status {
            vault: match (&unlocked, &saved) {
                (Some(_), _) => VaultState::Unlocked,
                (None, Ok(None)) => VaultState::Uninitialised,
                _ => VaultState::Locked,
            },
            protection: unlocked.or(saved.ok().flatten()),
            monitor: self.monitor_state(&settings),
            private_mode: settings.private_mode,
            pending_reviews: self.reviews().len(),
            ocr_pending,
            key_store: self.store.label(),
        }
    }

    fn monitor_state(&self, s: &Settings) -> MonitorState {
        if s.private_mode {
            MonitorState::Private
        } else if !s.monitoring {
            MonitorState::Off
        } else if self.paused.load(Ordering::SeqCst) {
            MonitorState::Paused
        } else if lock(&self.monitor).is_some() {
            MonitorState::Active
        } else {
            MonitorState::Unavailable
        }
    }

    pub fn key_store_check(&self) -> Result<()> {
        self.store.probe()
    }

    pub fn create_vault(
        self: &Arc<Self>,
        protection: Protection,
        passphrase: Option<&str>,
    ) -> Result<()> {
        let _opening = lock(&self.opening);
        if lock(&self.vault).is_some() {
            return Err(Error::Invalid("A vault is already open.".into()));
        }
        let v = Vault::create(&self.files, &*self.store, protection, passphrase, &self.kdf)?;
        self.adopt(v)
    }

    pub fn unlock(self: &Arc<Self>, passphrase: Option<&str>) -> Result<()> {
        let _opening = lock(&self.opening);
        if lock(&self.vault).is_some() {
            return Ok(());
        }
        let v = Vault::unlock(&self.files, &*self.store, passphrase)?;
        self.adopt(v)
    }

    fn adopt(self: &Arc<Self>, v: Vault) -> Result<()> {
        let settings: Settings = v
            .conn
            .query_row("SELECT value FROM settings WHERE key = 'app'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(|s| s.upgrade(self.has_translation_key()))
            .unwrap_or_default();
        *self.settings.write().unwrap_or_else(|e| e.into_inner()) = settings;
        *lock(&self.vault) = Some(v);
        self.reload_rules()?;
        self.paused.store(false, Ordering::SeqCst);
        self.ocr_cancel.store(false, Ordering::SeqCst);
        self.enforce_retention()?;
        self.resume_ocr();
        self.note("vault-unlocked");
        self.sync_monitor();
        self.emit(Event::StatusChanged);
        Ok(())
    }

    /// Stops all capture, forgets blocked items and closes the database. A session-only vault
    /// cannot be reopened, so locking it is refused.
    pub fn lock(&self) -> Result<()> {
        if self.with(|v| Ok(v.protection))? == Protection::Session {
            return Err(Error::Invalid(
                "A session-only vault can't be locked, because nothing is saved to reopen it from."
                    .into(),
            ));
        }
        self.close();
        self.emit(Event::StatusChanged);
        Ok(())
    }

    fn close(&self) {
        // Dropping the monitor joins its threads, so nothing can write after this line.
        let monitor = lock(&self.monitor).take();
        drop(monitor);
        self.ocr_cancel.store(true, Ordering::SeqCst);
        lock(&self.ocr_queue).take();
        lock(&self.quarantine).clear();
        lock(&self.tickets).clear();
        *lock(&self.own_write) = None;
        if let Some(v) = lock(&self.vault).take() {
            let _ = v
                .conn
                .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;");
        }
        *self.settings.write().unwrap_or_else(|e| e.into_inner()) = Settings::default();
    }

    /// Called when the app quits.
    pub fn shutdown(&self) {
        self.close();
    }

    pub fn rotate_key(&self, passphrase: Option<&str>) -> Result<()> {
        self.with(|v| v.rotate_key(&self.files, &*self.store, passphrase, &self.kdf))?;
        self.note("vault-key-rotated");
        Ok(())
    }

    pub fn change_protection(
        &self,
        current: Option<&str>,
        to: Protection,
        new: Option<&str>,
    ) -> Result<()> {
        self.with(|v| v.change_protection(&self.files, &*self.store, current, to, new, &self.kdf))?;
        self.note("vault-protection-changed");
        self.emit(Event::StatusChanged);
        Ok(())
    }

    /// Deletes the vault, its key and all history, and returns the app to its first-run state.
    pub fn erase_vault(&self) -> Result<()> {
        self.close();
        vault::erase(&self.files, &*self.store)?;
        let _ = self.store.delete(translate::API_KEY_ENTRY);
        self.emit(Event::StatusChanged);
        Ok(())
    }

    pub fn storage_bytes(&self) -> u64 {
        match self.with(|v| {
            if v.protection == Protection::Session {
                Ok(v.conn.query_row(
                    "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
                    [],
                    |r| r.get::<_, i64>(0),
                )? as u64)
            } else {
                Ok(self.files.size_on_disk())
            }
        }) {
            Ok(n) => n,
            Err(_) => self.files.size_on_disk(),
        }
    }

    // ---------------------------------------------------------------- settings

    pub fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn update_settings(self: &Arc<Self>, new: Settings) -> Result<()> {
        new.validate()?;
        let old = self.settings();
        if new.monitoring && !old.monitoring {
            let caps = clipmorph_platform::capabilities();
            if matches!(
                caps.monitoring.level,
                SupportLevel::ManualOnly | SupportLevel::Unavailable
            ) {
                return Err(ClipboardError::MonitoringUnavailable(caps.monitoring.detail).into());
            }
        }
        self.with(|v| {
            v.conn.execute(
                "INSERT INTO settings VALUES('app', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [serde_json::to_string(&new).expect("settings serialise")],
            )?;
            Ok(())
        })?;
        *self.settings.write().unwrap_or_else(|e| e.into_inner()) = new.clone();
        if !new.diagnostics {
            lock(&self.diagnostics).clear();
        }
        if new.monitoring != old.monitoring {
            self.paused.store(false, Ordering::SeqCst);
        }
        if new.sensitive_overrides != old.sensitive_overrides {
            self.reload_rules()?;
        }
        let retention = |s: &Settings| (s.retention_days, s.retention_clips, s.retention_mb);
        if retention(&new) != retention(&old) {
            self.last_retention.store(0, Ordering::SeqCst);
            self.enforce_retention()?;
        }
        self.sync_monitor();
        self.emit(Event::StatusChanged);
        Ok(())
    }

    fn change_settings(self: &Arc<Self>, f: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut s = self.settings();
        f(&mut s);
        self.update_settings(s)
    }

    pub fn set_private_mode(self: &Arc<Self>, on: bool) -> Result<()> {
        self.change_settings(|s| s.private_mode = on)
    }

    pub fn set_paused(self: &Arc<Self>, on: bool) {
        self.paused.store(on, Ordering::SeqCst);
        self.sync_monitor();
        self.note(if on {
            "monitor-paused"
        } else {
            "monitor-resumed"
        });
        self.emit(Event::StatusChanged);
    }

    /// Starts or stops the native listener to match settings. Paused and private really stop it.
    fn sync_monitor(self: &Arc<Self>) {
        let s = self.settings();
        let wanted = s.monitoring
            && !s.private_mode
            && !self.paused.load(Ordering::SeqCst)
            && lock(&self.vault).is_some();
        let mut slot = lock(&self.monitor);
        if wanted && slot.is_none() {
            match Monitor::start(Arc::downgrade(self)) {
                Ok(m) => {
                    *slot = Some(m);
                    self.note("monitor-started");
                }
                Err(e) => {
                    self.note("monitor-unavailable");
                    self.emit(Event::CaptureFailed {
                        code: "monitoring-unavailable",
                        message: e.to_string(),
                    });
                }
            }
        } else if !wanted {
            let old = slot.take();
            // Release the slot first: joining waits for a capture that may be reading status.
            drop(slot);
            if old.is_some() {
                drop(old);
                self.note("monitor-stopped");
            }
        }
    }

    pub fn excluded_apps(&self) -> Vec<String> {
        self.excluded
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn set_excluded_app(&self, name: &str, excluded: bool) -> Result<()> {
        let name = name.trim().trim_end_matches(".exe");
        if name.is_empty() || name.chars().count() > 100 {
            return Err(Error::Invalid("Enter the app's name.".into()));
        }
        self.with(|v| {
            if excluded {
                v.conn
                    .execute("INSERT OR IGNORE INTO excluded_apps VALUES(?1)", [name])?;
            } else {
                v.conn
                    .execute("DELETE FROM excluded_apps WHERE name = ?1", [name])?;
            }
            Ok(())
        })?;
        self.reload_rules()
    }

    pub fn custom_rules(&self) -> Result<Vec<CustomRule>> {
        self.with(|v| {
            let mut st = v
                .conn
                .prepare("SELECT id, name, pattern, enabled FROM sensitive_rules ORDER BY id")?;
            let rows = st.query_map([], |r| {
                Ok(CustomRule {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    pattern: r.get(2)?,
                    enabled: r.get(3)?,
                })
            })?;
            Ok(rows.collect::<std::result::Result<_, _>>()?)
        })
    }

    pub fn save_custom_rule(
        &self,
        id: Option<i64>,
        name: &str,
        pattern: &str,
        enabled: bool,
    ) -> Result<()> {
        let name = crate::organise::check_name(name)?;
        sensitive::compile_custom(pattern)?;
        self.with(|v| {
            match id {
                Some(id) => v.conn.execute(
                    "UPDATE sensitive_rules SET name = ?2, pattern = ?3, enabled = ?4 WHERE id = ?1",
                    (id, name, pattern, enabled),
                )?,
                None => v.conn.execute(
                    "INSERT INTO sensitive_rules(name, pattern, enabled) VALUES(?1, ?2, ?3)",
                    (name, pattern, enabled),
                )?,
            };
            Ok(())
        })?;
        self.reload_rules()
    }

    pub fn delete_custom_rule(&self, id: i64) -> Result<()> {
        self.with(|v| {
            Ok(v.conn
                .execute("DELETE FROM sensitive_rules WHERE id = ?1", [id])?)
        })?;
        self.reload_rules()
    }

    pub(crate) fn reload_rules(&self) -> Result<()> {
        let custom = self.custom_rules()?;
        let overrides = self.settings().sensitive_overrides;
        *self.detector.write().unwrap_or_else(|e| e.into_inner()) =
            Arc::new(Detector::new(&overrides, &custom));
        let apps = self.with(|v| {
            let mut st = v
                .conn
                .prepare("SELECT name FROM excluded_apps ORDER BY name")?;
            let rows = st.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<std::result::Result<Vec<String>, _>>()?)
        })?;
        *self.excluded.write().unwrap_or_else(|e| e.into_inner()) = apps;
        Ok(())
    }

    fn detector(&self) -> Arc<Detector> {
        self.detector
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Lets people try the detector on text of their own in Privacy Center. Nothing is stored.
    pub(crate) fn looks_secret(&self, text: &str) -> bool {
        !self.detector().scan(text).is_empty()
    }

    pub fn test_detection(&self, text: &str) -> Result<(String, Vec<String>)> {
        if text.len() > 100_000 {
            return Err(Error::Invalid("Try a shorter example.".into()));
        }
        let found = self.detector().scan(text);
        Ok((
            sensitive::mask(text, &found, &[]),
            found.into_iter().map(|f| f.label).collect(),
        ))
    }

    // ---------------------------------------------------------------- capture

    /// Reads the clipboard now and applies the full capture policy.
    pub fn capture_now(&self, origin: Origin) -> Result<CaptureOutcome> {
        let s = self.settings();
        if let Some(skip) = self.gate(&s)? {
            return Ok(skip);
        }
        let raw = self.clipboard.read(ReadLimits {
            max_text_bytes: s.max_text_kb as usize * 1024,
            max_pixels: s.max_image_megapixels as u64 * 1_000_000,
            rich_text: s.capture_rich_text,
            images: s.capture_images || origin == Origin::Manual,
        })?;
        self.ingest(raw, origin)
    }

    /// Text typed or pasted into Quick capture.
    pub fn capture_text(&self, text: String) -> Result<CaptureOutcome> {
        let limit = self.settings().max_text_kb as usize * 1024;
        if text.trim().is_empty() {
            return Err(Error::Invalid("There is nothing to save yet.".into()));
        }
        if text.len() > limit {
            return Err(ClipboardError::TooLarge {
                actual: (text.len() / 1024) as u64,
                limit: (limit / 1024) as u64,
                unit: "KB",
            }
            .into());
        }
        self.ingest(
            RawClip {
                text: Some(text),
                ..Default::default()
            },
            Origin::Manual,
        )
    }

    fn gate(&self, s: &Settings) -> Result<Option<CaptureOutcome>> {
        if lock(&self.vault).is_none() {
            return Err(Error::Locked);
        }
        Ok(s.private_mode.then(|| CaptureOutcome::Skipped {
            reason: "private",
            message: "Private Mode is on, so nothing was saved.".into(),
        }))
    }

    /// The single path by which anything enters the vault.
    pub fn ingest(&self, mut raw: RawClip, origin: Origin) -> Result<CaptureOutcome> {
        let s = self.settings();
        if let Some(skip) = self.gate(&s)? {
            return Ok(skip);
        }
        let skipped = |reason: &'static str, message: String| {
            self.note(format!("capture-skipped {reason}"));
            Ok(CaptureOutcome::Skipped { reason, message })
        };
        if origin == Origin::Automatic {
            if let Some(app) = &raw.source_app {
                if self
                    .excluded_apps()
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(app))
                {
                    return skipped("excluded", format!("{app} is on your excluded apps list."));
                }
            }
            if raw.concealed {
                return skipped(
                    "concealed",
                    "The app that copied this asked for it to be kept private.".into(),
                );
            }
        }
        let source = raw.source_app.take().filter(|_| s.track_source);

        if let Some(image) = raw.image.take() {
            let size = [image.width.to_le_bytes(), image.height.to_le_bytes()].concat();
            let fp = self.with(|v| {
                Ok(crypto::fingerprint(
                    &v.fingerprint_key,
                    "image",
                    &[&size, &image.rgba],
                ))
            })?;
            if origin == Origin::Automatic && *lock(&self.own_write) == Some(fp) {
                return skipped("own", "Copied from ClipMorph.".into());
            }
            if let Some(hit) = self.bump_duplicate(&fp)? {
                return Ok(hit);
            }
            let started = Instant::now();
            // Slow work happens before the vault lock is taken, so the UI stays responsive.
            let p = imaging::process(&image)?;
            let ocr_state = if s.ocr_automatic && ocr::status().available {
                "queued"
            } else {
                "none"
            };
            let clip = NewClip {
                kind: Kind::Image,
                title: format!("Image, {} × {}", image.width, image.height),
                mime: "image/png",
                byte_length: p.png.len() as i64,
                size: Some((image.width, image.height)),
                phash: Some(p.phash),
                colors: p.palette.iter().map(|(c, w)| (*c, *w, "image")).collect(),
                image: Some((p.png, p.thumb)),
                source_app: source,
                ocr_state,
                ..NewClip::new(fp)
            };
            let id = self.with(|v| library::insert(&mut v.conn, clip))?;
            self.note(format!(
                "captured image {} ms",
                started.elapsed().as_millis()
            ));
            if ocr_state == "queued" {
                self.enqueue_ocr(id);
            }
            self.after_capture();
            return Ok(CaptureOutcome::Saved {
                id,
                kind: Kind::Image,
            });
        }

        let mut html = raw.html.take().map(|h| sanitize::clean(&h));
        let text = raw
            .text
            .take()
            .or_else(|| html.as_deref().map(sanitize::readable_text))
            .filter(|t| !t.trim().is_empty())
            .ok_or(ClipboardError::Empty)?;
        if !s.capture_rich_text {
            html = None;
        }
        let fp = self.with(|v| Ok(text_fingerprint(v, &text)))?;
        if origin == Origin::Automatic && *lock(&self.own_write) == Some(fp) {
            return skipped("own", "Copied from ClipMorph.".into());
        }
        if s.protect_sensitive || raw.concealed {
            let detector = self.detector();
            let mut findings = if s.protect_sensitive {
                detector.scan(&text)
            } else {
                vec![]
            };
            if raw.concealed && findings.is_empty() {
                findings.push(Finding {
                    rule: "concealed".into(),
                    label: "Marked private by the app that copied it".into(),
                    start: 0,
                    end: text.len(),
                });
            }
            if !findings.is_empty() {
                self.note(format!("capture-blocked {} findings", findings.len()));
                let q = Quarantined {
                    id: uuid::Uuid::new_v4().to_string(),
                    text,
                    html,
                    findings,
                    source_app: source,
                    at: Instant::now(),
                };
                let review = q.review();
                let mut list = lock(&self.quarantine);
                // Copying the same secret twice shouldn't ask twice.
                list.retain(|o| o.text != q.text);
                if list.len() == QUARANTINE_MAX {
                    list.pop_front();
                }
                list.push_back(q);
                return Ok(CaptureOutcome::Blocked { review });
            }
            // Formatting can hide text the plain version doesn't show.
            if html
                .as_ref()
                .is_some_and(|h| !detector.scan(&sanitize::text_of(h)).is_empty())
            {
                html = None;
            }
        }
        self.store_text(&text, html, source, fp, "safe")
    }

    fn store_text(
        &self,
        text: &str,
        html: Option<String>,
        source_app: Option<String>,
        fp: [u8; 32],
        sensitivity: &'static str,
    ) -> Result<CaptureOutcome> {
        if let Some(hit) = self.bump_duplicate(&fp)? {
            return Ok(hit);
        }
        let html = html.filter(|h| sanitize::has_formatting(h));
        let c = classify::classify(text, html.is_some());
        let colors = match c.kind {
            Kind::Color => color::parse_clip(text)
                .map(|c| vec![(c, 1.0, "text")])
                .unwrap_or_default(),
            _ => color::find(text, 24)
                .into_iter()
                .map(|c| (c, 0.5, "text"))
                .collect(),
        };
        let clip = NewClip {
            kind: c.kind,
            title: c.title,
            body: text.to_string(),
            html,
            language: c.language.map(String::from),
            mime: "text/plain",
            byte_length: text.len() as i64,
            colors,
            source_app,
            sensitivity: sensitivity.into(),
            ..NewClip::new(fp)
        };
        let id = self.with(|v| library::insert(&mut v.conn, clip))?;
        self.note(format!("captured {} {} bytes", c.kind.as_str(), text.len()));
        self.after_capture();
        Ok(CaptureOutcome::Saved { id, kind: c.kind })
    }

    fn bump_duplicate(&self, fp: &[u8; 32]) -> Result<Option<CaptureOutcome>> {
        let hit = self.with(|v| {
            Ok(v.conn
                .prepare_cached(
                    "UPDATE clips SET captured_at = ?2, copy_count = copy_count + 1 WHERE fingerprint = ?1 RETURNING id, kind",
                )?
                .query_row((fp.as_slice(), crate::now_ms()), |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .optional()?)
        })?;
        Ok(hit.map(|(id, kind)| {
            self.note("duplicate");
            CaptureOutcome::Duplicate {
                id,
                kind: Kind::parse(&kind).unwrap_or(Kind::Text),
            }
        }))
    }

    fn after_capture(&self) {
        // Frequent enough to honour the limits, rare enough not to slow capture down.
        if crate::now_ms() - self.last_retention.load(Ordering::SeqCst) > 60_000 {
            let _ = self.enforce_retention();
        }
    }

    pub fn enforce_retention(&self) -> Result<usize> {
        self.last_retention.store(crate::now_ms(), Ordering::SeqCst);
        let s = self.settings();
        let removed = self.with(|v| library::apply_retention(&mut v.conn, &s, crate::now_ms()))?;
        if removed > 0 {
            self.note(format!("retention removed {removed}"));
            self.emit(Event::LibraryChanged);
        }
        Ok(removed)
    }

    /// Runs on the monitor's worker thread for each native clipboard event.
    pub(crate) fn on_clipboard_event(&self) {
        match self.capture_now(Origin::Automatic) {
            Ok(CaptureOutcome::Skipped { reason: "own", .. }) => {}
            Ok(outcome) => self.emit(Event::Captured { outcome }),
            Err(Error::Clipboard(ClipboardError::Empty)) | Err(Error::Locked) => {}
            Err(e) => {
                self.note(format!("capture-failed {}", e.code()));
                self.emit(Event::CaptureFailed {
                    code: e.code(),
                    message: e.to_string(),
                });
            }
        }
    }

    // ---------------------------------------------------------------- sensitive items

    pub fn reviews(&self) -> Vec<SensitiveReview> {
        let mut q = lock(&self.quarantine);
        q.retain(|i| i.at.elapsed() < QUARANTINE_LIFETIME);
        q.iter().map(Quarantined::review).collect()
    }

    /// Shows how the item would be saved with some findings left unmasked.
    pub fn preview_masking(&self, id: &str, keep: &[usize]) -> Result<String> {
        let q = lock(&self.quarantine);
        let item = q.iter().find(|i| i.id == id).ok_or(Error::NotFound)?;
        Ok(sensitive::mask(&item.text, &item.findings, keep))
    }

    pub fn resolve_review(
        &self,
        id: &str,
        choice: SensitiveChoice,
    ) -> Result<Option<CaptureOutcome>> {
        let item = {
            let mut q = lock(&self.quarantine);
            let at = q.iter().position(|i| i.id == id).ok_or(Error::NotFound)?;
            q.remove(at).expect("index just found")
        };
        let saved = match &choice {
            SensitiveChoice::Discard => return Ok(None),
            _ if self.settings().private_mode => Err(Error::Invalid(
                "Private Mode is on. Turn it off to save this.".into(),
            )),
            SensitiveChoice::SaveMasked { keep } => {
                let masked = sensitive::mask(&item.text, &item.findings, keep);
                self.with(|v| Ok(text_fingerprint(v, &masked)))
                    .and_then(|fp| {
                        self.store_text(&masked, None, item.source_app.clone(), fp, "masked")
                    })
            }
            SensitiveChoice::SaveOriginal => self
                .with(|v| Ok(text_fingerprint(v, &item.text)))
                .and_then(|fp| {
                    self.store_text(
                        &item.text,
                        item.html.clone(),
                        item.source_app.clone(),
                        fp,
                        "approved",
                    )
                }),
        };
        if saved.is_err() {
            // The user can try again; the item isn't lost to a failed write.
            lock(&self.quarantine).push_back(item);
        }
        saved.map(Some)
    }

    // ---------------------------------------------------------------- clipboard output

    pub(crate) fn write_clipboard(&self, request: clipmorph_platform::WriteRequest) -> Result<()> {
        use clipmorph_platform::WriteRequest as W;
        let fp = self.with(|v| {
            Ok(match &request {
                W::Text(t) => text_fingerprint(v, t),
                W::Html { plain, .. } => text_fingerprint(v, plain),
                W::Image(i) => {
                    let size = [i.width.to_le_bytes(), i.height.to_le_bytes()].concat();
                    crypto::fingerprint(&v.fingerprint_key, "image", &[&size, &i.rgba])
                }
            })
        })?;
        // Recorded first: the change event can arrive before `write` returns.
        *lock(&self.own_write) = Some(fp);
        self.clipboard.write(&request).map_err(Into::into)
    }

    pub fn copy_value(&self, text: &str) -> Result<()> {
        if text.len() > 1 << 20 {
            return Err(Error::Invalid("That's too long to copy.".into()));
        }
        self.write_clipboard(clipmorph_platform::WriteRequest::Text(text.into()))
    }

    // ---------------------------------------------------------------- OCR

    pub fn request_ocr(self: &Arc<Self>, id: i64) -> Result<()> {
        let status = ocr::status();
        if !status.available {
            return Err(Error::OcrUnavailable(status.detail));
        }
        let n = self.with(|v| {
            Ok(v.conn.execute(
                "UPDATE clips SET ocr_state = 'queued' WHERE id = ?1 AND kind = 'image'",
                [id],
            )?)
        })?;
        if n == 0 {
            return Err(Error::NotFound);
        }
        self.ensure_ocr_worker();
        self.enqueue_ocr(id);
        self.emit(Event::StatusChanged);
        Ok(())
    }

    /// Stops the running job (if it is this one) and forgets a queued one.
    pub fn cancel_ocr(&self, id: Option<i64>) -> Result<()> {
        self.with(|v| {
            Ok(v.conn.execute(
                "UPDATE clips SET ocr_state = 'cancelled' WHERE ocr_state = 'queued' AND (?1 IS NULL OR id = ?1)",
                [id],
            )?)
        })?;
        let current = self.ocr_current.load(Ordering::SeqCst);
        if current != 0 && id.is_none_or(|i| i == current) {
            self.ocr_cancel.store(true, Ordering::SeqCst);
        }
        self.emit(Event::StatusChanged);
        Ok(())
    }

    fn enqueue_ocr(&self, id: i64) {
        // A full queue isn't a loss: the row stays 'queued' and is picked up when the worker drains.
        if let Some(tx) = &*lock(&self.ocr_queue) {
            let _ = tx.try_send(id);
        }
    }

    fn ensure_ocr_worker(self: &Arc<Self>) {
        let mut slot = lock(&self.ocr_queue);
        if slot.is_some() {
            return;
        }
        let (tx, rx) = mpsc::sync_channel::<i64>(OCR_QUEUE);
        let engine = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("ocr".into())
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let mut next = Some(first);
                    while let Some(id) = next {
                        let Some(e) = Weak::upgrade(&engine) else {
                            return;
                        };
                        e.run_ocr(id);
                        next = rx.try_recv().ok().or_else(|| e.next_queued_ocr());
                    }
                }
            });
        if spawned.is_ok() {
            *slot = Some(tx);
        }
    }

    fn resume_ocr(self: &Arc<Self>) {
        self.ensure_ocr_worker();
        if let Some(id) = self.next_queued_ocr() {
            self.enqueue_ocr(id);
        }
    }

    fn next_queued_ocr(&self) -> Option<i64> {
        self.with(|v| {
            Ok(v.conn
                .query_row(
                    "SELECT id FROM clips WHERE ocr_state = 'queued' ORDER BY id DESC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()?)
        })
        .ok()
        .flatten()
    }

    fn run_ocr(&self, id: i64) {
        let png: Option<Vec<u8>> = self
            .with(|v| {
                Ok(v.conn
                    .query_row(
                        "SELECT i.png FROM clip_images i JOIN clips c ON c.id = i.clip_id WHERE c.id = ?1 AND c.ocr_state = 'queued'",
                        [id],
                        |r| r.get(0),
                    )
                    .optional()?)
            })
            .ok()
            .flatten();
        let Some(png) = png else { return };
        self.ocr_cancel.store(false, Ordering::SeqCst);
        self.ocr_current.store(id, Ordering::SeqCst);
        let s = self.settings();
        let started = Instant::now();
        let result = imaging::decode_png(&png)
            .and_then(|img| ocr::recognise(&img, &s.ocr_language, &self.ocr_cancel));
        self.ocr_current.store(0, Ordering::SeqCst);
        let state = match result {
            Ok((text, engine)) => {
                // Screenshots contain secrets too: what goes into the index is masked.
                let findings = if s.protect_sensitive {
                    self.detector().scan(&text)
                } else {
                    vec![]
                };
                let masked = sensitive::mask(&text, &findings, &[]);
                match self.with(|v| {
                    library::store_ocr(&mut v.conn, id, &masked, engine, !findings.is_empty())
                }) {
                    Ok(()) => "done",
                    // Locked while running: leave it queued for next time.
                    Err(_) => return,
                }
            }
            Err(Error::Cancelled) => "cancelled",
            Err(_) => "failed",
        };
        if state != "done" {
            let _ = self.with(|v| {
                Ok(v.conn
                    .execute("UPDATE clips SET ocr_state = ?2 WHERE id = ?1", (id, state))?)
            });
        }
        self.note(format!("ocr {state} {} ms", started.elapsed().as_millis()));
        self.emit(Event::OcrFinished { id, state });
    }

    // ---------------------------------------------------------------- translation

    /// Language packs aren't secret and hold nothing about the user, so they sit beside the vault.
    pub fn packs(&self) -> Vec<packs::Pack> {
        packs::list(self.files.dir())
    }

    pub fn read_pack(&self, from: &str, to: &str, kind: &str) -> Result<Vec<u8>> {
        packs::read(self.files.dir(), from, to, kind)
    }

    pub fn remove_pack(&self, from: &str, to: &str) -> Result<()> {
        packs::remove(self.files.dir(), from, to)
    }

    pub fn cancel_pack_download(&self) {
        self.pack_cancel.store(true, Ordering::SeqCst);
    }

    pub fn download_pack(&self, from: &str, to: &str) -> Result<()> {
        let _one_at_a_time = lock(&self.pack_busy);
        self.pack_cancel.store(false, Ordering::SeqCst);
        let mut shown = 0;
        packs::download(
            self.files.dir(),
            from,
            to,
            &self.pack_cancel,
            |done, total| {
                // About a hundred updates per download, not one per network packet.
                if done == total || done - shown >= total / 100 {
                    shown = done;
                    self.emit(Event::PackProgress {
                        from: from.into(),
                        to: to.into(),
                        done,
                        total,
                    });
                }
            },
        )
    }

    pub fn has_translation_key(&self) -> bool {
        matches!(self.store.get(translate::API_KEY_ENTRY), Ok(Some(_)))
    }

    pub fn set_translation_key(&self, key: Option<&str>) -> Result<()> {
        match key.map(str::trim).filter(|k| !k.is_empty()) {
            Some(k) if k.len() > 512 => Err(Error::Invalid("That key is too long.".into())),
            Some(k) => self.store.set(translate::API_KEY_ENTRY, k.as_bytes()),
            None => self.store.delete(translate::API_KEY_ENTRY),
        }
    }

    fn translation_key(&self) -> Option<zeroize::Zeroizing<String>> {
        let raw = self.store.get(translate::API_KEY_ENTRY).ok().flatten()?;
        String::from_utf8(raw).ok().map(zeroize::Zeroizing::new)
    }

    /// Builds the consent request. Nothing is transmitted.
    pub fn prepare_translation(
        &self,
        text: String,
        source: &str,
        target: &str,
    ) -> Result<translate::Request> {
        self.with(|_| Ok(()))?;
        let key = self.translation_key();
        let (ticket, request) = translate::prepare(
            &self.settings(),
            key.as_ref().map(|k| k.as_str()),
            text,
            source,
            target,
        )?;
        let mut t = lock(&self.tickets);
        // Only the newest request can be approved.
        t.clear();
        t.push(ticket);
        Ok(request)
    }

    /// Sends the request the user approved. Each ticket works once.
    pub fn send_translation(&self, ticket: &str) -> Result<String> {
        let ticket = {
            let mut t = lock(&self.tickets);
            let at = t.iter().position(|x| x.id == ticket);
            at.map(|i| t.remove(i)).ok_or_else(|| {
                Error::Translation("That request was already used or replaced.".into())
            })?
        };
        let key = self.translation_key();
        let result = translate::send(ticket, key.as_ref().map(|k| k.as_str()));
        self.note(if result.is_ok() {
            "translated"
        } else {
            "translation-failed"
        });
        result
    }

    // ---------------------------------------------------------------- diagnostics

    /// Exactly what would be shared: versions, capabilities, sizes and event codes. No content.
    pub fn diagnostics(&self) -> String {
        let caps = clipmorph_platform::capabilities();
        let status = self.status();
        let ocr = ocr::status();
        let mut out = format!(
            "ClipMorph {}\nSystem: {} ({})\nMonitoring: {:?}, listener {}\nVault: {:?}\nOCR: {}\nStorage: {} KB\n",
            env!("CARGO_PKG_VERSION"),
            caps.os,
            caps.session,
            status.monitor,
            clipmorph_platform::LISTENER_NAME,
            status.vault,
            ocr.engine.as_deref().unwrap_or("not available"),
            self.storage_bytes() / 1024,
        );
        if !self.settings().diagnostics {
            out.push_str("Event history: off\n");
            return out;
        }
        out.push_str("Events:\n");
        for (at, e) in lock(&self.diagnostics).iter() {
            let t = time::OffsetDateTime::from_unix_timestamp(at / 1000)
                .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
            out.push_str(&format!(
                "  {:02}:{:02}:{:02}Z {e}\n",
                t.hour(),
                t.minute(),
                t.second()
            ));
        }
        out
    }
}

pub(crate) fn text_fingerprint(v: &Vault, text: &str) -> [u8; 32] {
    // The same text copied from a Windows and a Unix-style app differs only in line endings.
    let normal = text.replace("\r\n", "\n");
    crypto::fingerprint(&v.fingerprint_key, "text", &[normal.trim_end().as_bytes()])
}

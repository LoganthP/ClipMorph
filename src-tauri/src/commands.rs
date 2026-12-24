//! The IPC surface. Every command is typed, runs off the UI thread, and is a thin call into the
//! engine, which validates its input.

use crate::{shell, App};
use clipmorph_core::{
    backup::RestoreReport,
    crypto::KdfParams,
    history::{Kept, NewTranslation, TranslationPage},
    ocr::{self, OcrStatus},
    organise::{Collection, CollectionInput, Tag},
    packs::Pack,
    search::{Query, Suggestion},
    sensitive::{CustomRule, RuleInfo, RULES},
    translate::Request,
    CaptureOutcome, ClipDetail, ClipSummary, ColorHit, CopyAs, Engine, Error, Origin, Overview,
    Page, Protection, SensitiveChoice, SensitiveReview, Settings, Status, VaultState, WireError,
};
use clipmorph_platform::Capabilities;
use serde::Serialize;
use std::sync::{atomic::Ordering, Arc};
use tauri::{ipc::Response, AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use zeroize_string::Secret;

type Reply<T> = Result<T, WireError>;

/// Passphrases and keys arrive as strings from the UI; wipe our copy once used.
mod zeroize_string {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(transparent)]
    pub struct Secret(String);

    impl Secret {
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl Drop for Secret {
        fn drop(&mut self) {
            // SAFETY: zero bytes are valid UTF-8, and the volatile writes can't be optimised away.
            unsafe {
                for b in self.0.as_bytes_mut() {
                    std::ptr::write_volatile(b, 0);
                }
            }
        }
    }
}

fn s(p: &Option<Secret>) -> Option<&str> {
    p.as_ref().map(Secret::as_str)
}

/// Credential stores, SQLite and image work all block, so nothing runs on the async workers.
async fn run<T: Send + 'static>(
    app: &State<'_, App>,
    f: impl FnOnce(&Arc<Engine>) -> clipmorph_core::Result<T> + Send + 'static,
) -> Reply<T> {
    let engine = app.engine.clone();
    tauri::async_runtime::spawn_blocking(move || f(&engine))
        .await
        .map_err(|_| {
            Error::Invalid("Something went wrong inside ClipMorph. Please try again.".into())
        })?
        .map_err(Into::into)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    version: &'static str,
    status: Status,
    settings: Settings,
    capabilities: Capabilities,
    ocr: OcrStatus,
    rules: &'static [RuleInfo],
    tray_supported: bool,
    /// Why an automatic unlock didn't work, if it was tried.
    unlock_error: Option<WireError>,
}

#[tauri::command]
pub async fn bootstrap(app: State<'_, App>) -> Reply<Bootstrap> {
    let try_unlock = !app.locked_by_user.load(Ordering::SeqCst);
    run(&app, move |e| {
        let mut unlock_error = None;
        let status = e.status();
        // A keychain vault opens by itself; passphrase vaults wait for the user.
        if try_unlock
            && status.vault == VaultState::Locked
            && status.protection != Some(Protection::Passphrase)
        {
            unlock_error = e.unlock(None).err().map(Into::into);
        }
        Ok(Bootstrap {
            version: env!("CARGO_PKG_VERSION"),
            status: e.status(),
            settings: e.settings(),
            capabilities: clipmorph_platform::capabilities(),
            ocr: ocr::status(),
            rules: RULES,
            tray_supported: shell::tray_supported(),
            unlock_error,
        })
    })
    .await
}

#[tauri::command]
pub async fn status(app: State<'_, App>) -> Reply<Status> {
    run(&app, |e| Ok(e.status())).await
}

#[tauri::command]
pub async fn key_store_check(app: State<'_, App>) -> Reply<()> {
    run(&app, |e| e.key_store_check()).await
}

#[tauri::command]
pub async fn create_vault(
    app: State<'_, App>,
    protection: Protection,
    passphrase: Option<Secret>,
) -> Reply<()> {
    run(&app, move |e| e.create_vault(protection, s(&passphrase))).await
}

#[tauri::command]
pub async fn unlock(app: State<'_, App>, passphrase: Option<Secret>) -> Reply<()> {
    run(&app, move |e| e.unlock(s(&passphrase))).await?;
    app.locked_by_user.store(false, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub async fn lock(app: State<'_, App>) -> Reply<()> {
    run(&app, |e| e.lock()).await?;
    app.locked_by_user.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub async fn rotate_key(app: State<'_, App>, passphrase: Option<Secret>) -> Reply<()> {
    run(&app, move |e| e.rotate_key(s(&passphrase))).await
}

#[tauri::command]
pub async fn change_protection(
    app: State<'_, App>,
    current: Option<Secret>,
    to: Protection,
    new_passphrase: Option<Secret>,
) -> Reply<()> {
    run(&app, move |e| {
        e.change_protection(s(&current), to, s(&new_passphrase))
    })
    .await
}

#[tauri::command]
pub async fn erase_vault(handle: AppHandle, app: State<'_, App>) -> Reply<()> {
    run(&app, |e| e.erase_vault()).await?;
    let _ = shell::apply_settings(&handle, &Settings::default());
    Ok(())
}

#[tauri::command]
pub async fn settings(app: State<'_, App>) -> Reply<Settings> {
    run(&app, |e| Ok(e.settings())).await
}

#[tauri::command]
pub async fn update_settings(
    handle: AppHandle,
    app: State<'_, App>,
    settings: Settings,
) -> Reply<Settings> {
    let old = app.engine.settings();
    // System integration first: if the OS refuses, the saved setting must not claim otherwise.
    settings.validate()?;
    shell::apply_settings(&handle, &settings)?;
    let new = settings.clone();
    if let Err(e) = run(&app, move |e| e.update_settings(new)).await {
        let _ = shell::apply_settings(&handle, &old);
        return Err(e);
    }
    Ok(app.engine.settings())
}

#[tauri::command]
pub async fn set_private_mode(app: State<'_, App>, on: bool) -> Reply<()> {
    run(&app, move |e| e.set_private_mode(on)).await
}

#[tauri::command]
pub async fn set_paused(app: State<'_, App>, on: bool) -> Reply<()> {
    run(&app, move |e| {
        e.set_paused(on);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn capture_now(app: State<'_, App>) -> Reply<CaptureOutcome> {
    run(&app, |e| e.capture_now(Origin::Manual)).await
}

#[tauri::command]
pub async fn capture_text(app: State<'_, App>, text: String) -> Reply<CaptureOutcome> {
    run(&app, move |e| e.capture_text(text)).await
}

#[tauri::command]
pub async fn search(app: State<'_, App>, query: Query) -> Reply<Page> {
    run(&app, move |e| {
        query.validate()?;
        e.search(&query)
    })
    .await
}

#[tauri::command]
pub async fn suggest(app: State<'_, App>, prefix: String) -> Reply<Vec<Suggestion>> {
    run(&app, move |e| e.suggest(&prefix)).await
}

#[tauri::command]
pub async fn remember_search(app: State<'_, App>, query: String) -> Reply<()> {
    run(&app, move |e| e.remember_search(&query)).await
}

#[tauri::command]
pub async fn clear_recent_searches(app: State<'_, App>) -> Reply<()> {
    run(&app, |e| e.clear_recent_searches()).await
}

#[tauri::command]
pub async fn overview(app: State<'_, App>) -> Reply<Overview> {
    run(&app, |e| e.overview()).await
}

#[tauri::command]
pub async fn clip(app: State<'_, App>, id: i64) -> Reply<ClipDetail> {
    run(&app, move |e| e.clip(id)).await
}

/// Raw PNG bytes; the UI shows them through a blob URL, so images never become files.
#[tauri::command]
pub async fn thumbnail(app: State<'_, App>, id: i64) -> Reply<Response> {
    run(&app, move |e| e.thumbnail(id)).await.map(Response::new)
}

#[tauri::command]
pub async fn full_image(app: State<'_, App>, id: i64) -> Reply<Response> {
    run(&app, move |e| e.full_image(id))
        .await
        .map(Response::new)
}

#[tauri::command]
pub async fn copy_clip(app: State<'_, App>, id: i64, how: CopyAs) -> Reply<()> {
    run(&app, move |e| e.copy_clip(id, how)).await
}

#[tauri::command]
pub async fn copy_value(app: State<'_, App>, text: String) -> Reply<()> {
    run(&app, move |e| e.copy_value(&text)).await
}

#[tauri::command]
pub async fn delete_clips(app: State<'_, App>, ids: Vec<i64>) -> Reply<usize> {
    run(&app, move |e| e.delete_clips(&ids)).await
}

#[tauri::command]
pub async fn clear_history(app: State<'_, App>, keep_pinned: bool) -> Reply<usize> {
    run(&app, move |e| e.clear_history(keep_pinned)).await
}

#[tauri::command]
pub async fn set_flag(app: State<'_, App>, ids: Vec<i64>, flag: String, on: bool) -> Reply<()> {
    run(&app, move |e| e.set_flag(&ids, &flag, on)).await
}

/// Opens a saved link in the default browser. Takes a clip id, not a URL, so the page can't be
/// tricked into opening something that was never copied.
#[tauri::command]
pub async fn open_link(handle: AppHandle, app: State<'_, App>, id: i64) -> Reply<()> {
    let body = run(&app, move |e| Ok(e.clip(id)?.body)).await?;
    let url = clipmorph_core::classify::single_url(&body)
        .filter(|u| matches!(u.scheme(), "http" | "https" | "mailto"))
        .ok_or_else(|| Error::Invalid("This clip isn't a link.".into()))?;
    handle
        .opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|_| Error::Invalid("The link couldn't be opened.".into()).into())
}

#[tauri::command]
pub async fn collections(app: State<'_, App>) -> Reply<Vec<Collection>> {
    run(&app, |e| e.collections()).await
}

#[tauri::command]
pub async fn save_collection(
    app: State<'_, App>,
    id: Option<i64>,
    input: CollectionInput,
) -> Reply<i64> {
    run(&app, move |e| e.save_collection(id, &input)).await
}

#[tauri::command]
pub async fn delete_collection(app: State<'_, App>, id: i64) -> Reply<()> {
    run(&app, move |e| e.delete_collection(id)).await
}

#[tauri::command]
pub async fn reorder_collections(app: State<'_, App>, ids: Vec<i64>) -> Reply<()> {
    run(&app, move |e| e.reorder_collections(&ids)).await
}

#[tauri::command]
pub async fn move_clips(
    app: State<'_, App>,
    ids: Vec<i64>,
    collection: Option<i64>,
) -> Reply<usize> {
    run(&app, move |e| e.move_clips(&ids, collection)).await
}

#[tauri::command]
pub async fn tags(app: State<'_, App>) -> Reply<Vec<Tag>> {
    run(&app, |e| e.tags()).await
}

#[tauri::command]
pub async fn update_tag(app: State<'_, App>, id: i64, name: String, color: String) -> Reply<()> {
    run(&app, move |e| e.update_tag(id, &name, &color)).await
}

#[tauri::command]
pub async fn delete_tag(app: State<'_, App>, id: i64) -> Reply<()> {
    run(&app, move |e| e.delete_tag(id)).await
}

#[tauri::command]
pub async fn tag_clips(app: State<'_, App>, ids: Vec<i64>, name: String, add: bool) -> Reply<()> {
    run(&app, move |e| e.tag_clips(&ids, &name, add)).await
}

#[tauri::command]
pub async fn source_apps(app: State<'_, App>) -> Reply<Vec<String>> {
    run(&app, |e| e.source_apps()).await
}

#[tauri::command]
pub async fn colors(
    app: State<'_, App>,
    query: String,
    tolerance: f64,
    images_only: bool,
) -> Reply<Vec<ColorHit>> {
    run(&app, move |e| e.colors(&query, tolerance, images_only)).await
}

#[tauri::command]
pub async fn clips_with_color(app: State<'_, App>, hex: String) -> Reply<Vec<ClipSummary>> {
    run(&app, move |e| e.clips_with_color(&hex)).await
}

#[tauri::command]
pub async fn excluded_apps(app: State<'_, App>) -> Reply<Vec<String>> {
    run(&app, |e| Ok(e.excluded_apps())).await
}

#[tauri::command]
pub async fn set_excluded_app(app: State<'_, App>, name: String, excluded: bool) -> Reply<()> {
    run(&app, move |e| e.set_excluded_app(&name, excluded)).await
}

#[tauri::command]
pub async fn custom_rules(app: State<'_, App>) -> Reply<Vec<CustomRule>> {
    run(&app, |e| e.custom_rules()).await
}

#[tauri::command]
pub async fn save_custom_rule(
    app: State<'_, App>,
    id: Option<i64>,
    name: String,
    pattern: String,
    enabled: bool,
) -> Reply<()> {
    run(&app, move |e| {
        e.save_custom_rule(id, &name, &pattern, enabled)
    })
    .await
}

#[tauri::command]
pub async fn delete_custom_rule(app: State<'_, App>, id: i64) -> Reply<()> {
    run(&app, move |e| e.delete_custom_rule(id)).await
}

#[derive(Serialize)]
pub struct DetectionTest {
    masked: String,
    labels: Vec<String>,
}

#[tauri::command]
pub async fn test_detection(app: State<'_, App>, text: String) -> Reply<DetectionTest> {
    run(&app, move |e| {
        let (masked, labels) = e.test_detection(&text)?;
        Ok(DetectionTest { masked, labels })
    })
    .await
}

#[tauri::command]
pub async fn reviews(app: State<'_, App>) -> Reply<Vec<SensitiveReview>> {
    run(&app, |e| Ok(e.reviews())).await
}

#[tauri::command]
pub async fn preview_masking(app: State<'_, App>, id: String, keep: Vec<usize>) -> Reply<String> {
    run(&app, move |e| e.preview_masking(&id, &keep)).await
}

#[tauri::command]
pub async fn resolve_review(
    app: State<'_, App>,
    id: String,
    choice: SensitiveChoice,
) -> Reply<Option<CaptureOutcome>> {
    run(&app, move |e| e.resolve_review(&id, choice)).await
}

#[tauri::command]
pub async fn ocr_status(app: State<'_, App>) -> Reply<OcrStatus> {
    run(&app, |_| Ok(ocr::status())).await
}

#[tauri::command]
pub async fn request_ocr(app: State<'_, App>, id: i64) -> Reply<()> {
    run(&app, move |e| e.request_ocr(id)).await
}

#[tauri::command]
pub async fn cancel_ocr(app: State<'_, App>, id: Option<i64>) -> Reply<()> {
    run(&app, move |e| e.cancel_ocr(id)).await
}

#[tauri::command]
pub async fn has_translation_key(app: State<'_, App>) -> Reply<bool> {
    run(&app, |e| Ok(e.has_translation_key())).await
}

#[tauri::command]
pub async fn set_translation_key(app: State<'_, App>, key: Option<Secret>) -> Reply<()> {
    run(&app, move |e| e.set_translation_key(s(&key))).await
}

#[tauri::command]
pub async fn prepare_translation(
    app: State<'_, App>,
    text: String,
    source: String,
    target: String,
) -> Reply<Request> {
    run(&app, move |e| e.prepare_translation(text, &source, &target)).await
}

#[tauri::command]
pub async fn send_translation(app: State<'_, App>, ticket: String) -> Reply<String> {
    run(&app, move |e| e.send_translation(&ticket)).await
}

#[tauri::command]
pub async fn save_translation(app: State<'_, App>, translation: NewTranslation) -> Reply<Kept> {
    run(&app, move |e| e.save_translation(translation)).await
}

#[tauri::command]
pub async fn translations(
    app: State<'_, App>,
    search: String,
    offset: u32,
    limit: u32,
) -> Reply<TranslationPage> {
    run(&app, move |e| e.translations(&search, offset, limit)).await
}

#[tauri::command]
pub async fn delete_translations(app: State<'_, App>, ids: Vec<i64>) -> Reply<usize> {
    run(&app, move |e| e.delete_translations(&ids)).await
}

#[tauri::command]
pub async fn clear_translations(app: State<'_, App>) -> Reply<usize> {
    run(&app, |e| e.clear_translations()).await
}

#[tauri::command]
pub async fn language_packs(app: State<'_, App>) -> Reply<Vec<Pack>> {
    run(&app, |e| Ok(e.packs())).await
}

#[tauri::command]
pub async fn download_pack(app: State<'_, App>, from: String, to: String) -> Reply<()> {
    run(&app, move |e| e.download_pack(&from, &to)).await
}

#[tauri::command]
pub async fn cancel_pack_download(app: State<'_, App>) -> Reply<()> {
    run(&app, |e| {
        e.cancel_pack_download();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn remove_pack(app: State<'_, App>, from: String, to: String) -> Reply<()> {
    run(&app, move |e| e.remove_pack(&from, &to)).await
}

#[tauri::command]
pub async fn read_pack(
    app: State<'_, App>,
    from: String,
    to: String,
    kind: String,
) -> Reply<Response> {
    run(&app, move |e| e.read_pack(&from, &to, &kind))
        .await
        .map(Response::new)
}

#[tauri::command]
pub async fn diagnostics(app: State<'_, App>) -> Reply<String> {
    run(&app, |e| Ok(e.diagnostics())).await
}

/// The file dialogs run here rather than in the page, so the page never sees or supplies a path.
#[tauri::command]
pub async fn create_backup(
    handle: AppHandle,
    app: State<'_, App>,
    passphrase: Secret,
) -> Reply<Option<u64>> {
    run(&app, move |e| {
        clipmorph_core::crypto::check_passphrase(passphrase.as_str())?;
        let picked = handle
            .dialog()
            .file()
            .set_title("Save encrypted backup")
            .set_file_name("ClipMorph.clipmorph-backup")
            .add_filter("ClipMorph backup", &["clipmorph-backup"])
            .blocking_save_file();
        let Some(path) = picked else { return Ok(None) };
        let path = path
            .into_path()
            .map_err(|_| Error::Invalid("Choose a folder on this computer.".into()))?;
        e.backup(&path, passphrase.as_str(), &KdfParams::default())
            .map(Some)
    })
    .await
}

#[tauri::command]
pub async fn restore_backup(
    handle: AppHandle,
    app: State<'_, App>,
    passphrase: Secret,
) -> Reply<Option<RestoreReport>> {
    run(&app, move |e| {
        let picked = handle
            .dialog()
            .file()
            .set_title("Choose a ClipMorph backup")
            .add_filter("ClipMorph backup", &["clipmorph-backup"])
            .blocking_pick_file();
        let Some(path) = picked else { return Ok(None) };
        let path = path
            .into_path()
            .map_err(|_| Error::Invalid("Choose a file on this computer.".into()))?;
        let scratch = handle
            .path()
            .app_local_data_dir()
            .map_err(|_| Error::Io("no data folder".into()))?;
        std::fs::create_dir_all(&scratch)?;
        e.restore(&path, passphrase.as_str(), &scratch).map(Some)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceStats {
    /// Process start to the first `bootstrap` answer.
    startup_ms: u64,
    /// Memory of the native process. The system WebView's processes are separate.
    memory_bytes: u64,
    storage_bytes: u64,
}

#[tauri::command]
pub async fn performance_stats(app: State<'_, App>, ui_ready: bool) -> Reply<PerformanceStats> {
    if ui_ready {
        let _ = app.ready_ms.set(app.started.elapsed().as_millis() as u64);
    }
    let startup_ms = app.ready_ms.get().copied().unwrap_or(0);
    run(&app, move |e| {
        Ok(PerformanceStats {
            startup_ms,
            memory_bytes: memory_stats::memory_stats().map_or(0, |m| m.physical_mem as u64),
            storage_bytes: e.storage_bytes(),
        })
    })
    .await
}

#[tauri::command]
pub fn quit(handle: AppHandle) {
    handle.exit(0);
}

//! Desktop shell: a small layer that connects the engine to a window, a tray and the OS.

mod commands;
mod shell;

use clipmorph_core::{crypto::KdfParams, secrets::OsStore, Engine, EngineOptions};
use std::{
    sync::{atomic::AtomicBool, Arc, Mutex, OnceLock},
    time::Instant,
};
use tauri::{Manager, RunEvent};

pub struct App {
    pub engine: Arc<Engine>,
    /// Set when the user locks the vault, so reloading the window doesn't quietly reopen it.
    pub locked_by_user: AtomicBool,
    pub shortcut: Mutex<String>,
    pub started: Instant,
    pub ready_ms: OnceLock<u64>,
}

pub fn run() {
    let started = Instant::now();
    let app = tauri::Builder::default()
        // Must be first: a second launch only brings the running window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            shell::show(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![shell::HIDDEN_ARG]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        shell::show(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .on_window_event(shell::on_window_event)
        .setup(move |app| {
            let handle = app.handle().clone();
            let engine = Engine::new(EngineOptions {
                data_dir: app.path().app_local_data_dir()?,
                store: Arc::new(OsStore::new(app.config().identifier.clone())),
                kdf: KdfParams::default(),
                on_event: Box::new(move |event| shell::on_engine_event(&handle, event)),
            });
            app.manage(App {
                engine,
                locked_by_user: AtomicBool::new(false),
                shortcut: Mutex::default(),
                started,
                ready_ms: OnceLock::new(),
            });
            let hidden = std::env::args().any(|a| a == shell::HIDDEN_ARG);
            shell::start(app.handle(), hidden);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::status,
            commands::key_store_check,
            commands::create_vault,
            commands::unlock,
            commands::lock,
            commands::rotate_key,
            commands::change_protection,
            commands::erase_vault,
            commands::settings,
            commands::update_settings,
            commands::set_private_mode,
            commands::set_paused,
            commands::capture_now,
            commands::capture_text,
            commands::search,
            commands::suggest,
            commands::remember_search,
            commands::clear_recent_searches,
            commands::overview,
            commands::clip,
            commands::thumbnail,
            commands::full_image,
            commands::copy_clip,
            commands::copy_value,
            commands::delete_clips,
            commands::clear_history,
            commands::set_flag,
            commands::open_link,
            commands::collections,
            commands::save_collection,
            commands::delete_collection,
            commands::reorder_collections,
            commands::move_clips,
            commands::tags,
            commands::update_tag,
            commands::delete_tag,
            commands::tag_clips,
            commands::source_apps,
            commands::colors,
            commands::clips_with_color,
            commands::excluded_apps,
            commands::set_excluded_app,
            commands::custom_rules,
            commands::save_custom_rule,
            commands::delete_custom_rule,
            commands::test_detection,
            commands::reviews,
            commands::preview_masking,
            commands::resolve_review,
            commands::ocr_status,
            commands::request_ocr,
            commands::cancel_ocr,
            commands::has_translation_key,
            commands::set_translation_key,
            commands::prepare_translation,
            commands::send_translation,
            commands::save_translation,
            commands::translations,
            commands::delete_translations,
            commands::clear_translations,
            commands::language_packs,
            commands::download_pack,
            commands::cancel_pack_download,
            commands::remove_pack,
            commands::read_pack,
            commands::diagnostics,
            commands::create_backup,
            commands::restore_backup,
            commands::performance_stats,
            commands::quit,
        ])
        .build(tauri::generate_context!())
        .expect("ClipMorph couldn't start");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // Joins the listener, capture and OCR threads before the process ends.
            app.state::<App>().engine.shutdown();
        }
    });
}

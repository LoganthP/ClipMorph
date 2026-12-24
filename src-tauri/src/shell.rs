//! Tray, window lifecycle and the OS integrations that need separate consent.

use crate::App;
use clipmorph_core::{
    CaptureOutcome, Error, Event, MonitorState, Result, Settings, Status, VaultState,
};
use std::sync::atomic::Ordering;
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Window, WindowEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::GlobalShortcutExt as _;
use tauri_plugin_notification::NotificationExt as _;

pub const EVENT: &str = "clipmorph";
pub const HIDDEN_ARG: &str = "--hidden";
const TRAY: &str = "main";

static ICON_ACTIVE: &[u8] = include_bytes!("../icons/tray-active.png");
static ICON_IDLE: &[u8] = include_bytes!("../icons/tray-idle.png");

pub fn tray_supported() -> bool {
    // GNOME without an extension accepts the icon but doesn't draw it; there is no reliable probe,
    // so the UI explains this next to the setting on Linux.
    true
}

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        let app = window.app_handle();
        let engine = &app.state::<App>().engine;
        let s = engine.settings();
        // Staying in the background needs both: monitoring on, and "continue in tray" agreed to.
        if s.monitoring && s.continue_in_tray && app.tray_by_id(TRAY).is_some() {
            api.prevent_close();
            let _ = window.hide();
        } else {
            app.exit(0);
        }
    }
}

/// Mirrors every engine event to the UI, the tray and (only if enabled) system notifications.
pub fn on_engine_event(app: &AppHandle, event: Event) {
    let _ = app.emit_to("main", EVENT, &event);
    if matches!(event, Event::StatusChanged | Event::Captured { .. }) {
        refresh_tray(app);
    }
    if let Event::Captured {
        outcome: CaptureOutcome::Blocked { .. },
    } = &event
    {
        let s = app.state::<App>().engine.settings();
        let focused = app
            .get_webview_window("main")
            .is_some_and(|w| w.is_focused().unwrap_or(false));
        if s.notify_system && s.notify_sensitive && !focused {
            let _ = app
                .notification()
                .builder()
                .title("Possible secret not saved")
                .body("Open ClipMorph to save a masked copy or dismiss it.")
                .show();
        }
    }
}

fn describe(s: &Status) -> &'static str {
    if s.vault != VaultState::Unlocked {
        return "Vault locked — not capturing";
    }
    match s.monitor {
        MonitorState::Active => "Monitoring is on",
        MonitorState::Paused => "Monitoring is paused",
        MonitorState::Private => "Private Mode — nothing is saved",
        MonitorState::Off => "Monitoring is off",
        MonitorState::Unavailable => "Monitoring isn't available",
    }
}

fn menu(app: &AppHandle, s: &Status) -> tauri::Result<Menu<Wry>> {
    let open = s.vault == VaultState::Unlocked;
    let paused = s.monitor == MonitorState::Paused;
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "state", describe(s), false, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "open", "Open ClipMorph", true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                "pause",
                if paused {
                    "Resume monitoring"
                } else {
                    "Pause monitoring"
                },
                open && matches!(s.monitor, MonitorState::Active | MonitorState::Paused),
                None::<&str>,
            )?,
            &CheckMenuItem::with_id(
                app,
                "private",
                "Private Mode",
                open,
                s.private_mode,
                None::<&str>,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit ClipMorph", true, None::<&str>)?,
        ],
    )
}

fn icon(s: &Status) -> tauri::Result<Image<'static>> {
    let active = s.vault == VaultState::Unlocked && s.monitor == MonitorState::Active;
    Image::from_bytes(if active { ICON_ACTIVE } else { ICON_IDLE })
}

pub fn refresh_tray(app: &AppHandle) {
    let handle = app.clone();
    // Status touches the vault lock, so read it off the main thread and only draw on it.
    tauri::async_runtime::spawn_blocking(move || {
        let status = handle.state::<App>().engine.status();
        let inner = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            let Some(tray) = inner.tray_by_id(TRAY) else {
                return;
            };
            let _ = tray.set_tooltip(Some(format!("ClipMorph — {}", describe(&status))));
            if let Ok(i) = icon(&status) {
                let _ = tray.set_icon(Some(i));
            }
            if let Ok(m) = menu(&inner, &status) {
                let _ = tray.set_menu(Some(m));
            }
        });
    });
}

fn build_tray(app: &AppHandle, status: &Status) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY)
        .icon(icon(status)?)
        .tooltip(format!("ClipMorph — {}", describe(status)))
        .menu(&menu(app, status)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| {
            let app = app.clone();
            let id = event.id().0.clone();
            match id.as_str() {
                "open" => show(&app),
                "quit" => app.exit(0),
                "pause" | "private" => {
                    tauri::async_runtime::spawn_blocking(move || {
                        let engine = app.state::<App>().engine.clone();
                        if id == "pause" {
                            let paused = engine.status().monitor == MonitorState::Paused;
                            engine.set_paused(!paused);
                        } else {
                            let _ = engine.set_private_mode(!engine.settings().private_mode);
                        }
                    });
                }
                _ => {}
            }
        })
        .build(app)?;
    Ok(())
}

/// Applies the settings that change something outside the vault. Called with the previous values
/// again if saving fails.
pub fn apply_settings(app: &AppHandle, s: &Settings) -> Result<()> {
    let state = app.state::<App>();

    let autostart = app.autolaunch();
    let registered = autostart.is_enabled().unwrap_or(false);
    if s.launch_at_login != registered {
        let changed = if s.launch_at_login {
            autostart.enable()
        } else {
            autostart.disable()
        };
        changed.map_err(|_| {
            Error::Invalid("The system didn't allow changing Launch at login.".into())
        })?;
    }

    let mut current = state.shortcut.lock().unwrap_or_else(|e| e.into_inner());
    if *current != s.global_shortcut {
        let shortcuts = app.global_shortcut();
        if !current.is_empty() {
            let _ = shortcuts.unregister(current.as_str());
            current.clear();
        }
        if !s.global_shortcut.is_empty() {
            shortcuts.register(s.global_shortcut.as_str()).map_err(|_| {
                Error::Invalid(format!(
                    "\"{}\" can't be used. Another app may already have it, or it isn't a valid shortcut.",
                    s.global_shortcut
                ))
            })?;
            current.clone_from(&s.global_shortcut);
        }
    }
    drop(current);

    let status = state.engine.status();
    let (handle, wanted) = (app.clone(), s.continue_in_tray);
    let _ = app.run_on_main_thread(move || {
        let exists = handle.tray_by_id(TRAY).is_some();
        if wanted && !exists {
            let _ = build_tray(&handle, &status);
        } else if !wanted && exists {
            handle.remove_tray_by_id(TRAY);
        }
    });
    Ok(())
}

/// Opens keychain vaults at startup, so monitoring resumes even when the window starts hidden.
pub fn start(app: &AppHandle, hidden: bool) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<App>();
        let status = state.engine.status();
        if status.vault == VaultState::Locked
            && status.protection != Some(clipmorph_core::Protection::Passphrase)
            && !state.locked_by_user.load(Ordering::SeqCst)
        {
            let _ = state.engine.unlock(None);
        }
        let settings = state.engine.settings();
        if state.engine.status().vault == VaultState::Unlocked {
            let _ = apply_settings(&handle, &settings);
        }
        // Never run invisibly: stay hidden only if the tray icon was agreed to.
        if !(hidden && settings.continue_in_tray && settings.monitoring) {
            show(&handle);
        }
    });
}

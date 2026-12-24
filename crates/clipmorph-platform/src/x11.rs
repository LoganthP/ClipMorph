//! X11 monitoring through XFixes selection-owner notifications, plus honest Wayland reporting.

use crate::{
    capability::{Capabilities, Support, SupportLevel},
    ClipboardError, Result,
};
use std::{
    thread::JoinHandle,
    time::{Duration, Instant},
};
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::{
        xfixes::{self, ConnectionExt as _, SelectionEventMask},
        xproto::{
            AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask,
            WindowClass,
        },
        Event,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
    COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME,
};

pub const NAME: &str = "xfixes-selection-owner";

type Boxed<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland")
}

pub struct Listener {
    window: u32,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    pub fn start(on_change: impl Fn() + Send + 'static) -> Result<Self> {
        let caps = capabilities();
        if caps.monitoring.level != SupportLevel::Supported {
            return Err(ClipboardError::MonitoringUnavailable(
                caps.monitoring.detail,
            ));
        }
        let (conn, window) = subscribe().map_err(|_| {
            ClipboardError::MonitoringUnavailable("The X server refused the subscription.".into())
        })?;
        let thread = std::thread::Builder::new()
            .name("clipboard-listener".into())
            .spawn(move || {
                // `wait_for_event` blocks on the socket, so an idle listener uses no CPU.
                while let Ok(event) = conn.wait_for_event() {
                    match event {
                        Event::XfixesSelectionNotify(e) if e.owner != x11rb::NONE => on_change(),
                        Event::ClientMessage(e) if e.window == window => break,
                        _ => {}
                    }
                }
                let _ = conn.destroy_window(window);
                let _ = conn.flush();
            })
            .map_err(|e| ClipboardError::MonitoringUnavailable(e.to_string()))?;
        Ok(Self {
            window,
            thread: Some(thread),
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Wake the blocked listener by sending its own window a message from a second connection.
        // If the X server is gone the listener's wait has already returned an error.
        let wake = || -> Boxed<()> {
            let (conn, _) = x11rb::connect(None)?;
            let event = ClientMessageEvent::new(32, self.window, AtomEnum::NONE, [0u32; 5]);
            conn.send_event(false, self.window, EventMask::NO_EVENT, event)?;
            conn.sync()?;
            Ok(())
        };
        let _ = wake();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn hidden_window(conn: &RustConnection, screen: usize) -> Boxed<u32> {
    let screen = &conn.setup().roots[screen];
    let window = conn.generate_id()?;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        window,
        screen.root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        COPY_FROM_PARENT,
        &CreateWindowAux::new(),
    )?;
    Ok(window)
}

fn subscribe() -> Boxed<(RustConnection, u32)> {
    let (conn, screen) = x11rb::connect(None)?;
    conn.xfixes_query_version(5, 0)?.reply()?;
    let window = hidden_window(&conn, screen)?;
    let clipboard = conn.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
    conn.xfixes_select_selection_input(window, clipboard, SelectionEventMask::SET_SELECTION_OWNER)?
        .check()?;
    conn.flush()?;
    Ok((conn, window))
}

pub fn source_app() -> Option<String> {
    let find = || -> Boxed<Option<String>> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        let active = conn
            .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
            .reply()?
            .atom;
        let reply = conn
            .get_property(false, root, active, AtomEnum::WINDOW, 0, 1)?
            .reply()?;
        let Some(window) = reply.value32().and_then(|mut v| v.next()) else {
            return Ok(None);
        };
        let class = conn
            .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?
            .reply()?;
        // WM_CLASS is "instance\0Class\0"; the class is the readable application name.
        Ok(class
            .value
            .split(|b| *b == 0)
            .rfind(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned()))
    };
    find().ok().flatten()
}

/// KDE's convention, which KeePassXC and others follow on X11.
pub fn is_concealed() -> bool {
    let check = || -> Boxed<bool> {
        let (conn, screen) = x11rb::connect(None)?;
        let hint = conn
            .intern_atom(false, b"x-kde-passwordManagerHint")?
            .reply()?
            .atom;
        let clipboard = conn.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
        let targets = conn.intern_atom(false, b"TARGETS")?.reply()?.atom;
        let property = conn.intern_atom(false, b"CLIPMORPH_TARGETS")?.reply()?.atom;
        let window = hidden_window(&conn, screen)?;
        conn.convert_selection(window, clipboard, targets, property, CURRENT_TIME)?;
        conn.flush()?;
        let deadline = Instant::now() + Duration::from_millis(400);
        while Instant::now() < deadline {
            match conn.poll_for_event()? {
                Some(Event::SelectionNotify(e)) if e.requestor == window => {
                    if e.property == x11rb::NONE {
                        return Ok(false);
                    }
                    let reply = conn
                        .get_property(true, window, property, AtomEnum::ANY, 0, 1024)?
                        .reply()?;
                    return Ok(reply
                        .value32()
                        .is_some_and(|mut atoms| atoms.any(|a| a == hint)));
                }
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(3)),
            }
        }
        Ok(false)
    };
    check().unwrap_or(false)
}

pub fn capabilities() -> Capabilities {
    let concealed = |level| {
        Support::new(
            level,
            "Items marked private with the KDE password-manager hint are skipped.",
        )
    };
    if is_wayland() {
        return Capabilities {
            os: "linux",
            session: "wayland",
            monitoring: Support::new(
                SupportLevel::ManualOnly,
                "Wayland doesn't let apps watch the clipboard in the background. Use Capture \
                 while ClipMorph is open.",
            ),
            source_app: Support::new(
                SupportLevel::Unavailable,
                "Wayland doesn't tell apps which window is active.",
            ),
            concealed_hint: concealed(SupportLevel::Limited),
        };
    }
    let xfixes = x11rb::connect(None).ok().map(|(conn, _)| {
        conn.extension_information(xfixes::X11_EXTENSION_NAME)
            .ok()
            .flatten()
            .is_some()
    });
    match xfixes {
        Some(true) => Capabilities {
            os: "linux",
            session: "x11",
            monitoring: Support::new(
                SupportLevel::Supported,
                "The X server tells ClipMorph when the clipboard changes. There is no polling.",
            ),
            source_app: Support::new(
                SupportLevel::Limited,
                "The active window when the change is noticed.",
            ),
            concealed_hint: concealed(SupportLevel::Supported),
        },
        Some(false) => Capabilities {
            os: "linux",
            session: "x11",
            monitoring: Support::new(
                SupportLevel::ManualOnly,
                "This X server doesn't have the XFixes extension. Use Capture instead.",
            ),
            source_app: Support::new(SupportLevel::Limited, "The active window."),
            concealed_hint: concealed(SupportLevel::Supported),
        },
        None => Capabilities {
            os: "linux",
            session: "none",
            monitoring: Support::new(SupportLevel::Unavailable, "No display session was found."),
            source_app: Support::new(SupportLevel::Unavailable, "No display session was found."),
            concealed_hint: concealed(SupportLevel::Unavailable),
        },
    }
}

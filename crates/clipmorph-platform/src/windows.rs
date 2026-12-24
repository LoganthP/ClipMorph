//! Event-driven monitoring through the documented Win32 clipboard listener API.

use crate::{
    capability::{Capabilities, Support, SupportLevel},
    ClipboardError, Result,
};
use std::{sync::mpsc, thread::JoinHandle, time::Duration};
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, GetClipboardData, GetClipboardOwner,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
                RemoveClipboardFormatListener,
            },
            LibraryLoader::GetModuleHandleW,
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
            GetMessageW, GetWindowLongPtrW, GetWindowThreadProcessId, PostMessageW,
            PostQuitMessage, RegisterClassW, SetWindowLongPtrW, TranslateMessage, GWLP_USERDATA,
            HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLIPBOARDUPDATE,
            WM_DESTROY, WNDCLASSW,
        },
    },
};

pub const NAME: &str = "win32-clipboard-listener";
const WM_STOP: u32 = WM_APP + 1;
const CLASS: PCWSTR = w!("ClipMorphClipboardListener");

type Callback = Box<dyn Fn() + Send>;

/// A running listener. Dropping it removes the registration, destroys the window and joins the thread.
pub struct Listener {
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    pub fn start(on_change: impl Fn() + Send + 'static) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("clipboard-listener".into())
            .spawn(move || run(Box::new(on_change), tx))
            .map_err(|e| ClipboardError::MonitoringUnavailable(e.to_string()))?;
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(hwnd)) => Ok(Self {
                hwnd,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(ClipboardError::MonitoringUnavailable(e))
            }
            Err(_) => Err(ClipboardError::MonitoringUnavailable(
                "Windows didn't start the clipboard listener in time.".into(),
            )),
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: posting to a window handle is safe even if the window is already gone.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                WM_STOP,
                WPARAM(0),
                LPARAM(0),
            );
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(callback: Callback, ready: mpsc::Sender<std::result::Result<isize, String>>) {
    // SAFETY: the window, its user data and the message loop all live on this thread; `callback`
    // outlives the loop, and the pointer is cleared before it is dropped.
    unsafe {
        let hwnd = match create_window() {
            Ok(h) => h,
            Err(e) => {
                let _ = ready.send(Err(e.message()));
                return;
            }
        };
        let boxed = Box::new(callback);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*boxed as *const Callback as isize);
        if let Err(e) = AddClipboardFormatListener(hwnd) {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(hwnd);
            let _ = ready.send(Err(e.message()));
            return;
        }
        let _ = ready.send(Ok(hwnd.0 as isize));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        drop(boxed);
    }
}

unsafe fn create_window() -> windows::core::Result<HWND> {
    let instance = GetModuleHandleW(None)?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    // Fails harmlessly when the class is already registered by an earlier listener.
    RegisterClassW(&class);
    CreateWindowExW(
        WINDOW_EX_STYLE(0),
        CLASS,
        w!("ClipMorph"),
        WINDOW_STYLE(0),
        0,
        0,
        0,
        0,
        Some(HWND_MESSAGE),
        None,
        Some(instance.into()),
        None,
    )
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CLIPBOARDUPDATE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Callback;
            if let Some(callback) = ptr.as_ref() {
                callback();
            }
            LRESULT(0)
        }
        WM_STOP => {
            let _ = RemoveClipboardFormatListener(hwnd);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub fn source_app() -> Option<String> {
    // SAFETY: read-only queries on window/process handles that are validated or closed here.
    unsafe {
        let owner = GetClipboardOwner().ok().filter(|h| !h.is_invalid());
        let from_owner = owner.and_then(|h| process_name(h));
        from_owner.or_else(|| process_name(GetForegroundWindow()))
    }
}

unsafe fn process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    );
    let _ = CloseHandle(process);
    ok.ok()?;
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    // Only the executable name is kept; full paths can contain the user's name.
    path.rsplit(['\\', '/'])
        .next()
        .map(|s| s.trim_end_matches(".exe").to_string())
}

pub fn is_concealed() -> bool {
    // SAFETY: format registration and availability checks have no preconditions; the DWORD read is
    // bounds-checked with GlobalSize and unlocked before the clipboard is closed.
    unsafe {
        for name in [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("Clipboard Viewer Ignore"),
        ] {
            let id = RegisterClipboardFormatW(name);
            if id != 0 && IsClipboardFormatAvailable(id).is_ok() {
                return true;
            }
        }
        let id = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if id == 0 || IsClipboardFormatAvailable(id).is_err() {
            return false;
        }
        for _ in 0..5 {
            if OpenClipboard(None).is_ok() {
                let mut hidden = false;
                if let Ok(handle) = GetClipboardData(id) {
                    let global = HGLOBAL(handle.0);
                    if GlobalSize(global) >= 4 {
                        let p = GlobalLock(global) as *const u32;
                        if !p.is_null() {
                            hidden = p.read_unaligned() == 0;
                            let _ = GlobalUnlock(global);
                        }
                    }
                }
                let _ = CloseClipboard();
                return hidden;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // The app marked this item but we couldn't read the mark: treat it as private.
        true
    }
}

pub fn capabilities() -> Capabilities {
    Capabilities {
        os: "windows",
        session: "native",
        monitoring: Support::new(
            SupportLevel::Supported,
            "Windows tells ClipMorph when the clipboard changes. There is no polling.",
        ),
        source_app: Support::new(
            SupportLevel::Supported,
            "The app that owns the clipboard, or the active window if there is no owner.",
        ),
        concealed_hint: Support::new(
            SupportLevel::Supported,
            "Items that password managers mark as private are skipped.",
        ),
    }
}

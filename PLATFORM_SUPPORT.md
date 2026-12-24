# ClipMorph — Platform Clipboard Support

Clipboard APIs differ by operating system and desktop environment. This document is a product requirement, not a claim that every adapter is already implemented.

| Platform | Automatic monitoring approach | Required fallback / caveat |
|---|---|---|
| Windows 10/11 | Win32 `AddClipboardFormatListener` and `WM_CLIPBOARDUPDATE` | Retry clipboard contention safely; visible opt-in and tray state. |
| macOS 11+ | Documented NSPasteboard change-count monitoring while opted in | Respect macOS privacy prompts and restrictions; expose stop/pause. |
| Linux X11 | XFixes selection notifications where available | Detect unavailable extension and explain limitation. |
| Linux Wayland | Supported portal/compositor API only where officially available | Otherwise manual capture while ClipMorph is focused. Never bypass compositor restrictions. |

## Required capability reporting

At runtime, detect:
- OS and version.
- X11 versus Wayland where relevant.
- Clipboard adapter availability.
- Read/write formats supported.
- Automatic monitoring support.
- Tray support.
- OCR provider availability.
- Secure credential store availability.

The UI must distinguish:
- **Supported and verified**
- **Supported with limitations**
- **Manual capture only**
- **Unavailable**

Do not display a capability as verified based only on compilation. Add a tested platform/version record to the release report.

## Lifecycle rules

- Monitoring starts only after explicit opt-in.
- Continue-in-tray is a separate opt-in.
- Launch-at-login is separate and off by default.
- Pause stops capture immediately.
- Private Mode blocks persistence.
- Quit stops the listener and every worker.
- When monitoring is off, closing the last window exits the app.
- No invisible background daemon/service is permitted.

## Platform test matrix

Run native tests on:
- Windows 10 and Windows 11 x64; add ARM64 if shipped.
- macOS Intel and Apple Silicon where available.
- Ubuntu/GNOME X11 and Wayland.
- KDE X11 and Wayland where available.

Record exact versions and actual outcomes. A CI compile is not equivalent to a native clipboard integration test.

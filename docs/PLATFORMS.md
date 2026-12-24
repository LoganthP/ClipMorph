# Platform support

"Verified" means the behaviour was observed running, not only compiled.

| | Windows 10/11 | Linux, X11 | Linux, Wayland | macOS 11+ |
|---|---|---|---|---|
| Automatic capture | `AddClipboardFormatListener` | XFixes selection events | Not possible | Change counter, twice a second |
| Manual capture and copy back | Yes | Yes | Yes | Yes |
| Source app and exclusions | Clipboard owner, then active window | Active window | Not available | Frontmost app |
| Private items skipped | Yes | Yes (KDE hint) | Partly | Yes |
| Key storage | Credential Manager | Secret Service | Secret Service | Keychain |
| Text in images | Built into Windows, or Tesseract | Tesseract | Tesseract | Tesseract |
| Tray | Yes | Yes; GNOME needs AppIndicator | Same | Yes |

## What was actually tested

| Environment | What ran | Result |
|---|---|---|
| Ubuntu 24.04, X11 (Xvfb, Openbox), WebKitGTK 2.52 | All tests; the whole app end to end with real clipboard events, GNOME Keyring and Tesseract | **Verified** |
| Windows build under Wine 9 | Clipboard listener, read/write, whole engine test suite, installer, registry entries, uninstaller | **Verified under Wine** |
| Windows 10/11 | App window, Credential Manager, built-in OCR, tray | **Window opens and Settings works (seen in a user's screenshot).** The rest is not tested. CI runs the tests and the installer check on `windows-latest` once this is pushed |
| Wayland | Reports manual capture only and refuses to monitor | Logic verified, not run in a Wayland session |
| macOS | Clipboard adapter type-checks and passes lint for `aarch64-apple-darwin` | **Not run.** Needs a Mac |

The app shows the capabilities it detects at run time under **Settings › About**.

Wayland deliberately stops apps from watching the clipboard in the background. ClipMorph says so and doesn't try to get around it.

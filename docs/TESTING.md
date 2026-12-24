# Testing report

Run on 24 December 2026 against version 0.4.0.

| Check | Where | Result |
|---|---|---|
| `npm ci`, typecheck, lint, build | Linux | Pass |
| `npm test` | jsdom | 42 of 42 |
| `cargo fmt --check`, `cargo clippy … -D warnings` | Linux | Pass |
| `cargo test --workspace` | Linux, real X11 clipboard, Tesseract | 71 of 71 |
| Same engine and clipboard tests, Windows build | Wine 9, real Win32 clipboard listener | 70 of 70; the text-recognition and real-download tests skip themselves there |
| End-to-end, release binary | Linux/X11 | 20 of 20 |
| Every control and every engine command, release binary (`e2e/audit.py`) | Linux/X11 | 29 of 29 |
| Website: every button, link, filter and download, three widths, both themes | Chromium | Pass |
| Built-in translator, release binary, real downloads (`e2e/translate.py`) | Linux/X11 | 5 of 5 |
| Shipped translator under the app's content policy | Chromium (WebView2's engine) | English to Hindi and Tamil, Spanish to Hindi: pass |
| Windows installer: branded pages, silent install, files, registry, Start menu, uninstall | Wine 9 | Pass |
| **Windows installer and window on real Windows** | GitHub Actions | **Not run yet** |
| **macOS** | – | **Not run**; clipboard adapter lints for the target |
| GitHub Actions workflows | – | Valid YAML; not run yet |

## End-to-end checks

The test drives the real window while a separate program does the copying.

- First run: nothing captured, monitoring off
- Manual capture saves the clipboard
- Automatic capture after explicit consent
- Text, code, CSS, link, colour, SQL and image all captured
- Secret held back, reviewed, saved only masked
- Search: words, typos and operators
- Image found by the text inside it (OCR)
- Copying back puts the original on the system clipboard
- Clipboard HTML can't run scripts
- Similar colours found perceptually
- Smart collection fills itself
- Every workspace opens
- Theme change and command palette
- Pause and Private Mode stop capture
- Locking hides everything and stops capture
- No clip text in any file the app wrote
- History and settings survive a restart
- Stays in the tray only after separate consent; second launch reopens it
- Closing the window without tray consent ends every process
- No connection to any other computer during the whole run

## Not covered by automation

- The tray menu's own items. Staying in the tray and reopening are tested.
- Actually signing in with launch at login on. The audit checks that the entry is created and removed.
- Downloading a language on real Windows. Wine can't complete the certificate check in the test network.
- Real LibreTranslate and DeepL servers. A local stand-in server is used.

## Problems testing found, now fixed

- Apps that offer only HTML or only an image were not captured.
- The bundled SQLite was affected by CVE-2026-119375.
- A search containing a NUL character failed.
- Perceptual hashes of flat artwork depended on rounding noise, so near-duplicates were missed.
- Secondary text on tinted backgrounds was slightly below the 4.5:1 contrast minimum.

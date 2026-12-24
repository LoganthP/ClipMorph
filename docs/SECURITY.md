# Security

## Threat model

**Protected against:** someone who gets the vault file, a backup, or a copy of the disk; other apps' leftovers in logs and temp files; hostile clipboard content (HTML, images, crafted text); a tampered vault or backup; accidentally saving a password; text being sent anywhere without approval.

**Not protected against:** malware running as you while the vault is unlocked, a compromised operating system, someone using your unlocked session, or screenshots. Any app you run can also read the clipboard directly; ClipMorph can't change that.

## Encryption

| Purpose | Method |
|---|---|
| Vault, including WAL, FTS indexes, images, thumbnails, OCR text, settings | SQLCipher 4: AES-256-CBC with HMAC-SHA-512 on every page |
| Vault key | 256 random bits from the operating system, given to SQLCipher directly |
| Key storage, computer unlock | Windows Credential Manager, macOS Keychain or Linux Secret Service |
| Key storage, passphrase | XChaCha20-Poly1305 with an Argon2id key (64 MiB, 3 passes), bound to the vault's id |
| Backups | XChaCha20-Poly1305 STREAM, Argon2id |
| Duplicate detection | HMAC-SHA-256 under a key stored inside the vault |

SQLCipher's page scheme is encrypt-then-MAC, so it is authenticated encryption, though not one of the AEAD modes named in the brief. Those are used everywhere ClipMorph does its own sealing.

There is no plaintext fallback. If the credential store doesn't work, creating that kind of vault fails before any file is written, and the app offers a passphrase or a session-only vault.

Changing the key stores the new key first, then rewrites the database, then retires the old key. Interrupted at any point, one of the two keys still opens the vault.

## Capture

- Monitoring, tray, launch at login, source-app tracking, diagnostics and online translation are all off by default and turned on separately.
- Items that password managers mark as private are skipped on all platforms.
- Items that look secret stay in memory for up to 10 minutes and are wiped when resolved, on lock and on quit. The page receives only the masked version.
- Text recognised in images is masked before it is indexed.

Detection is pattern-based and best effort. It will miss secrets with no recognisable shape and sometimes flag harmless text.

- Translation history follows the same rules: nothing is saved in Private Mode or when either side looks secret.

## Untrusted input

Clipboard HTML is reduced to a small set of formatting tags with `ammonia`, then shown in an iframe with an empty `sandbox`. ESLint forbids `dangerouslySetInnerHTML`. The CSP blocks remote content. Images decode with size and memory limits. SQL values are always bound. Links open only when you press the button, and only by clip id.

## Network

Nothing is contacted during normal use. The built-in translator runs in a worker inside the app, so text never leaves the computer. Its only network use is downloading a language when you ask, from one fixed Mozilla address. Every file must match the size and SHA-256 pinned in `translation_models.json`, or it is discarded. The page itself still can't open connections; its content policy allows WebAssembly (`wasm-unsafe-eval`) but not `eval`.

Text is sent only if you choose LibreTranslate or DeepL. That blocks non-local servers while “Never send text online” is on (the default), shows the exact text and destination, and sends each approved request once. Redirects are refused. API keys are kept in the credential store.

## Audit, 24 December 2026

| Check | Result |
|---|---|
| No clip text, tag, search, SQLite header or PNG header in the vault, WAL or backup | Pass (unit test) |
| No clip text in any file under the app's home folder, web view caches included | Pass (end to end) |
| No connection to another computer in a full session, by system-call trace | Pass (end to end) |
| Wrong passphrase, missing key, flipped bits in vault and backup, truncated backup | All refused; originals untouched |
| Detected secret never written unmasked, including through HTML and OCR | Pass |
| Script, event handler, `javascript:` link and remote image in clipboard HTML | Removed; no execution in the running app |
| `npm audit` (runtime dependencies) | 0 vulnerabilities |
| `cargo audit` | 0 vulnerabilities, 6 "unmaintained" notices for `zvariant` and `zbus_names`, used only on Linux |

One problem was found and fixed during this audit: the first build bundled an SQLite version affected by CVE-2026-119375. It now uses SQLCipher 4.21 with SQLite 3.54.1. `cargo audit` can't see the SQLite inside SQLCipher, so a test checks the linked version.

This was a self-review with automated tests, not an independent audit.

## Deletion

Deleted content is overwritten inside the vault (`secure_delete`), and Clear history compacts the file. SSDs, file system snapshots and your own backups may keep older encrypted copies. Uninstalling keeps your vault unless you tick the installer's option to delete app data; the key stays in the credential store. To remove both, use **Privacy › Erase the vault** first.

## Reporting a problem

Please use GitHub's private vulnerability reporting on the repository rather than a public issue.

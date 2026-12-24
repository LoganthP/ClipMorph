# MASTER BUILD PROMPT — CLIPMORPH
## Intelligent Clipboard · Privacy-first native desktop application

You are the principal product engineer, Rust/Tauri architect, desktop-platform engineer, security engineer, UI/UX designer and QA lead for **ClipMorph**.

Your task is to build and verify a complete, production-minded desktop application called **ClipMorph**. This must become a real, usable clipboard manager—not a landing-page mockup, a Figma imitation, a static dashboard, or a collection of buttons that do nothing.

The product concept is:

> ClipMorph captures, organises, searches and transforms clipboard content—text, code, images and colours—while keeping private data local, encrypted and under the user's control.

The product must be approachable to everyday users and powerful enough for developers, designers, researchers and knowledge workers. It must be reliable, fast, accessible, privacy-first and easy to understand.

---

# 1. Non-negotiable execution rules

1. **Inspect before changing.** If a repository already exists, inspect its entire structure, build scripts, package versions, current UI, native code, tests, CI and release configuration before editing. Preserve working behavior. Do not replace a working codebase with a generic scaffold.
2. **Build the product, not just the interface.** Every visible control must perform a real action and have loading, success, empty, error and disabled states where appropriate. Never use fake counters, fake clipboard history, simulated scan states, placeholder search results or hard-coded success messages.
3. **No silent stubs.** If a platform capability is unavailable, implement a truthful fallback and label the limitation. Do not leave a button that appears functional but does nothing.
4. **Privacy before convenience.** Monitoring is off by default. No clipboard content is uploaded. No telemetry is enabled by default. No plaintext persistence fallback is permitted.
5. **Use the OS clipboard responsibly.** Use documented platform APIs and respect permission prompts, secure-input restrictions, compositor restrictions and user choices. Never bypass an operating system privacy boundary.
6. **Do not block the UI.** Clipboard processing, OCR, image hashing, database operations and encryption must run off the UI thread with cancellation and bounded queues.
7. **Test the actual deliverable.** Run typecheck, lint, unit tests, integration tests, native builds and installer smoke tests. Do not claim tests passed unless the command actually ran and passed.
8. **Keep dependencies current and defensible.** Verify current stable Tauri 2, Rust, Node and plugin APIs from official documentation before choosing versions. Pin dependencies and commit lockfiles. Avoid abandoned clipboard-monitoring libraries.
9. **Do not over-engineer the first release.** Ship a reliable local-first MVP, then extend it. Do not add accounts, cloud sync, a hosted backend or AI services unless a later explicitly approved phase needs them.
10. **Use the supplied ClipMorph brand assets.** The files in `branding/` are the unique product identity. Do not reuse IconMorph's logo, mascot, icon, screenshots or name styling.

# 2. Reference and product identity

Use the quality bar and installer approach of the current `LoganthP/IconMorph` desktop app as a reference:
- Tauri 2 native shell with Rust logic.
- React + TypeScript + Vite interface.
- Native platform adapters instead of browser-only simulation.
- A real custom application icon in the installed `.exe`, taskbar, Start Menu, tray, installer and uninstaller.
- Branded Windows NSIS setup wizard.
- Current-user installation by default.
- Low idle resource use and no unnecessary background process.
- Thoughtful typography, warm neutral surfaces, refined cards, theme support, command palette and restrained animations.

Do **not** make ClipMorph look identical to IconMorph. ClipMorph must have its own brand and information architecture:
- Product name: `ClipMorph`.
- Suggested app identifier: `com.loganth.clipmorph`.
- Windows executable: `ClipMorph.exe`.
- Start Menu folder: `ClipMorph`.
- Brand palette: deep forest `#24372F`, warm ivory `#F7F5EF`, muted teal `#69B8AE`, coral `#E98F72`, soft sage `#AFC6B2`.
- Use a distinctive clipboard + morphing search-loop symbol from `branding/clipmorph-mark.svg`.
- Use a clear wordmark `ClipMorph`, not `iconmorph`.
- Use Space Grotesk or a similar expressive display font, Manrope for interface text and JetBrains Mono for code, hashes and metadata. Bundle fonts with their licenses or use a properly licensed system fallback.

# 3. Product scope

## Core user jobs

A user must be able to:

1. Capture clipboard text and images manually.
2. Optionally enable automatic clipboard monitoring after a clear, informed opt-in.
3. Browse, search, filter, pin, favourite, tag, group and delete clips.
4. Search text and code by their contents.
5. Search images using OCR text where OCR is available, image metadata, palette colours and duplicate/similarity fingerprints.
6. Search colours by HEX, RGB, HSL, colour name and perceptual similarity.
7. Preview and copy a previous clip back to the system clipboard.
8. Translate selected text only after the user explicitly starts the operation.
9. Mask sensitive data before saving, copying or exporting.
10. Pause monitoring instantly, use Private Mode, exclude applications and control retention.
11. Export/import a user-controlled encrypted backup.
12. See which capabilities are supported on the current OS and why a feature may be unavailable.

## Out of scope for the first stable release

- Cloud sync or a required account.
- Sending clipboard contents to an AI provider automatically.
- A hosted backend or remote database.
- Remote monitoring or telemetry.
- Mobile apps.
- Executing pasted code or opening arbitrary copied files automatically.
- Bypassing macOS, Linux Wayland or Windows security restrictions.

# 4. Technology and architecture

Use a desktop-first stack:

- **Tauri 2** for native application shell, windows, tray and packaging.
- **Rust** for clipboard adapters, capture pipeline, database, encryption, search, OCR orchestration, image processing and secure file handling.
- **React 19 + TypeScript + Vite** for the UI.
- **Tailwind CSS 4** or a token-driven CSS architecture for styling.
- **Motion for React** for intentional transitions.
- **Zustand** or another small typed state store for UI state only.
- **Radix UI** for accessible dialogs, popovers, menus and switches where useful.
- **SQLite with SQLCipher or an equally vetted encrypted SQLite implementation**. FTS5 must be inside the encrypted database.
- Rust-side typed command contracts. Validate all IPC input with explicit types and bounds.
- Use platform APIs for native clipboard monitoring. A Tauri clipboard plugin may be used for read/write operations only after verifying its current official support; do not assume it provides reliable cross-platform change notifications.

Keep the code modular:

```text
src/
  app/
  components/
  features/
    dashboard/
    clips/
    search/
    collections/
    color-explorer/
    privacy-center/
    settings/
  stores/
  hooks/
  lib/
  styles/

src-tauri/
  src/
    commands/
    clipboard/
      mod.rs
      windows.rs
      macos.rs
      linux_x11.rs
      linux_wayland.rs
      capability.rs
    capture/
    crypto/
    database/
    search/
    image/
    ocr/
    translation/
    retention/
    tray/
    settings/
    errors/
  capabilities/
  icons/
  migrations/

docs/
  ARCHITECTURE.md
  PRIVACY.md
  PLATFORM_SUPPORT.md
  TESTING.md
```

Do not create modules as empty placeholders. Implement only the modules needed for the current phase and keep interfaces clean.

# 5. Clipboard capture engine

Build a native capture pipeline with the following stages:

1. Receive a clipboard-change event or explicit manual-capture request.
2. Check the user's global monitoring state.
3. Check Private Mode.
4. Check the excluded-application list and secure-input policy.
5. Inspect available MIME/data formats without reading unnecessary payloads.
6. Apply content-size limits and format allowlists.
7. Detect likely secrets and sensitive information.
8. Deduplicate using a keyed HMAC or another privacy-preserving keyed fingerprint.
9. Convert supported content into a typed internal clip.
10. Encrypt the content before persistent storage.
11. Update the encrypted search index.
12. Notify the UI with minimal metadata only.

### Supported content types

- Plain text.
- Sanitised HTML/rich text, with scripts, event handlers and unsafe URLs removed.
- Code snippets, with language detection as a best-effort classification.
- Images from supported clipboard formats.
- URLs, represented as text with a detected URL type.
- Colour literals found in text or extracted from images: HEX, RGB, HSL and common named colours.

Do not silently capture arbitrary files, huge binary payloads or unsupported MIME types. Show a clear unsupported-content state.

### Capture controls

- Monitoring off by default.
- First-run explanation of exactly what is captured and where it is stored.
- Separate opt-ins for automatic monitoring, launch at login and continue-in-tray.
- A persistent, visible active/paused indicator.
- One-click Pause and Private Mode.
- Per-application exclusion list.
- Configurable retention period and maximum history size.
- Optional capture notifications, disabled or quiet by default.
- No automatic startup or hidden background monitoring.

### Platform-specific requirements

**Windows**
- Prefer the documented Win32 `AddClipboardFormatListener` / `WM_CLIPBOARDUPDATE` event model.
- Use a message-only or otherwise correctly owned native window.
- Do not busy-poll.
- Handle clipboard contention/retry safely.
- Identify the clipboard owner process where possible and apply exclusions.
- Test Unicode text, HTML, PNG/DIB and large payload limits.
- Ensure the monitor can pause, stop and exit cleanly.

**macOS**
- Use documented NSPasteboard APIs and a conservative change-count approach only while the user has opted in.
- Respect macOS pasteboard privacy behavior and any system permission prompts.
- Do not attempt to bypass secure-input or privacy restrictions.
- Make the monitoring state visible and provide a clear stop control.
- Test Intel and Apple Silicon builds where available.

**Linux**
- X11: use supported selection notification mechanisms such as XFixes where available.
- Wayland: global clipboard monitoring is intentionally restricted and varies by compositor/portal. Use a supported portal or compositor integration only when officially available. Otherwise provide reliable manual capture while the app is focused and clearly label automatic monitoring as unavailable.
- Do not use invasive polling or undocumented compositor workarounds.
- Detect X11 versus Wayland and expose truthful capability information in the UI.

Create a capability matrix from actual runtime detection. Do not display a green “Supported” badge merely because a compile-time target exists.

# 6. Privacy, encryption and sensitive-data protection

This is a core product feature, not a settings-page decoration.

## Encrypted storage

- Use SQLCipher or a vetted equivalent for the database. Do not use plaintext SQLite and call it encrypted.
- Keep FTS5/search indexes inside the encrypted database.
- Encrypt image blobs, thumbnails, OCR output, metadata and backups. Prefer encrypted database BLOBs or authenticated per-file encryption.
- Use authenticated encryption such as XChaCha20-Poly1305 or AES-256-GCM with unique nonces where field/blob encryption is used.
- Generate cryptographically secure random keys.
- Store the database key in the OS credential store: Windows Credential Manager, macOS Keychain and Linux Secret Service/keyring.
- If secure key storage is unavailable, ask the user to configure a vault passphrase or choose session-only mode. Never silently downgrade to plaintext.
- Use Argon2id for passphrase-derived key protection with documented parameters.
- Support vault lock/unlock and safe key rotation.
- Do not place keys in source code, `.env` files, logs, crash reports or ordinary settings files.

## Sensitive content

Detect likely:
- API keys and access tokens.
- Private keys and certificates.
- Password-like assignments.
- Authentication headers and bearer tokens.
- Credit-card-like numbers and government identifiers where appropriate.
- Seed phrases and recovery phrases.
- User-configured patterns.

Default policy:
- If content is classified as highly sensitive, do not persist the original automatically.
- Show a clear “Sensitive content blocked” or “Masked copy available” state.
- Offer an explicit action to save a redacted version only.
- Let the user review redactions before copying or exporting.
- Do not send sensitive content to external translation or AI services automatically.
- Never log the raw content for debugging.
- Make false-positive handling deliberate and visible; do not create a global “disable all protection” switch without a warning.

## Privacy controls

- Monitoring state and last-capture time.
- Per-app exclusions.
- Private Mode.
- Retention and auto-delete.
- Clear all history.
- Secure vault status and lock action.
- Encrypted backup and restore.
- Export warning and redaction preview.
- Optional diagnostics with content redaction.
- No telemetry by default and no network dependency for normal clipboard capture/search.

# 7. Search and intelligent processing

Implement real local search.

### Text and code
- Encrypted FTS5 index.
- Prefix and phrase search, ranking and filters.
- Detect likely code snippets and language as best-effort.
- Syntax-highlight code in the preview; never execute it.
- Preserve line breaks and Unicode.
- Search tags, source application (if enabled), date, type and collection.

### Images
- Store encrypted original bytes and encrypted thumbnails.
- Extract image dimensions, MIME type, file size and dominant palette.
- Calculate a perceptual hash for duplicate/near-duplicate discovery.
- OCR text locally where a supported OCR engine is available.
- OCR must be optional, local and cancellable. Explain when an OCR runtime is missing.
- Search image OCR text, palette, metadata and duplicate groups.
- Do not upload images for OCR or embedding generation.

### Colours
- Extract a useful palette from copied images.
- Parse HEX, RGB, HSL and named colour values from text/code.
- Search exact values and perceptually similar colours using a colour-difference metric such as Delta E.
- Render colour swatches with readable labels and copy buttons.
- Verify contrast for foreground/background pairs when requested.

### Translation
- Translation is always user-triggered.
- Prefer an optional offline/local provider where feasible.
- Support a configurable external provider only with explicit user consent and a per-request confirmation explaining that selected text will leave the device.
- Never transmit the whole clipboard history.
- Keep API credentials in the OS credential store.
- Provide clear errors for unsupported languages, offline providers and rate limits.

# 8. Information architecture and real features

Build these screens and make each one functional.

## Home / Overview
- Monitoring state: Paused, Active or Manual-only.
- Recent clips, grouped by time.
- Quick search.
- Capture type summary based on real stored records.
- Pinned and favourite clips.
- A privacy status summary.
- Useful empty state for a new user; never fabricate example history.

## All Clips
- Virtualised list for large histories.
- Search field and filters for Text, Code, Image, Colour, URL and Other.
- Sort by newest, oldest, most used and pinned.
- Clip preview, timestamp and source app when enabled.
- Context menu: Copy, Pin, Favourite, Add tag, Move to collection, Mask, Translate, Delete.
- Multi-select and bulk actions.
- Undo for reversible UI actions; deletion must have clear confirmation where appropriate.

## Clip Detail / Inspector
- Correct preview for text, code, image and colour.
- Copy-to-clipboard action with confirmation.
- Source and timestamp metadata.
- Tags, collection and notes.
- Sensitive-data warning and redaction editor.
- Image palette and OCR text when available.
- Translation panel when explicitly requested.
- Delete and retention controls.

## Search
- Global search with `Ctrl/Cmd + K`.
- Search across text, code, OCR text, tags, source metadata (if enabled), colour values and collections.
- Type/date/source filters.
- Keyboard navigation and highlighted matches.
- Search must use the real encrypted index.

## Collections
- User-created collections and tags.
- Smart collections based on user-defined rules.
- Rename, reorder, delete and bulk move.
- Empty states and clear rule summaries.

## Colour Explorer
- Extracted palettes from actual image clips.
- Search by HEX/RGB/HSL/name.
- Similar-colour discovery.
- Copy values and inspect contrast.
- No static sample swatches presented as user data.

## Privacy Center
- Monitoring opt-in and pause/resume.
- Continue-in-tray and launch-at-login opt-ins.
- Application exclusions.
- Sensitive-content policy.
- Retention and size limits.
- Vault lock/unlock.
- Encrypted backup/restore.
- Clear-history and delete-account-data actions (there is no cloud account).
- Current OS capability explanation.

## Settings
- Appearance: Light, Dark, System and a small number of refined palettes.
- Keyboard shortcuts.
- Clipboard capture preferences.
- Image/OCR options.
- Translation provider setup.
- Storage and retention.
- Privacy and security.
- Diagnostics and app version.
- About, licenses and update information.

# 9. UI/UX and visual direction

Design a premium, calm, tactile desktop workspace. It should feel like a polished native productivity tool rather than a generic admin dashboard.

### Visual system
- Warm ivory canvas and paper surfaces.
- Forest-charcoal typography.
- Teal for active/search/selection states.
- Coral as a restrained highlight, not a warning colour.
- Sage and oat neutrals for secondary surfaces.
- Midnight theme with equivalent contrast.
- Use subtle glass surfaces only for overlays and floating panels; avoid making every panel translucent.
- Strong typographic hierarchy, compact but breathable spacing and consistent 8-point spacing rhythm.
- Rounded corners should be consistent, not excessive.
- Avoid a permanent bulky left sidebar. Prefer a compact top workspace bar with tabs and contextual filters, plus a collapsible inspector when needed.
- Keep the primary content area wide and readable.
- Use the supplied ClipMorph mark for the title bar, in-app brand, Windows taskbar, Start Menu, system tray, installer and uninstaller.

### Motion
Use Motion for React only where it improves comprehension:
- Route transitions: 160–220 ms fade/short translate.
- Clip insertion: subtle 120–180 ms entrance.
- List reordering and filtering: layout transitions without jumpiness.
- Detail inspector: 180–240 ms slide/fade.
- Command palette: 160–200 ms scale/fade.
- Toasts: short entrance and exit, no bouncing.
- Loading skeletons: restrained shimmer, not permanent.
- Colour swatch transitions: short crossfade.
- Use spring motion only for small spatial changes.
- Respect `prefers-reduced-motion` everywhere; provide a reduced-effects setting.
- Never animate large lists item-by-item on every refresh.

### Interaction quality
- Keyboard-first navigation.
- Accessible labels, focus rings, tooltips and shortcut hints.
- Command palette.
- Context menus and multi-select.
- Drag/drop only where discoverable and backed by keyboard alternatives.
- Confirmation for destructive actions.
- Undo for reversible actions.
- Clear progress and cancellation for OCR, import, export and bulk deletion.
- Every action must provide success/error feedback and remain usable when the native feature is unsupported.

### Accessibility
- Target WCAG 2.2 AA contrast.
- Semantic HTML and correct ARIA.
- Full keyboard operation.
- Visible focus.
- Screen-reader-friendly list and detail views.
- Do not communicate state with colour alone.
- Respect system font scaling where possible.

# 10. Tray and background behavior

ClipMorph needs monitoring to capture clipboard changes, but it must never hide that behavior.

- Monitoring is off on first launch.
- The user must explicitly enable it.
- “Continue in tray when window closes” is a separate opt-in.
- “Launch at login” is a separate opt-in and off by default.
- Show a tray icon and menu while monitoring: Active, Pause, Private Mode, Open ClipMorph, Quit.
- Tray icon/menu must expose monitoring state.
- Quit must actually stop native listeners, workers and background processes.
- If monitoring is off and the user closes the app, exit fully.
- Never install an invisible daemon/service.
- Do not keep a helper process alive after Quit.
- Test process cleanup on Windows, macOS and Linux.

# 11. Data model and limits

Design migrations and typed Rust models. At minimum support:

- `clips`: id, type, encrypted payload/blob reference, captured timestamp, source app metadata (if enabled), keyed dedupe fingerprint, MIME type, dimensions, size, sensitivity state, language, OCR state, expiry, pin/favourite state.
- `tags`: id, name, colour.
- `clip_tags`: clip/tag relationship.
- `collections`: id, name, description, sort order.
- `collection_rules`: validated smart-collection rules.
- `clip_metadata`: encrypted structured metadata and extracted palettes.
- `settings`: non-secret preferences only.
- `schema_migrations`: migration history.

All clip-derived data must be protected by the encrypted storage design. Avoid storing raw clipboard content in unencrypted logs, temporary files or caches.

Set conservative configurable limits for maximum text size, image size, queue depth, OCR concurrency and history retention. Document the defaults and why they exist. Reject oversized data safely and explain the reason to the user.

# 12. Performance and reliability

- Clipboard event handling should be fast and non-blocking.
- Debounce/coalesce repeated notifications.
- Use bounded queues and backpressure.
- Never run OCR on the UI thread.
- Cancel expensive jobs when a clip is deleted or the user cancels.
- Virtualise long clip lists.
- Lazy-load and decrypt previews only when needed.
- Use encrypted thumbnails and safe cache invalidation.
- Use migrations transactionally.
- Recover safely after a crash or forced shutdown.
- Handle locked/corrupt vaults without data loss.
- Provide a recoverable backup flow.
- Add benchmarks for 1k, 10k and 50k clips. Establish and publish measured results; do not invent performance numbers.

# 13. Testing requirements

Create automated tests for:
- Clipboard format parsing and size limits.
- Unicode, multiline text, HTML sanitisation and malformed payloads.
- Content classification.
- Secret detection and redaction.
- Encryption/decryption and wrong-key behavior.
- Database migrations, FTS search and retention.
- Deduplication and keyed fingerprints.
- Image metadata, palette extraction and perceptual hashing.
- OCR cancellation and unavailable-runtime behavior.
- Translation consent and provider errors.
- IPC input validation.
- App exclusion and Private Mode.
- Pause/resume/quit lifecycle.
- UI keyboard navigation and accessibility.
- All visible buttons and context-menu actions.
- Empty/loading/error states.
- Backup/restore and encrypted export.
- Installer/uninstaller smoke tests.

Use a fake clipboard provider for deterministic unit and UI tests. Keep real OS clipboard integration tests separate and run them on the relevant CI runners. Never place real secrets in fixtures.

Before release, run:
- `npm ci`
- `npm run typecheck`
- `npm run lint`
- `npm test`
- `npm run build`
- `cargo fmt --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- Tauri bundle builds for the supported CI targets.

If a script name differs, update the project scripts and documentation consistently.

# 14. Packaging and release identity

Use Tauri's current supported bundling configuration. Required identity:

- `productName`: `ClipMorph`
- `identifier`: `com.loganth.clipmorph`
- Windows executable: `ClipMorph.exe`
- Start Menu folder: `ClipMorph`
- Installer/uninstaller icon: the supplied ClipMorph `.ico`
- App icon set: derive every size from `branding/clipmorph-icon.png`
- NSIS install mode: current user by default.
- Offline WebView installation mode where supported and verified.
- Branded installer header and sidebar using the supplied BMP artwork.
- Matching uninstaller branding.
- Taskbar, title bar and tray must show ClipMorph identity.
- Never leave the IconMorph name or icon in generated metadata.

Use `npm run tauri -- icon branding/clipmorph-icon.png` (or the currently documented equivalent) to generate the full Tauri icon set. Inspect the generated filenames and update `tauri.conf.json` to match. Do not assume a command succeeded without checking its output.

Create a release workflow that:
- Builds Windows x64 first, then other supported targets.
- Produces Windows NSIS `.exe`, macOS packages and Linux packages as feasible.
- Uses a matrix for OS/architecture.
- Runs tests before packaging.
- Installs and launches the Windows `.exe` in CI and checks that the app window responds.
- Verifies that the installed app identity, icon, Start Menu shortcut and uninstaller are correct.
- Stops all app/monitor processes during cleanup.
- Generates SHA-256 checksums for release assets.
- Clearly reports unsigned builds and signing status. Never claim code signing when no certificate is configured.

# 15. Phased implementation plan

Do not try to implement everything in one giant unverified change. Work in phases and keep the application runnable after each phase.

**Phase 0 — Repository audit and design**
- Inspect current repository and official docs.
- Confirm platform targets and dependency choices.
- Create architecture, threat model, capability matrix and acceptance tests.
- Build the visual design system and navigation shell.

**Phase 1 — Native foundation and encrypted vault**
- Tauri app identity and custom icon.
- Rust command layer.
- Encrypted SQLite and key management.
- Migrations and typed models.
- Manual capture and manual copy-back.
- Basic clips list and detail view.

**Phase 2 — Clipboard monitoring**
- Windows event-driven monitor.
- macOS documented change-count adapter.
- Linux X11 adapter and truthful Wayland fallback.
- Opt-in, pause, Private Mode, tray and quit lifecycle.
- App exclusions and monitoring status.

**Phase 3 — Search and intelligent content**
- Encrypted FTS5 text/code search.
- HTML sanitisation and classification.
- Image metadata, palette, perceptual hash and OCR.
- Colour Explorer.
- Search filters, tags and collections.

**Phase 4 — Privacy and transformations**
- Sensitive-data detection and redaction editor.
- Retention, bulk delete and encrypted backup.
- User-triggered translation with explicit consent.
- Vault lock/unlock and diagnostics redaction.

**Phase 5 — Polish and release**
- Motion/accessibility pass.
- Performance and memory benchmarks.
- Platform integration tests.
- Installer, icon, tray and uninstaller verification.
- Documentation, changelog, checksums and release artifacts.

# 16. Definition of done

ClipMorph is not done because the screen looks good. It is done only when:

- A user can install and launch the real application.
- The installed Windows `.exe`, taskbar icon, Start Menu entry, tray icon and uninstaller all use the ClipMorph identity.
- Manual capture and copy-back work.
- Automatic monitoring works only after explicit opt-in and only on platforms where it is genuinely supported.
- Wayland limitations are clearly explained and manual capture remains useful.
- Captured data is encrypted at rest; there is no silent plaintext fallback.
- Search works on real saved content.
- Image OCR and colour search work where their local engines are available.
- Sensitive data is blocked or redacted according to the configured policy.
- Translation never sends content externally without explicit per-request consent.
- Pause, Private Mode, Quit and process cleanup work.
- No core feature is a fake button or static demo.
- Tests and builds pass on the supported targets.
- The documentation accurately describes the actual state of each platform.

# 17. Required delivery report

At the end, provide:
1. What was implemented in each phase.
2. Exact commands run and pass/fail results.
3. Platform capability matrix with tested OS/version and limitations.
4. Encryption design and evidence that the database/index/blob data is not plaintext.
5. Installer paths and app identity verification.
6. Known bugs and deferred work.
7. Measured startup, idle memory, search latency and capture latency.
8. Screenshots of the real running application.
9. Release artifacts and SHA-256 checksums.

Never state “fully working”, “secure”, “cross-platform” or “all tests passed” without the corresponding evidence.

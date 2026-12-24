# ClipMorph — QA and Release Checklist

## Before implementation
- [ ] Repository audit completed.
- [ ] Current official Tauri/platform API docs checked.
- [ ] Threat model and platform capability matrix approved.
- [ ] Branding assets copied into the project.
- [ ] Product identifier and package name are ClipMorph, not IconMorph.

## Functional checks
- [ ] Manual text capture.
- [ ] Manual image capture.
- [ ] Copy selected clip back to OS clipboard.
- [ ] Text and code classification.
- [ ] Real encrypted search.
- [ ] Tags, collections, pin and favourite.
- [ ] App exclusions.
- [ ] Pause and Private Mode.
- [ ] Retention and bulk deletion.
- [ ] Sensitive data block/redaction.
- [ ] Image metadata, palette and perceptual hash.
- [ ] OCR capability and unavailable state.
- [ ] Colour search and copy.
- [ ] Translation consent and provider error states.
- [ ] Encrypted backup and restore.
- [ ] All UI actions work; no decorative/inert buttons.

## Privacy/security checks
- [ ] Monitoring disabled on first launch.
- [ ] Continue-in-tray and launch-at-login separate opt-ins.
- [ ] No network request during normal capture/search.
- [ ] Database and FTS are encrypted.
- [ ] Images, thumbnails, OCR, metadata and backups encrypted.
- [ ] No plaintext test strings in database, WAL, cache, temp or logs.
- [ ] Wrong key and tampered blob tests pass.
- [ ] Sensitive test data never persisted unredacted.
- [ ] HTML sanitisation and IPC validation pass.
- [ ] Key material never appears in logs or ordinary config files.

## Platform checks
- [ ] Windows clipboard event listener works and stops.
- [ ] macOS change-count adapter respects privacy restrictions.
- [ ] Linux X11 listener works where supported.
- [ ] Wayland manual fallback is truthful and usable.
- [ ] Tray state and actions work.
- [ ] Quit removes all monitor/worker processes.
- [ ] Runtime capability matrix matches real tests.

## Build checks
- [ ] `npm ci`
- [ ] `npm run typecheck`
- [ ] `npm run lint`
- [ ] `npm test`
- [ ] `npm run build`
- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] Tauri build for each supported target.

## Windows installer checks
- [ ] `ClipMorph.exe` product name and file metadata.
- [ ] Correct ClipMorph `.ico` in app, taskbar and Start Menu.
- [ ] Correct ClipMorph installer icon and NSIS header/sidebar.
- [ ] Per-user install works without an unnecessary admin prompt.
- [ ] App opens and responds after install.
- [ ] Monitor stays off unless user opts in.
- [ ] Tray icon is correct and status is truthful.
- [ ] Upgrade over previous version works.
- [ ] Uninstaller branding is correct.
- [ ] Uninstall behavior for user vault data is explicit and safe.
- [ ] Reinstall works.
- [ ] No orphan background process remains.

## Release
- [ ] Changelog updated.
- [ ] Known limitations documented.
- [ ] Unsigned/signed status stated accurately.
- [ ] Release artifacts generated.
- [ ] SHA-256 checksums generated.
- [ ] Platform test report attached.
- [ ] Screenshots are from the real running application.

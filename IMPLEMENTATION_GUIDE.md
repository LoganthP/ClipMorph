# ClipMorph — Implementation Guide

## Suggested repository setup

Create a dedicated repository named `ClipMorph`. Keep this kit outside the source tree until the implementation agent has read it. Do not fork IconMorph or rename its source code; use it only as a quality and packaging reference.

Suggested baseline:
- Node.js 22 LTS or the current supported LTS.
- Rust stable toolchain.
- Tauri 2.
- React + TypeScript + Vite.
- Tailwind CSS 4.
- Motion for React.
- SQLCipher-backed SQLite with FTS5.
- Vitest + React Testing Library; Rust unit/integration tests.
- Playwright only for supported desktop E2E coverage; native OS tests remain separate.

## First commands

The exact Tauri scaffold command can change. Check the official Tauri 2 getting-started guide, then create a React + TypeScript + Vite Tauri app. Do not blindly copy an old command from a blog post.

After scaffolding:
1. Add the supplied brand artwork.
2. Set `productName` to `ClipMorph`.
3. Set identifier to `com.loganth.clipmorph`.
4. Set the main window title to `ClipMorph`.
5. Configure the custom icon set.
6. Set current-user NSIS installation and branded installer/uninstaller artwork.
7. Add the minimal CSP and Tauri capability permissions.
8. Confirm the app starts before adding clipboard code.

## Icon generation

The kit includes `branding/clipmorph-icon.png` (1024×1024) and `branding/clipmorph.ico`.

From the project root, use the current Tauri CLI icon generator. Typical command:

```bash
npm run tauri -- icon ../ClipMorph_Master_Build_Kit/branding/clipmorph-icon.png
```

If the kit is copied into the repository, use the local path:

```bash
npm run tauri -- icon branding/clipmorph-icon.png
```

Inspect the generated files and make `src-tauri/tauri.conf.json` point to the exact filenames produced. The included Windows `.ico` can be used for NSIS installer/uninstaller branding. Keep the PNG source in version control.

## Windows installer identity

Follow the current Tauri NSIS configuration schema. Configure:
- `productName`: `ClipMorph`
- `identifier`: `com.loganth.clipmorph`
- `windows.nsis.installMode`: `currentUser`
- `windows.nsis.installerIcon`: ClipMorph ICO
- `windows.nsis.uninstallerIcon`: ClipMorph ICO
- `windows.nsis.headerImage`: supplied header BMP
- `windows.nsis.sidebarImage`: supplied sidebar BMP
- `windows.nsis.startMenuFolder`: `ClipMorph`

Use offline WebView installation only if the current Tauri configuration supports it and CI verifies the bundle. Do not copy IconMorph's product metadata or version.

## Development order

1. App shell and visual system.
2. Encrypted vault and key management.
3. Manual clipboard capture and copy-back.
4. Windows event listener and explicit monitoring consent.
5. macOS and Linux adapters with truthful fallbacks.
6. Search, filters, collections and tags.
7. Sensitive-data masking.
8. Image metadata, palette, OCR and similarity.
9. Translation with explicit provider consent.
10. Tray, retention, export/restore, packaging and release.

Keep a runnable build at each stage. Commit small, reviewable changes. Ask the coding agent for exact test output after each phase.

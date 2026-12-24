# ClipMorph — Master Build Kit

**A privacy-first, intelligent clipboard workspace for Windows, macOS and Linux.**

This ZIP contains the build brief and implementation standards for creating ClipMorph as a real native desktop product—not a clickable prototype.

## Start here

1. Read `PRODUCT_SPEC.md` to understand the product boundaries.
2. Open `MASTER_BUILD_PROMPT.md`.
3. Give the complete prompt to your coding agent from the root of a new `ClipMorph` repository (or ask it to create the repository first).
4. Keep the `branding/` directory available to the agent. It contains an original ClipMorph logo in SVG, PNG and Windows ICO formats, plus Windows installer artwork.
5. Require the agent to implement one phase at a time, run the checks, and report evidence before moving to the next phase.

## What this kit is—and is not

- It is a detailed product specification, architecture, UI/UX brief, security model, platform-support policy, test plan and master implementation prompt.
- It includes original ClipMorph brand artwork. The mark is designed specifically for ClipMorph and is not copied from IconMorph.
- It is **not** a prebuilt application or a compiled installer. The coding agent must implement the application, test it on the target operating systems and produce release installers.
- The app must not claim a platform capability is supported until it has been implemented and verified on that platform.

## IconMorph design reference

The current `LoganthP/IconMorph` project uses a Tauri 2 + Rust core with a React/TypeScript/Vite UI, native platform adapters, a custom app icon set, a current-user Windows NSIS installer, offline WebView installation mode, and branded installer/uninstaller artwork. Its UI uses warm neutral surfaces, forest-charcoal text, expressive but restrained accent colours, Space Grotesk/Manrope/JetBrains Mono typography, a top workspace bar, command palette, theme switching, and Motion-based transitions.

ClipMorph should reuse the **quality bar and packaging philosophy**, not IconMorph's identity or source assets. ClipMorph has its own icon, name, colour accent and information architecture. Do not copy IconMorph source code, logo, mascot, screenshots or assets.

Reference repository: https://github.com/LoganthP/IconMorph  
Latest repository commit inspected for this kit: `63625aa39d158e31eed47f81e7f3fe60bb2ce4e6` (19 December 2026). The repository README documents v0.2.2.

## Recommended first build

- Native shell: Tauri 2.
- Native/core logic: Rust.
- UI: React 19 + TypeScript + Vite + Tailwind CSS 4.
- Motion: Motion for React, with reduced-motion support.
- Local database: encrypted SQLite with FTS5 inside the encrypted database.
- Key management: OS credential store/keychain, with a passphrase/session-only fallback when secure storage is unavailable.
- No cloud account, hosted database, telemetry or server is required for the core product.

## Branding files

| File | Purpose |
|---|---|
| `branding/clipmorph-mark.svg` | Scalable vector source mark |
| `branding/clipmorph-icon.png` | 1024×1024 application icon source |
| `branding/clipmorph.ico` | Windows multi-resolution icon |
| `branding/installer-header.bmp` | Compact Windows NSIS header artwork |
| `branding/installer-sidebar.bmp` | Windows NSIS sidebar artwork |

Copy the PNG source into the app repository, then use the Tauri icon generator to produce platform-specific icons. Keep the `.ico` for Windows NSIS branding. See `scripts/`.

## Important platform reality

Clipboard monitoring is not equally available everywhere. Windows supports event-driven clipboard notifications. macOS requires a documented change-count monitoring approach and must respect system privacy behavior. X11 can use selection notifications. Wayland intentionally restricts global clipboard access; ClipMorph must provide a user-triggered/manual capture fallback where no supported portal or compositor API exists. Never bypass OS privacy controls or describe a restricted platform as fully supported.

## AiWings artwork note

The connected AiWings image-generation balance was unavailable during this request, so this kit uses an original, hand-authored vector brand mark and matching raster/ICO assets instead.

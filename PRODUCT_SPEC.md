# ClipMorph — Product Requirements

## Product promise

ClipMorph is a local-first clipboard workspace. It turns the clipboard from a short-lived paste buffer into a searchable, organised and privacy-controlled personal tool.

## Users and use cases

- Developers: recover code, commands, stack traces, snippets and configuration values.
- Designers: find copied screenshots, colour values and palettes.
- Students/researchers: organise copied notes, quotations and references.
- Everyday users: recover text, links and images without searching through old documents.

## Core principles

1. Local by default.
2. Monitoring off until the user opts in.
3. Encrypted at rest; no plaintext fallback.
4. Useful without an account or internet connection.
5. Clear platform capability boundaries.
6. Every action reversible where practical.
7. No hidden background process.
8. Search must return real saved data only.

## First-run flow

1. Welcome screen explains what ClipMorph does.
2. Explain that automatic monitoring is optional and initially off.
3. Explain encrypted local storage and where the vault is kept.
4. Let the user choose: manual-only, or enable monitoring after a clear consent step.
5. Offer app exclusions and retention settings.
6. Explain whether this OS supports automatic capture, partial capture or manual-only capture.
7. Finish in an empty but useful workspace. Do not seed fake clipboard records.

## Functional acceptance criteria

| Area | Acceptance |
|---|---|
| Manual capture | User can capture current text/image from a button or supported shortcut. |
| Auto capture | Works only after explicit opt-in and platform capability verification. |
| Pause | Stops capture immediately and updates visible state. |
| Private Mode | Prevents all new persistence until disabled. |
| Search | Finds actual stored text/code/OCR/palette metadata. |
| Copy back | Writes the selected clip to the system clipboard and confirms success. |
| Sensitive data | Original high-risk content is not automatically persisted; redaction is reviewable. |
| Encryption | Database, FTS index, images, thumbnails, metadata and backups are protected. |
| Collections | User can create, rename, filter, reorder and delete collections. |
| Translation | User-triggered, with explicit consent before external transfer. |
| Export | Encrypted archive by default; plaintext export requires a warning and confirmation. |
| Retention | Expired clips are removed by a tested retention job. |
| Tray | Visible, controllable, and only active after user consent. |
| Quit | Stops listeners and workers; no orphan monitor remains. |

## First-release feature priority

**P0 — required:** encrypted vault, manual capture, manual copy-back, real history list, text/code search, pause/private mode, sensitive-data guard, delete/retention, Windows installer and icon.

**P1 — required before calling the app cross-platform:** verified Windows listener, macOS adapter, Linux X11 adapter, truthful Wayland manual fallback, tray lifecycle, encrypted backup/restore.

**P2 — advanced:** OCR, image perceptual duplicate search, colour similarity, collections, translation providers and advanced rules.

A feature may be deferred, but it must not be represented as complete until it passes its acceptance tests.

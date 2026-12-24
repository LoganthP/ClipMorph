# ClipMorph — Architecture and Data Model

## High-level design

```text
React UI
  ├─ Workspace shell / command palette / clip views
  ├─ Search and filters
  ├─ Privacy center and settings
  └─ Typed Tauri IPC
        │
Tauri 2 native shell
  ├─ Tray and lifecycle
  ├─ Capability detection
  └─ Typed Rust commands
        │
Rust application core
  ├─ Clipboard adapters (Windows / macOS / Linux X11 / Wayland fallback)
  ├─ Capture pipeline and bounded worker queue
  ├─ Sensitive-data classifier and redaction
  ├─ Content processors (HTML, code, images, OCR, colours)
  ├─ Search service
  ├─ Retention and export/import
  └─ Encryption and key management
        │
Encrypted local storage
  ├─ SQLCipher database + FTS5
  ├─ Encrypted image/blob storage
  ├─ Encrypted thumbnails and derived metadata
  └─ OS credential store for vault key
```

## Boundaries

- React owns presentation and transient UI state, not cryptographic decisions.
- Rust owns clipboard access, classification, encryption, persistence and search.
- No UI code may read raw native clipboard data directly.
- All IPC commands are typed, bounded and validated.
- The capture pipeline sends minimal UI events. Do not broadcast raw clip contents to every window.
- No HTTP server is required for core functionality.

## Suggested crate/module boundaries

- `clipboard`: platform-specific event source and manual read/write.
- `capture`: queue, policy checks, deduplication and persistence orchestration.
- `crypto`: key derivation, key wrapping, authenticated encryption and vault lock.
- `database`: migrations, transactions and encrypted FTS.
- `search`: query parsing, ranking, filters and pagination.
- `image`: metadata, resizing, palettes and perceptual hashes.
- `ocr`: local OCR provider abstraction and capability detection.
- `translation`: offline and external provider adapters with consent gates.
- `retention`: expiry, purge and cleanup.
- `tray`: visible status and pause/private/quit actions.

## Storage model

### `clips`
- `id`: random UUID.
- `kind`: text, code, image, colour, url, other.
- `created_at`: UTC timestamp.
- `source_app`: optional, only if the user enables source tracking.
- `mime_type`, `byte_length`, `width`, `height`: validated metadata.
- `encrypted_payload` or encrypted blob reference.
- `keyed_fingerprint`: keyed HMAC for deduplication.
- `sensitivity_state`: safe, masked, blocked, user-approved.
- `ocr_state`, `language`, `expires_at`.
- `pinned`, `favourite`, `collection_id`.

### Supporting tables
- `tags`, `clip_tags`, `collections`, `collection_rules`.
- `clip_palettes` for extracted colours.
- `clip_ocr` for OCR text.
- `schema_migrations`.
- `settings` for non-secret preferences only.

All clip-derived records, including FTS indexes, OCR output and palettes, must be within the encrypted database or separately authenticated-encrypted storage.

## Search

Use FTS5 inside the encrypted SQLCipher database. Keep query parsing typed and bounded. Search text/code and OCR text; filter by type, date, tag, source and collection. Colour search uses normalized colour values and a perceptual comparison. Image similarity uses a perceptual hash. Avoid unencrypted sidecar indexes or debug dumps.

## Key management

- Generate a random vault key with a cryptographically secure RNG.
- Store the wrapped/database key in the platform credential store.
- If the credential store is unavailable, use a passphrase flow with Argon2id or session-only mode.
- Do not store secrets in ordinary settings.
- Define lock, unlock, rotation, backup and recovery behavior before release.

## Reliability

- Database writes are transactional.
- Capture uses a bounded queue with explicit drop/retry behavior.
- Native listener shutdown is awaited.
- OCR and image jobs are cancellable.
- Migrations are versioned and tested against prior schema versions.
- On database corruption, preserve the original file and guide the user through recovery; never overwrite it automatically.

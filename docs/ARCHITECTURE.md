# Architecture

```
React UI (src/)             presentation and short-lived UI state only
   │  typed IPC, 71 commands, each granted in capabilities/default.json
src-tauri                   window, tray, autostart, file dialogs; thin calls into the engine
   │  every command runs on a blocking thread, never on the UI thread
clipmorph-core::Engine      policy, vault, search, images, OCR, backups, translation
   │
clipmorph-platform          native clipboard events and access
```

The page has no file system, shell, HTTP or clipboard permission. It can call ClipMorph's commands and listen to its events, nothing else.

## How something gets saved

```
native event ─▶ listener thread ─▶ one-slot channel ─▶ capture thread
                                                          │ read clipboard (size limits, retries if busy)
                                                          ▼
Engine::ingest   the only way into the vault, for automatic, manual and typed clips alike
  private mode? ─ excluded app? ─ marked private by the app? ─ own copy?   → skipped, with the reason
  duplicate (keyed fingerprint)?                                            → moved to the top
  looks secret?                          → held in memory, reviewed, then saved masked or discarded
  classify · colours · thumbnail · palette · hash
  one transaction: clip, image, colours, both search indexes
  images are queued for text recognition
```

The channel holds a single "something changed" token. A burst of copies can't build up work: the capture thread always reads the latest content.

Pausing, Private Mode, locking and quitting stop the native listener itself and wait for its threads. They are not flags checked later.

## Vault

One SQLCipher file, `clipmorph.vault`, plus `vault.json`, which holds no secrets.

| Data folder | |
|---|---|
| Windows | `%LOCALAPPDATA%\com.loganth.clipmorph` |
| Linux | `~/.local/share/com.loganth.clipmorph` |
| macOS | `~/Library/Application Support/com.loganth.clipmorph` |

Images and thumbnails are stored inside the database, not beside it. That makes deletion atomic (content, preview, recognised text, colours and index entries go in one transaction) and leaves no second storage format to get wrong.

### Schema

| Table | Holds |
|---|---|
| `clips` | content, kind, language, times, counters, flags, sensitivity, OCR state, perceptual hash |
| `clip_images` | full PNG and thumbnail |
| `clip_ocr` | recognised text and whether it was masked |
| `clip_colors` | colours from palettes and from text |
| `tags`, `clip_tags`, `collections`, `collection_rules` | organisation |
| `clips_fts` | FTS5 word index with prefixes, for ranked search |
| `clips_tri` | FTS5 trigram index, for substrings and typos |
| `translations` | finished translations, newest 1,000 |
| `counters` | per-kind totals kept by triggers, so the overview never scans |
| `settings`, `excluded_apps`, `sensitive_rules`, `recent_searches`, `schema_migrations` | |

Migrations live in `db.rs`, run in order, one transaction each. A vault from a newer version is refused, not guessed at.

## Search

1. Words and prefixes, ranked with BM25 (titles and tags weigh more).
2. If that finds fewer than 200, substrings through the trigram index, confirmed against the real text.
3. If there is still nothing, similar spellings: trigram candidates checked with Damerau–Levenshtein distance.

User input is always quoted before it reaches FTS5. Operators: `type:` `tag:` `app:` `lang:` `is:pinned` `is:favourite` `after:` `before:` `on:`.

A colour value or name as the query also finds clips containing close colours (CIEDE2000).

## Backups

`CLIPMORPH-BACKUP-1` header, then 64 KiB chunks sealed with XChaCha20-Poly1305 in the STREAM construction, so chunks can't be reordered, removed or cut off unnoticed. The key comes from the backup passphrase through Argon2id. The payload is a copy of the vault encrypted with its own random key, so the temporary file used while writing is never plaintext. Restore merges in one transaction; a bad or interrupted restore changes nothing.

## What was taken from IconMorph

The approach, not the code: Tauri 2 with a separate Rust core crate, commands declared in `build.rs` and granted explicitly, bundled fonts, a per-user branded NSIS installer, and a release job that installs and launches the result. Changed after reading that repository: versions are checked for agreement before a release (IconMorph's `package.json`, `Cargo.toml` and `tauri.conf.json` differ), publishing waits for the installer test, and WebView2 uses the small bootstrapper instead of the 190 MB offline package.

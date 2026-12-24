# ClipMorph — Privacy and Security Requirements

## Threat model

Assume clipboard data may contain passwords, tokens, private keys, personal identifiers, financial details, confidential work material and private images. Assume local malware or another process may inspect ordinary files and logs. The design must reduce accidental exposure; it cannot promise protection from a fully compromised operating system or a malicious process running with the user's privileges.

## Defaults

- Automatic monitoring: OFF.
- Launch at login: OFF.
- Continue in tray: OFF.
- External translation: OFF until configured and explicitly invoked.
- Telemetry: OFF.
- Cloud sync: not included.
- Sensitive-content auto-save: blocked by default.
- Backup: encrypted by default.

## Encryption requirements

- SQLCipher or an equally vetted encrypted SQLite implementation.
- FTS5/search index within the encrypted database.
- Encrypt original images, thumbnails, OCR text, extracted palettes, metadata and backup archives.
- Use authenticated encryption and unique nonces.
- Store keys in Windows Credential Manager, macOS Keychain or Linux Secret Service.
- Use Argon2id for passphrase-derived key protection.
- No plaintext fallback when key storage is unavailable.
- Do not persist plaintext temporary files. If a temporary file is unavoidable, use a private location, strict permissions, bounded lifetime and guaranteed cleanup; prefer in-memory processing.
- Ensure database journals/WAL files are encrypted by the selected implementation and configuration.

## Sensitive-data detection

Detection is best-effort and must be transparent. Include patterns for common API keys, bearer tokens, private-key headers, password assignments, card-like numbers, recovery phrases and user-defined patterns.

For high-risk matches:
1. Do not persist the original automatically.
2. Tell the user the item was blocked.
3. Offer a masked/redacted version for deliberate saving.
4. Show the redaction before copy/export.
5. Never include the original in logs or telemetry.

Do not claim detection is perfect. Provide a clear warning that pattern detection cannot identify every secret.

## External processing

- No clipboard content may be sent to a remote service automatically.
- Translation is user-triggered and must show the destination/provider and the exact text scope before sending.
- Never upload an entire clip history for one translation.
- API keys live in the OS credential store.
- Provide a local-only mode that disables all external providers.
- No AI feature may be silently enabled.

## Logging and diagnostics

- Log event IDs, timing, error categories and non-sensitive metadata only.
- Never log clipboard payloads, OCR text, API keys, tokens, encryption keys or full paths containing personal names.
- Diagnostic export must be previewable and scrubbed.
- Crash reporting is off unless the user explicitly opts in.

## Deletion and retention

- Retention is user-configurable.
- Delete original payload, thumbnail, OCR, palette, index entries and related metadata together.
- Provide a clear all-history purge with confirmation.
- Document the limits of secure deletion on SSDs, copy-on-write filesystems and backups. Do not promise forensic erasure.
- Encrypted backup rotation and deletion must be documented.

## Security acceptance checks

- Search the database, WAL/journal, caches, temp folders and logs for known test fixture strings after capture; none should appear in plaintext.
- Wrong vault key must fail safely.
- Tampered encrypted blobs must fail authentication.
- Sensitive test fixtures must never be logged or persisted unredacted.
- IPC rejects oversized or malformed input.
- HTML sanitisation blocks script/event-handler injection.
- No untrusted clipboard content is interpreted as executable code or HTML.
- No remote request occurs during normal local capture/search.

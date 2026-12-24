# Known limitations

- **Not code-signed.** Windows SmartScreen and macOS Gatekeeper will warn. Signing needs a certificate.
- **Little tested on real Windows.** It has been seen opening there, but the full test run was on Linux. See [PLATFORMS.md](PLATFORMS.md) for exactly what was tested where.
- **macOS has never been run.** Expect to fix something on first contact.
- **Wayland is manual only.** This won't change unless compositors offer a supported way.
- **Translation quality varies.** The built-in models are small. Short phrases can be detected as the wrong language, and an occasional sentence comes out clipped, seen once with Tamil. The first use of a language needs the internet; that download has been tested on Linux, not yet on real Windows.
- **LibreTranslate and DeepL** were tested against a local stand-in server, not the real services.
- **Very short code is filed as text**, for example a one-function snippet. Detection prefers to be cautious.
- **Copied files aren't captured**, only text, HTML and images.
- **Formatting is simplified.** Fonts, colours and remote images in rich text are dropped on purpose.
- **Very long clips** are stored whole, but only the first 200,000 characters are searchable (20,000 for substring and typo matching).
- **Text searches rank up to 2,000 results.** The count then shows "2,000+".
- **Secret detection is best effort.** Wallet phrases are recognised in English only.
- **A computer-unlock vault can be reopened by anyone using your account.** Use a passphrase if that matters.
- **No undo for deletion.** It asks first.

# What could come next

1. Run on real Windows and macOS, then sign and notarise.
2. A small quick-paste window for the global shortcut.
3. Copied files and file lists.
4. Apple Vision for text recognition on macOS.
5. Automatic updates with signed packages.

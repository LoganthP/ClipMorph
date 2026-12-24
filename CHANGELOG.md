# Changelog

## 0.3.0 (unreleased)

- A welcome screen with **Get started**, shown once, the first time ClipMorph opens on a computer.
- The website, in `website/`.
- Fixed: the sort box went blank after clearing a search sorted by newest.
- Fixed: deleting the clip you had open could briefly show an error in its details.

## 0.2.0 (unreleased)

- Built-in translator: Firefox's translation engine runs inside the app. No account, key or server. Each language is downloaded once, checked against a pinned checksum, then works offline.
- Detects the language of the text, with the choice always shown and changeable.
- Vaults that never set up a translator switch to the built-in one. A configured server or key is left alone.
- Text for a server on this computer never goes through a configured proxy.
- LibreTranslate and DeepL remain as options for people who already use them.

## 0.1.0 (unreleased)

First version.

- Encrypted vault (SQLCipher) opened by the system credential store, a passphrase, or for one session only.
- Automatic capture on Windows, macOS and Linux/X11 after explicit consent; manual capture everywhere.
- Text, formatted text, code, images, links and colours, each with its own preview.
- Search with ranking, prefixes, substrings, typo tolerance, filters and operators.
- Text recognition, palettes and near-duplicate detection for images.
- Colour explorer with perceptual similarity, palettes and contrast checks.
- Secret detection with masking and review; custom patterns; excluded apps; Private Mode.
- Collections, smart collections, tags, pins and favourites.
- Building on Windows no longer needs CMake or NASM.
- Encrypted backup and merge restore; retention limits; key rotation.
- Optional translation through LibreTranslate or DeepL, approved one request at a time.
- Tray, launch at login and a global shortcut, each off until chosen.

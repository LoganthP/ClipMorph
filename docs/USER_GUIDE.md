# User guide

## Starting

1. Choose how the vault opens. **Unlock with this computer** is the simplest. A **passphrase** also protects you from other people using your account, and can't be recovered. **This session only** writes nothing to disk.
2. Choose whether ClipMorph should save what you copy automatically. If not, press **Capture** (or `Ctrl Shift V` in the window) whenever you want to keep something.

## Finding things

`Ctrl K` searches from anywhere in the app. Useful operators:

| Type | To find |
|---|---|
| `type:code` `type:image` `type:url` | one kind of clip |
| `tag:work` | clips with a tag |
| `lang:python` | code in a language |
| `is:pinned` `is:favourite` | marked clips |
| `after:yesterday` `before:2026-12-01` `on:today` | by date |
| `#69B8AE` or `salmon` | clips containing that colour |

## In the list

`↑` `↓` move, `Enter` copies, `Space` selects, `P` pins, `F` marks a favourite, `Delete` deletes. `Shift`-click selects a range. Right-click for more. Double-click copies.

## Deleting

**Delete all** is at the top of Overview, Clips and Collections. On Clips it becomes **Delete these** when you search or filter, and removes only what is shown. Pinned clips and favourites are kept unless you turn that off. Deleting a collection keeps its clips.

## When something is held back

If you copy something that looks like a password or key, a coral **to review** button appears. Save a masked copy, keep the original, or discard it. It is forgotten after 10 minutes.

Tune this under **Privacy › Secrets**: turn rules on or off, add your own patterns, and try them on sample text.

## Staying in the background

Closing the window quits ClipMorph. To keep capturing, turn on **Settings › Keep running in the tray**. The tray menu shows the current state and has Pause, Private Mode and Quit.

## Backups

**Privacy › Back up** writes one encrypted file. Restoring adds its clips to the vault you have open and skips what's already there. That's also how you move to another computer.

## Translation

Open **Translate**, type or paste text, and pick a language. No account, API key or server is needed.

The first time you use a language, ClipMorph asks to download it from Mozilla (about 15 to 50 MB each way). After that it works offline. Translating between two languages other than English uses both, by way of English. Remove languages in **Settings › Translation**.

Each finished translation is added to **History**, below the two boxes. You can search, copy, reopen or delete them there. It keeps the latest 1,000. To stop saving them, turn off **Settings › Translation › Save translation history**.

Translations are made by a small model on your computer. Expect the gist to be right, and check anything important.

If you already run a [LibreTranslate](https://github.com/LibreTranslate/LibreTranslate) server or have a DeepL key, you can choose either in **Settings › Translation**. Only those send text, and you approve every request.

## Text in images

On Windows this uses the recognition built into Windows. On Linux and macOS, install Tesseract (`sudo apt install tesseract-ocr` or `brew install tesseract`), then press **Check again** in Settings.

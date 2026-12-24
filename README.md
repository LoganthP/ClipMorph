<p align="center"><img src="branding/clipmorph-mark.svg" width="112" alt=""></p>

# ClipMorph

**Your clipboard, evolved.** A private clipboard manager for the desktop. It keeps what you copy (text, code, images, colours and links) in an encrypted vault on your computer, and lets you find it again.

![The clip list with a code snippet open](docs/screenshots/clips.png)

- **Knows what you copied.** Code is highlighted, colours are swatches, links show where they go, images show their palette.
- **Finds it again.** Search text, code, links, tags, colours and the words inside images. Typos are fine.
- **Private by default.** Monitoring is off until you turn it on. No account, no sync, no telemetry.
- **Holds back secrets.** Things that look like passwords, keys or card numbers aren't saved until you review them.
- **Encrypted throughout.** Text, images, thumbnails, recognised text, tags and the search index are all inside one SQLCipher file.

## Install

| System | Package | Tested |
|---|---|---|
| Windows 10/11 x64 | `ClipMorph_0.3.0_x64-setup.exe` | Installer and engine under Wine; window on real Windows by CI |
| Linux x64 (X11) | `.deb`, `.AppImage` | Whole app, end to end |
| Linux x64 (Wayland) | same | Manual capture only, by design of Wayland |
| macOS 11+ | build from source | Type-checked only so far |

The installer is not code-signed, so Windows SmartScreen shows a warning: choose **More info**, then **Run anyway**. It installs for your user only and doesn't ask for administrator rights. If the WebView2 runtime is missing (it comes with Windows 10 and 11), the installer downloads it from Microsoft.

[docs/USER_GUIDE.md](docs/USER_GUIDE.md) covers everyday use.

## Website

`website/` is a plain static site: open `website/index.html`, or upload the folder to any host. After building new installers, put them in `release/` with the source archive and run `node scripts/update-website.mjs` to copy them in and refresh the checksums.

## Build it

### Windows

You need four things. Rust alone isn't enough: it uses Microsoft's linker, and SQLCipher compiles OpenSSL, which needs Perl. In PowerShell:

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install StrawberryPerl.StrawberryPerl
winget install Rustlang.Rustup
winget install OpenJS.NodeJS.LTS
```

The build tools take several GB. **Open a new terminal afterwards**, so the new programs are found. If you see ``linker `link.exe` not found``, the first line is missing or didn't finish; VS Code doesn't include the linker.

### Linux and macOS

[Node.js 22+](https://nodejs.org), [Rust stable](https://rustup.rs) and [Tauri's system prerequisites](https://v2.tauri.app/start/prerequisites/).

### Then

```bash
npm ci
npm run tauri -- dev      # run with live reload
npm run tauri -- build    # make installers in target/release/bundle/
```

Every check CI runs:

```bash
npm run typecheck && npm run lint && npm test && npm run build
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

On Windows, `./scripts/verify-windows-installer.ps1` installs the built package, checks that it opens and captures nothing without consent, and uninstalls it.

## Layout

```
crates/clipmorph-platform/   native clipboard events, reading and writing (Windows, macOS, X11)
crates/clipmorph-core/       engine: vault, capture policy, search, images, colours, OCR, backups
src-tauri/                   desktop shell: window, tray, IPC commands, installer configuration
src/                         React interface
e2e/                         drives the real app and measures it
scripts/                     icons, installer verification, version check
docs/                        guides and reports
```

## Documentation

[Architecture](docs/ARCHITECTURE.md) · [Security and threat model](docs/SECURITY.md) · [Platform support](docs/PLATFORMS.md) · [Testing report](docs/TESTING.md) · [Performance](docs/PERFORMANCE.md) · [Limitations and what's next](docs/LIMITATIONS.md)

## Licence

[MIT](LICENSE). Bundled fonts (Space Grotesk, Manrope, JetBrains Mono) are under the SIL Open Font License; the licence texts are in `src/assets/fonts/`.

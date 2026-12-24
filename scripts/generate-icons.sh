#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SOURCE="$ROOT/branding/clipmorph-icon.png"
[[ -f "$SOURCE" ]] || { echo "Missing branding/clipmorph-icon.png" >&2; exit 1; }
[[ -f "$ROOT/package.json" ]] || { echo "Copy this script into the ClipMorph repository root first." >&2; exit 1; }
cd "$ROOT"
echo "Generating Tauri icon set from ClipMorph artwork..."
npm run tauri -- icon "$SOURCE"
echo "Inspect src-tauri/icons and update tauri.conf.json to match the generated filenames."

#!/usr/bin/env bash
# Regenerates every icon from branding/. Needs Python 3 with Pillow, and `npm ci` done.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
python3 scripts/prepare-branding.py
npm run tauri -- icon build/icon-source.png
rm -rf src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/Square*.png src-tauri/icons/StoreLogo.png

# Regenerates every icon from branding/. Needs Python 3 with Pillow, and `npm ci` done.
$ErrorActionPreference = "Stop"
Set-Location (Split-Path -Parent $PSScriptRoot)
python scripts/prepare-branding.py
if ($LASTEXITCODE -ne 0) { throw "Artwork preparation failed." }
npm run tauri -- icon build/icon-source.png
if ($LASTEXITCODE -ne 0) { throw "Tauri icon generation failed." }
Remove-Item -Recurse -Force src-tauri/icons/android, src-tauri/icons/ios, src-tauri/icons/Square*.png, src-tauri/icons/StoreLogo.png -ErrorAction SilentlyContinue

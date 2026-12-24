$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Source = Join-Path $Root "branding\clipmorph-icon.png"
if (!(Test-Path $Source)) { throw "Missing branding\clipmorph-icon.png" }
if (!(Test-Path (Join-Path $Root "package.json"))) { throw "Run this script from a ClipMorph repository containing package.json." }
Write-Host "Generating Tauri icon set from ClipMorph artwork..."
npm run tauri -- icon $Source
if ($LASTEXITCODE -ne 0) { throw "Tauri icon generation failed." }
Write-Host "Inspect src-tauri\icons and update tauri.conf.json to match the generated filenames."

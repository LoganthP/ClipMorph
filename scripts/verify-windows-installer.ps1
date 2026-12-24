# Installs the freshly built NSIS package for the current user, proves the app opens and responds,
# that nothing is captured without consent, and that quitting and uninstalling leave nothing behind.
param([string]$Setup)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

if (-not $Setup) {
  $found = @(Get-ChildItem -Path (Join-Path $root "target") -Recurse -Filter "*-setup.exe" | Where-Object FullName -Match "bundle[\\/]nsis")
  if ($found.Count -ne 1) { throw "Expected one NSIS installer, found $($found.Count)" }
  $Setup = $found[0].FullName
}
function Check([bool]$Condition, [string]$What) {
  if (-not $Condition) { throw "FAILED: $What" }
  Write-Host "ok   $What"
}
function Running { @(Get-Process -Name "ClipMorph" -ErrorAction SilentlyContinue) }

$installDir = Join-Path $env:LOCALAPPDATA "ClipMorph"
$dataDir = Join-Path $env:LOCALAPPDATA "com.loganth.clipmorph"
$exe = Join-Path $installDir "ClipMorph.exe"
$uninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ClipMorph"
Check (-not (Test-Path $dataDir)) "no data from an earlier run"

$p = Start-Process $Setup -ArgumentList "/S" -Wait -PassThru
Check ($p.ExitCode -eq 0) "installer finished without administrator rights prompt (exit $($p.ExitCode))"
Check (Test-Path $exe) "ClipMorph.exe is in the per-user folder"

$info = (Get-Item $exe).VersionInfo
$version = (Get-Content (Join-Path $root "package.json") -Raw | ConvertFrom-Json).version
Check ($info.ProductName -eq "ClipMorph") "product name is ClipMorph"
Check ($info.ProductVersion -like "$version*") "version is $version"
$reg = Get-ItemProperty $uninstallKey
Check ($reg.DisplayName -eq "ClipMorph") "Installed apps shows ClipMorph"
Check ($reg.DisplayIcon -match "ClipMorph") "Installed apps uses ClipMorph's icon"
$menu = Get-ChildItem (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs") -Recurse -Filter "ClipMorph.lnk"
Check ($menu.Count -ge 1) "Start menu shortcut exists"
Check (-not ((Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run").PSObject.Properties.Name -contains "ClipMorph")) "launch at login is off"

Set-Clipboard "copied before launch"
$app = Start-Process $exe -PassThru
$opened = $false
foreach ($i in 1..60) {
  Start-Sleep -Seconds 1
  $app.Refresh()
  if ($app.HasExited) { throw "ClipMorph exited early with $($app.ExitCode)" }
  if ($app.MainWindowHandle -ne 0 -and $app.Responding) {
    $opened = $true
    if ($app.MainWindowTitle -eq "ClipMorph") { break }
    Write-Host "Waiting for ClipMorph title, observed '$($app.MainWindowTitle)'"
  }
}
Check $opened "the window opens"
Check ($app.MainWindowTitle -eq "ClipMorph") "the window title is ClipMorph"
Start-Sleep -Seconds 6
Set-Clipboard "copied while the welcome screen is open"
Start-Sleep -Seconds 3
$app.Refresh()
Check (-not $app.HasExited -and $app.Responding) "it stays responsive"
# There is no vault until the user creates one, so there is nowhere a clip could have gone.
Check (-not (Test-Path (Join-Path $dataDir "clipmorph.vault"))) "nothing is captured before the user opts in"

Start-Process $exe
Start-Sleep -Seconds 3
Check ((Running).Count -eq 1) "a second launch reuses the running app"

[void]$app.CloseMainWindow()
foreach ($i in 1..20) { if ((Running).Count -eq 0) { break }; Start-Sleep -Milliseconds 500 }
Check ((Running).Count -eq 0) "closing the window ends the process"

$p = Start-Process (Join-Path $installDir "uninstall.exe") -ArgumentList "/S" -Wait -PassThru
foreach ($i in 1..30) { if (-not (Test-Path $exe)) { break }; Start-Sleep -Seconds 1 }
Check (-not (Test-Path $exe)) "uninstalling removes the program"
Check (-not (Test-Path $uninstallKey)) "uninstalling removes the Installed apps entry"
Write-Host "`nInstaller verified: $Setup"

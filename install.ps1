# PitWindow installieren: Dateien nach %USERPROFILE%\PitWindow\bin kopieren,
# OpenXR-Layer fuer den aktuellen Benutzer eintragen, Startmenue-Verknuepfung anlegen.
param([string]$BuildDir = "$env:USERPROFILE\.pitwindow-build\release")

$ErrorActionPreference = 'Stop'
$setup = Join-Path $BuildDir 'pitwindow-setup.exe'
if (-not (Test-Path $setup)) { throw "Nicht gefunden: $setup (erst 'cargo build --release' ausfuehren)" }

& $setup install
if ($LASTEXITCODE -ne 0) { throw "Installation fehlgeschlagen" }

$bin = Join-Path $env:USERPROFILE 'PitWindow\bin'
$lnkDir = Join-Path ([Environment]::GetFolderPath('Programs')) ''
$shell = New-Object -ComObject WScript.Shell
$lnk = $shell.CreateShortcut((Join-Path $lnkDir 'PitWindow.lnk'))
$lnk.TargetPath = Join-Path $bin 'pitwindow.exe'
$lnk.WorkingDirectory = $bin
$lnk.Description = 'PitWindow - Passthrough-Masken fuer Virtual Desktop'
$lnk.Save()
Write-Host "Startmenue-Verknuepfung: $(Join-Path $lnkDir 'PitWindow.lnk')"

& (Join-Path $bin 'pitwindow-setup.exe') status

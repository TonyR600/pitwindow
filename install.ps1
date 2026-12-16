# Install PitWindow: copy the files to %USERPROFILE%\PitWindow\bin, register the
# OpenXR layer for the current user and create a Start menu shortcut.
# Messages follow the PitWindow language setting (English or German).
param([string]$BuildDir = "$env:USERPROFILE\.pitwindow-build\release")

$ErrorActionPreference = 'Stop'
$setup = Join-Path $BuildDir 'pitwindow-setup.exe'
if (-not (Test-Path $setup)) {
    throw "Not found / nicht gefunden: $setup (run 'cargo build --release' first / erst 'cargo build --release' ausfuehren)"
}
$de = (& $setup lang) -eq 'de'
function Get-Text([string]$En, [string]$De) { if ($de) { $De } else { $En } }

& $setup install
if ($LASTEXITCODE -ne 0) { throw (Get-Text 'Installation failed' 'Installation fehlgeschlagen') }

$bin = Join-Path $env:USERPROFILE 'PitWindow\bin'
$lnkDir = [Environment]::GetFolderPath('Programs')
$shell = New-Object -ComObject WScript.Shell
$lnk = $shell.CreateShortcut((Join-Path $lnkDir 'PitWindow.lnk'))
$lnk.TargetPath = Join-Path $bin 'pitwindow.exe'
$lnk.WorkingDirectory = $bin
$lnk.Description = Get-Text 'PitWindow - passthrough masks for Virtual Desktop' 'PitWindow - Passthrough-Masken fuer Virtual Desktop'
$lnk.Save()
Write-Host "$(Get-Text 'Start menu shortcut:' 'Startmenue-Verknuepfung:') $(Join-Path $lnkDir 'PitWindow.lnk')"

& (Join-Path $bin 'pitwindow-setup.exe') status

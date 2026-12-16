# PitWindow aktualisieren: neue Version installieren und Anleitung kopieren.
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'install.ps1')
Copy-Item (Join-Path $PSScriptRoot 'ANLEITUNG.md') (Join-Path $env:USERPROFILE 'PitWindow\ANLEITUNG.md') -Force
$shots = Join-Path $env:USERPROFILE 'PitWindow\docs\screenshots'
New-Item -ItemType Directory -Force $shots | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'docs\screenshots\*.png') $shots -Force
Get-Item (Join-Path $env:USERPROFILE 'PitWindow\bin\pitwindow.exe'), (Join-Path $env:USERPROFILE 'PitWindow\bin\pitwindow_layer.dll') | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
Write-Host 'PitWindow ist aktualisiert.'

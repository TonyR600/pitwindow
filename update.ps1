# Update PitWindow: install the new build and copy the guides (EN + DE).
# Messages follow the PitWindow language setting (English or German).
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'install.ps1')
$home_ = Join-Path $env:USERPROFILE 'PitWindow'
$de = (& (Join-Path $home_ 'bin\pitwindow-setup.exe') lang) -eq 'de'
foreach ($md in 'GUIDE.md', 'ANLEITUNG.md') {
    Copy-Item (Join-Path $PSScriptRoot $md) (Join-Path $home_ $md) -Force
}
$shots = Join-Path $home_ 'docs\screenshots'
if (Test-Path $shots) { Remove-Item $shots -Recurse -Force }
New-Item -ItemType Directory -Force $shots | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'docs\screenshots\*') $shots -Recurse -Force
Get-Item (Join-Path $home_ 'bin\pitwindow.exe'), (Join-Path $home_ 'bin\pitwindow_layer.dll') | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
if ($de) { Write-Host 'PitWindow ist aktualisiert.' } else { Write-Host 'PitWindow updated.' }

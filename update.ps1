# Update PitWindow: install the new build and copy the guides (EN + DE).
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'install.ps1')
$home_ = Join-Path $env:USERPROFILE 'PitWindow'
foreach ($md in 'GUIDE.md', 'ANLEITUNG.md') {
    Copy-Item (Join-Path $PSScriptRoot $md) (Join-Path $home_ $md) -Force
}
$shots = Join-Path $home_ 'docs\screenshots'
if (Test-Path $shots) { Remove-Item $shots -Recurse -Force }
New-Item -ItemType Directory -Force $shots | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'docs\screenshots\*') $shots -Recurse -Force
Get-Item (Join-Path $home_ 'bin\pitwindow.exe'), (Join-Path $home_ 'bin\pitwindow_layer.dll') | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
Write-Host 'PitWindow updated.'

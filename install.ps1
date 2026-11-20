# NALA-CreatorOS-Studio-rs Windows 11 Native Installer (Zero-Python / Zero-Node)
$ErrorActionPreference = "Stop"
$InstallDir = Join-Path $env:LOCALAPPDATA "NALA-CreatorOS-Studio"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $InstallDir "workflows") | Out-Null

$SrcExe = Join-Path $PSScriptRoot "NALA-CreatorOS-Studio.exe"
if (-not (Test-Path $SrcExe)) {
    $SrcExe = Get-ChildItem -Path $PSScriptRoot -Filter "*windows*.exe" | Select-Object -First 1 -ExpandProperty FullName
}
Copy-Item -Force $SrcExe (Join-Path $InstallDir "NALA-CreatorOS-Studio.exe")
if (Test-Path (Join-Path $PSScriptRoot "workflows")) {
    Copy-Item -Force -Recurse (Join-Path $PSScriptRoot "workflows\*") (Join-Path $InstallDir "workflows")
}

# Create Desktop Shortcut
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut((Join-Path ([Environment]::GetFolderPath("Desktop")) "NALA-CreatorOS-Studio.lnk"))
$Shortcut.TargetPath = Join-Path $InstallDir "NALA-CreatorOS-Studio.exe"
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "NALA-CreatorOS-Studio (100% Native Safe Rust)"
$Shortcut.Save()

# Run built-in P1-P8 self-test
& (Join-Path $InstallDir "NALA-CreatorOS-Studio.exe") --self-test
Write-Host "Installed NALA-CreatorOS-Studio to $InstallDir and created Desktop shortcut." -ForegroundColor Green

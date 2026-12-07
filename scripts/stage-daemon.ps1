# Build the privileged helper and place it where Tauri's externalBin expects it.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$BuildProfile = if ($args.Count -gt 0) { $args[0] } else { "release" }
if ($BuildProfile -eq "release") {
    cargo build --release -p z2-daemon
    $Src = "target\release\z2-daemon.exe"
} else {
    cargo build -p z2-daemon
    $Src = "target\debug\z2-daemon.exe"
}

$Triple = (rustc -vV | Select-String '^host:').ToString().Split(' ', 2)[1].Trim()
New-Item -ItemType Directory -Force -Path "src-tauri\binaries" | Out-Null
Copy-Item -Force $Src "src-tauri\binaries\z2-daemon-$Triple.exe"
Write-Host "staged src-tauri\binaries\z2-daemon-$Triple.exe"

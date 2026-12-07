# Fetch and verify the pinned Windows engine/strategy payloads.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$Cache = if ($env:Z2_CACHE_DIR) { $env:Z2_CACHE_DIR } else { Join-Path $Root ".cache\engines" }
$Res = Join-Path $Root "resources"
New-Item -ItemType Directory -Force -Path $Cache, (Join-Path $Res "engines"), (Join-Path $Res "lua"), (Join-Path $Res "lists"), (Join-Path $Res "bin") | Out-Null

$Flowseal = @{
    Url = "https://github.com/Flowseal/zapret-discord-youtube/releases/download/2.0.0/zapret-discord-youtube-2.0.0.zip"
    Sha = "d684dd566ff286a4c4fc5615e06455058859f01e98142e2853468a9509ac3d70"
    File = "flowseal.zip"
}
$Zapret2 = @{
    Url = "https://github.com/bol-van/zapret2/releases/download/v1.0.8/zapret2-v1.0.8.zip"
    Sha = "f2b84934a72536ec0ab4fdf71881a7d596ba67aef3f241dc8c9bc6260e534dd2"
    File = "zapret2.zip"
}

function Get-Pinned {
    param($Spec)
    $path = Join-Path $Cache $Spec.File
    if (-not (Test-Path $path)) {
        Write-Host "==> downloading $($Spec.File)"
        Invoke-WebRequest -Uri $Spec.Url -OutFile "$path.part" -UseBasicParsing
        Move-Item -Force "$path.part" $path
    }
    $actual = (Get-FileHash -Algorithm SHA256 $path).Hash.ToLowerInvariant()
    if ($actual -ne $Spec.Sha) {
        throw "SHA256 mismatch for $($Spec.File): expected $($Spec.Sha), got $actual"
    }
    return $path
}

$flowZip = Get-Pinned $Flowseal
$z2Zip = Get-Pinned $Zapret2
$flowDir = Join-Path $Cache "flowseal"
$z2Dir = Join-Path $Cache "zapret2"
if (-not (Test-Path $flowDir)) { Expand-Archive -Path $flowZip -DestinationPath $flowDir -Force }
if (-not (Test-Path $z2Dir)) { Expand-Archive -Path $z2Zip -DestinationPath $z2Dir -Force }

$flowRoot = Get-ChildItem $flowDir -Directory | Where-Object { $_.Name -ne "__MACOSX" } | Select-Object -First 1
$z2Root = Get-ChildItem $z2Dir -Directory | Where-Object { $_.Name -ne "__MACOSX" } | Select-Object -First 1

Write-Host "==> installing Flowseal lists, Lua and fake payloads"
Copy-Item -Force (Join-Path $flowRoot "lists\*") (Join-Path $Res "lists")
Copy-Item -Force (Join-Path $flowRoot "LICENSE.txt") (Join-Path $Res "LICENSE.flowseal.txt") -ErrorAction SilentlyContinue
Copy-Item -Force (Join-Path $z2Root "docs\LICENSE.txt") (Join-Path $Res "LICENSE.zapret2.txt") -ErrorAction SilentlyContinue
Copy-Item -Force (Join-Path $flowRoot "lua\*") (Join-Path $Res "lua")
Get-ChildItem (Join-Path $flowRoot "bin") -Filter *.bin | ForEach-Object { Copy-Item -Force $_.FullName (Join-Path $Res "bin") }
Get-ChildItem (Join-Path $z2Root "lua") -Filter *.lua | ForEach-Object {
    $target = Join-Path (Join-Path $Res "lua") $_.Name
    if (-not (Test-Path $target)) { Copy-Item $_.FullName $target }
}

Write-Host "==> installing winws2 + WinDivert"
$engineDir = Join-Path $Res "engines\windows-x86_64"
New-Item -ItemType Directory -Force -Path $engineDir | Out-Null
Copy-Item -Force (Join-Path $z2Root "binaries\windows-x86_64\winws2.exe") $engineDir
Copy-Item -Force (Join-Path $z2Root "binaries\windows-x86_64\WinDivert.dll") $engineDir
Copy-Item -Force (Join-Path $z2Root "binaries\windows-x86_64\WinDivert64.sys") $engineDir
Copy-Item -Force (Join-Path $z2Root "binaries\windows-x86_64\cygwin1.dll") $engineDir

Set-Content -Path (Join-Path $Res "engines\VERSION") -Value "v1.0.8" -NoNewline
Set-Content -Path (Join-Path $Res "engines\tg-ws-proxy-rs.VERSION") -Value "v2.7.2" -NoNewline
Write-Host "==> done"

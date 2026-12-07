#!/usr/bin/env bash
# Fetch and verify the pinned engine/strategy payloads.
#
# This script is intentionally conservative: every archive is pinned by
# SHA256, and nothing is executed from the downloaded archives. The macOS
# tpws engine is built from the pinned zapret source with the same `make mac`
# target upstream ships.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CACHE="${Z2_CACHE_DIR:-$ROOT/.cache/engines}"
RES="$ROOT/resources"
mkdir -p "$CACHE" "$RES/engines" "$RES/lua" "$RES/lists" "$RES/bin"

FLOWSEAL_URL="https://github.com/Flowseal/zapret-discord-youtube/releases/download/2.0.0/zapret-discord-youtube-2.0.0.zip"
FLOWSEAL_SHA="d684dd566ff286a4c4fc5615e06455058859f01e98142e2853468a9509ac3d70"
ZAPRET2_URL="https://github.com/bol-van/zapret2/releases/download/v1.0.8/zapret2-v1.0.8.zip"
ZAPRET2_SHA="f2b84934a72536ec0ab4fdf71881a7d596ba67aef3f241dc8c9bc6260e534dd2"
ZAPRET_URL="https://github.com/bol-van/zapret/releases/download/v72.13/zapret-v72.13.tar.gz"
ZAPRET_SHA="25c74e6c5f48963fa244c2955e76694a07c39447245a0457e2efdc74b3317e68"

fetch() {
    local url="$1" sha="$2" name="$3"
    local file="$CACHE/$name"
    if [[ ! -f "$file" ]]; then
        echo "==> downloading $name"
        curl -fL --retry 3 --connect-timeout 15 -o "$file.part" "$url"
        mv "$file.part" "$file"
    fi
    if command -v shasum >/dev/null 2>&1; then
        echo "$sha  $file" | shasum -a 256 -c -
    else
        echo "$sha  $file" | sha256sum -c -
    fi
}

fetch "$FLOWSEAL_URL" "$FLOWSEAL_SHA" "flowseal.zip"
fetch "$ZAPRET2_URL" "$ZAPRET2_SHA" "zapret2.zip"

FLOW_DIR="$CACHE/flowseal"
Z2_DIR="$CACHE/zapret2"
if [[ ! -d "$FLOW_DIR" ]]; then
    mkdir -p "$FLOW_DIR"
    unzip -q "$CACHE/flowseal.zip" -d "$FLOW_DIR"
fi
if [[ ! -d "$Z2_DIR" ]]; then
    mkdir -p "$Z2_DIR"
    unzip -q "$CACHE/zapret2.zip" -d "$Z2_DIR"
fi
FLOW_ROOT="$(find "$FLOW_DIR" -mindepth 1 -maxdepth 1 -type d ! -name "__MACOSX" | head -1)"
Z2_ROOT="$(find "$Z2_DIR" -mindepth 1 -maxdepth 1 -type d ! -name "__MACOSX" | head -1)"

echo "==> installing Flowseal lists, Lua and fake payloads"
cp -f "$FLOW_ROOT"/lists/* "$RES/lists/"
cp -f "$FLOW_ROOT/LICENSE.txt" "$RES/LICENSE.flowseal.txt" 2>/dev/null || true
cp -f "$Z2_ROOT/docs/LICENSE.txt" "$RES/LICENSE.zapret2.txt" 2>/dev/null || true
cp -f "$FLOW_ROOT"/lua/* "$RES/lua/"
find "$FLOW_ROOT/bin" -maxdepth 1 -type f -name "*.bin" -exec cp -f {} "$RES/bin/" \;
cp -fn "$Z2_ROOT"/lua/*.lua "$RES/lua/" 2>/dev/null || true

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS-$ARCH" in
    Darwin-arm64|Darwin-x86_64)
        echo "==> building tpws for macOS (universal arm64 + x86_64)"
        fetch "$ZAPRET_URL" "$ZAPRET_SHA" "zapret.tar.gz"
        ZAPRET_DIR="$CACHE/zapret"
        if [[ ! -d "$ZAPRET_DIR" ]]; then
            mkdir -p "$ZAPRET_DIR"
            tar -xzf "$CACHE/zapret.tar.gz" -C "$ZAPRET_DIR"
        fi
        ZAPRET_ROOT="$(find "$ZAPRET_DIR" -mindepth 1 -maxdepth 1 -type d ! -name "__MACOSX" | head -1)"
        cp -f "$ZAPRET_ROOT/docs/LICENSE.txt" "$RES/LICENSE.zapret.txt" 2>/dev/null || true
        make -C "$ZAPRET_ROOT/tpws" mac
        mkdir -p "$RES/engines/macos"
        cp -f "$ZAPRET_ROOT/tpws/tpws" "$RES/engines/macos/tpws"
        ;;
    Linux-x86_64)
        mkdir -p "$RES/engines/linux-x86_64"
        cp -f "$Z2_ROOT/binaries/linux-x86_64/nfqws2" "$RES/engines/linux-x86_64/nfqws2"
        ;;
    Linux-aarch64|Linux-arm64)
        mkdir -p "$RES/engines/linux-arm64"
        cp -f "$Z2_ROOT/binaries/linux-arm64/nfqws2" "$RES/engines/linux-arm64/nfqws2"
        ;;
    *)
        echo "WARNING: no engine staged for $OS-$ARCH" >&2
        ;;
esac

if [[ "$OS" == "Darwin" || "$OS" == "Linux" ]]; then
    echo "v1.0.8" > "$RES/engines/VERSION"
    echo "v2.7.2" > "$RES/engines/tg-ws-proxy-rs.VERSION"
fi

echo "==> done. resources:"
du -sh "$RES"/* 2>/dev/null || true

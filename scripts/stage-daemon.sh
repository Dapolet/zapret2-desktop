#!/usr/bin/env bash
# Build the privileged helper and place it where Tauri's externalBin expects it.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="${1:-release}"
cd "$ROOT"

if [[ "$PROFILE" == "release" ]]; then
    cargo build --release -p z2-daemon
    SRC="target/release/z2-daemon"
else
    cargo build -p z2-daemon
    SRC="target/debug/z2-daemon"
fi

TRIPLE="$(rustc -vV | sed -n 's/host: //p')"
mkdir -p src-tauri/binaries
cp -f "$SRC" "src-tauri/binaries/z2-daemon-$TRIPLE"
if [[ "$(uname -s)" == "Darwin" ]]; then
    codesign --force --sign - "src-tauri/binaries/z2-daemon-$TRIPLE" 2>/dev/null || true
fi
echo "staged src-tauri/binaries/z2-daemon-$TRIPLE"

# zapret2 Desktop

<p align="center">
  <a href="https://github.com/Dapolet/zapret2-desktop/actions/workflows/ci.yml"><img src="https://github.com/Dapolet/zapret2-desktop/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/Dapolet/zapret2-desktop/actions/workflows/release.yml"><img src="https://github.com/Dapolet/zapret2-desktop/actions/workflows/release.yml/badge.svg" alt="Release" /></a>

  <img src="assets/icon.png" width="96" height="96" alt="zapret2 Desktop" />
</p>

A cross-platform desktop front end for the [zapret2](https://github.com/bol-van/zapret2)
DPI-bypass engine, with built-in strategy updates from
[Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube)
and an optional Telegram MTProto → WebSocket bridge.

The app runs the bypass locally. There is no VPN, no remote server and no account.

<p align="center">
  <img src="assets/screenshot.png" width="860" alt="zapret2 Desktop dashboard" />
</p>

> **Status: functional foundation, not a finished 1.0.** The macOS tpws path,
> Flowseal import, update notifications, Doctor, logs and settings are wired.
> Windows/Linux engine backends and the remaining "full parity" features
> (auto-tune, per-app split tunneling, DNS switching, Telegram bridge lifecycle)
> are the next milestones. See [docs/MILESTONES.md](docs/MILESTONES.md).

## Platform support

| Platform | Engine | Interception | Notes |
|---|---|---|---|
| Windows 10/11 x64 | `winws2` (zapret2) | WinDivert | Full UDP/QUIC support. |
| Linux x86_64 / arm64 | `nfqws2` (zapret2) | nftables → NFQUEUE | Static engine binary; needs `nft`. |
| macOS 13+ | `tpws` (zapret v1) | PF `rdr` anchors | **TCP only.** zapret2 itself does not support macOS (no `ipdivert`); `tpws` is bol-van's official macOS-capable engine. Discord voice/UDP is not covered. |

Flowseal 2.0.0 profiles use `winws2` and are therefore Windows-only. They can be
imported and inspected on every OS, but macOS uses the built-in `tpws` presets.

## Features

- **One-click start / stop** with a tray menu and background helper.
- **Strategy manager** — built-in presets plus versioned Flowseal imports with
  rollback-friendly directories.
- **Update notifications** — watches Flowseal, bol-van/zapret2 and
  tg-ws-proxy-rs; desktop notification + in-app banner, then review & import.
  Never auto-applies an upstream release.
- **Doctor** — privileges, engine binary, PF/nftables, default route, conflicts.
- **Live logs** from the helper and the engine.
- **English / Russian / Ukrainian** UI.
- **Dark / light / system theme**, autostart, close-to-tray.
- **Telegram bridge settings** with a QR-ready `tg://` link (the Rust
  `tg-ws-proxy-rs` module is the embedding target; lifecycle wiring is next).
- **Pinned supply chain** — every engine archive is SHA256-pinned in
  `scripts/fetch_engines.*`; the macOS `tpws` is built from pinned source.

## Install

Download an installer from [Releases](https://github.com/Dapolet/zapret2-desktop/releases):

- macOS: `.dmg` (universal arm64 + x86_64)
- Windows: NSIS `.exe`
- Linux: `.deb`, `.AppImage`, or portable `.tar.gz`

The builds are **not code-signed** yet. macOS Gatekeeper will warn (right-click →
Open, or `xattr -dr com.apple.quarantine`); Windows SmartScreen will warn.
The privileged helper is installed with an administrator prompt from Settings.

## First run

1. Open the app.
2. Settings → **Install helper** and approve the administrator prompt.
3. Strategies → pick a preset → **Use this strategy** (or the top-right
   **Enable bypass**).
4. Updates → **Check for updates** to see the latest Flowseal release.

On macOS the helper is a LaunchDaemon; on Linux a systemd unit; on Windows a
scheduled task running as SYSTEM. The GUI itself never runs as root.

## Build from source

Requirements: Node.js 20+, stable Rust, and the platform Tauri prerequisites
(Xcode command-line tools on macOS, WebKitGTK 4.1 + GTK3 on Linux, MSVC +
WebView2 on Windows).

```bash
git clone https://github.com/Dapolet/zapret2-desktop.git
cd zapret2-desktop
npm ci

# Pinned engines, Lua presets, lists and fake payloads:
bash scripts/fetch_engines.sh        # macOS / Linux
# pwsh -File scripts/fetch_engines.ps1  # Windows

# Build the privileged helper and stage it as a Tauri sidecar:
bash scripts/stage-daemon.sh release
# pwsh -File scripts/stage-daemon.ps1 release

npm run tauri dev      # development
npm run tauri build    # installers in target/release/bundle/
```

`scripts/fetch_engines.sh` builds `tpws` with upstream's own `make mac` target,
so a full Xcode toolchain is required on macOS. `tpws` is universal
(arm64 + x86_64).

## Repository layout

```text
crates/z2-core       strategy model, Flowseal parser, archive importer, update checker
crates/z2-platform   macOS PF/tpws, Linux nftables/nfqws2, Windows WinDivert/winws2
crates/z2-daemon     privileged helper: JSON-lines IPC, engine supervisor, logs
src-tauri            Tauri v2 desktop app (tray, notifications, commands)
src                  React 18 + TypeScript + Tailwind UI
resources            pinned engines, Lua, lists, fake payloads
scripts              fetch/stage helpers with SHA256 pins
docs                 architecture, milestones, security model
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the privilege model, IPC
protocol and platform backends.

## Security

The helper is a root/SYSTEM process. It only accepts connections from the
console user's socket (0600, chowned by the daemon), validates profile
arguments, and confines engine file paths to the app's resource/data
directories. Details and reporting: [SECURITY.md](SECURITY.md).

## Credits

- [bol-van](https://github.com/bol-van/zapret2) — zapret2 engine, tpws, the DPI
  bypass method itself. MIT.
- [Flowseal](https://github.com/Flowseal/zapret-discord-youtube) — strategies
  and lists. MIT.
- [valnesfjord/tg-ws-proxy-rs](https://github.com/valnesfjord/tg-ws-proxy-rs) —
  Rust Telegram bridge (MIT), itself a port of
  [Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy).
- [WinDivert](https://github.com/basil00/WinDivert) — LGPLv3/GPLv2 driver.

## License

MIT. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

# Architecture

## Goals

1. One Rust + Tauri codebase for Windows, Linux and macOS.
2. The engine survives window close; no zombie drivers or broken networking.
3. Strategy updates are visible and importable, but never applied silently.
4. The GUI never runs with root/Administrator privileges.
5. A fresh install contains everything it needs, with pinned upstream artifacts.

## Process model

```text
┌──────────────────────────┐        JSON lines over a local socket
│  zapret2-desktop (GUI)   │  ───────────────────────────────────────┐
│  Tauri v2 + React        │                                         │
│  unprivileged            │                                         ▼
└──────────────────────────┘                         ┌─────────────────────────────┐
                                                     │  z2-daemon (privileged)     │
                                                     │  Windows: SYSTEM task       │
                                                     │  Linux:   systemd (root)    │
                                                     │  macOS:   LaunchDaemon      │
                                                     └──────────────┬──────────────┘
                                                                    │ owns
                                                                    ▼
                                                     ┌─────────────────────────────┐
                                                     │  engine                     │
                                                     │  winws2 / nfqws2 / tpws     │
                                                     └─────────────────────────────┘
```

The GUI is a normal user process. It asks the helper to start/stop, reads logs,
runs probes and installs updates. A GUI crash cannot stop the bypass; stopping
the helper stops the engine and clears firewall rules.

## Crates

| Crate | Responsibility |
|---|---|
| `z2-core` | Config, profile model, Flowseal `.bat` parser, safe archive extraction, versioned strategy store, GitHub release checker, HTTP probe. No Tauri/GUI dependencies. |
| `z2-platform` | OS backends: engine paths, argument preparation, PF/nftables rules, elevation checks, helper install, Doctor checks. |
| `z2-daemon` | Privileged helper binary. JSON-lines server, engine supervisor, log ring buffer, service installation. |
| `src-tauri` | Tauri commands, tray, notifications, autostart, background update task. |
| `src` | React UI. |

## IPC

- Windows: named pipe `\\.\pipe\zapret2-desktop` (transport TODO; the GUI returns
  a clear error on Windows until the pipe server lands).
- Linux/macOS: Unix socket `/run/zapret2-desktop/daemon.sock` or
  `/var/run/zapret2-desktop/daemon.sock`, with a per-user fallback in
  `<data>/runtime/daemon.sock` for development.
- One JSON object per line. `PROTOCOL_VERSION = 1`.
- Requests: `hello`, `status`, `start`, `stop`, `logs`, `clear-logs`, `probe`,
  `doctor`, `install-service`, `uninstall-service`, `shutdown`.
- Responses: `hello`, `status`, `ok`, `logs`, `probe`, `doctor`, `error`.
- The GUI polls `status` and `logs`; updates arrive as Tauri events. This keeps
  the daemon stateless and easy to supervise.

### Socket ownership

The daemon is root/SYSTEM. On Unix it creates the socket with mode `0600` and
chowns it to the interactive console user (`/dev/console` on macOS; `/dev/console`
or `/run/user/*` on Linux). Only that user can connect. The GUI's fallback socket
is created by a user-level daemon for development and is never used for real
interception.

### Argument validation

The daemon does not trust the GUI. Before launching an engine it:

- requires the profile's engine to match the platform;
- rejects arguments that do not start with `--`;
- for path-bearing options (`--lua-init`, `--hostlist*`, `--ipset*`, `--writable`,
  `--pidfile`, `--debug`) requires absolute paths to stay under the app's
  resource/data/strategy/runtime directories and rejects `..`;
- rejects NUL bytes and overlong arguments.

This prevents a compromised or buggy UI from turning `--lua-init=@/etc/shadow`
into a root file read.

## Platform backends

### macOS — tpws + PF

zapret2 has no macOS engine: bol-van documents that macOS lacks a suitable packet
interception facility (`ipdivert` was removed). The project therefore uses
`tpws`, the official transparent-proxy engine from zapret v1, built with
upstream's `make mac` target.

- `tpws` listens on `127.0.0.1:988` and must run as root (`--user=root`), because
  PF redirects only non-root traffic; root-owned connections would otherwise loop
  back into the proxy.
- The daemon writes PF anchors under `/etc/pf.anchors/` and idempotently adds
  `rdr-anchor "zapret2-desktop"` / `anchor "zapret2-desktop"` to `/etc/pf.conf`
  (backup: `/etc/pf.conf.zapret2-desktop.bak`).
- Rules redirect TCP 80/443 from `lo0` into tpws and `route-to` the WAN interface
  for the same ports, excluding root traffic.
- Stop clears the anchors but leaves PF enabled and does not remove the pf.conf
  anchor declarations (they are harmless and avoid repeated edits).
- Limitation: TCP only. QUIC/UDP and Discord voice are not bypassed.

### Linux — nfqws2 + nftables

- The static `nfqws2` binary from the pinned zapret2 release is bundled per arch.
- The daemon creates `table inet z2_desktop` with an output chain that queues the
  profile's captured TCP/UDP ports to NFQUEUE 200 (`bypass` so a stopped engine
  does not black-hole traffic).
- `meta skuid 0 accept` prevents the root engine's own traffic from looping.
- Imported Flowseal profiles are translated: WinDivert-only `--wf-*` options are
  dropped; the Lua/desync arguments and `--filter-*` options carry over; a
  `--qnum=200` is injected.
- Needs root and the `nft` binary (kernel nftables is standard on modern distros).

### Windows — winws2 + WinDivert

- Bundled `winws2.exe`, `WinDivert.dll`, `WinDivert64.sys`, `cygwin1.dll`.
- `winws2` receives the profile's `--wf-tcp-out` / `--wf-udp-out` filters; if the
  imported profile omits them, they are added from the parsed capture spec.
- The helper runs as SYSTEM via a scheduled task (`schtasks /SC ONSTART /RU SYSTEM`).
- WinDivert loads on demand; no permanent driver service is installed by us.
- The named-pipe IPC transport is still a TODO; the rest of the Windows path is
  in place for the next milestone.

## Strategy store and updates

```text
<data>/strategies/
  flowseal/
    2.0.0/
      bundle.json
      lua/ lists/ bin/ ...
    2.0.1/
  active.json
```

- Downloads are limited to 256 MB and extracted with traversal, symlink and
  size checks (`z2-core::archive`).
- A release is extracted to a temporary directory, measured, then renamed into
  place. Re-importing a version keeps the old copy until the new one is complete.
- `active.json` points at the version used for profile discovery.
- The update checker uses `GET /repos/{owner}/{repo}/releases/latest` with an
  `ETag` cache and falls back to the repository's Atom feed when the
  unauthenticated GitHub API is rate-limited.
- The background task emits `updates-changed` and shows a desktop notification.
  It never downloads or imports by itself.

## Config and paths

`<config>/config.toml` (macOS: `~/Library/Application Support/zapret2-desktop/`,
Linux: `~/.config/zapret2-desktop/`, Windows: `%APPDATA%\zapret2-desktop\`).

User data (strategies, logs, cache) lives under the platform data directory.
`Z2_CONFIG_DIR`, `Z2_DATA_DIR`, `Z2_CACHE_DIR`, `Z2_RUNTIME_DIR` and
`Z2_RESOURCE_DIR` override locations for development and tests.

## Packaging

- Tauri bundles `resources/` and the `z2-daemon` sidecar.
- `scripts/fetch_engines.*` downloads pinned archives, verifies SHA256, and
  stages only the current platform's engine. macOS builds `tpws` from source.
- Engines, Lua, lists and fake payloads are bundled, so a fresh install works
  offline after installation.
- Unsigned builds are intentional for now. Signing/notarization is a CI switch,
  not a code change.

## CI

`.github/workflows/ci.yml` runs formatting, Clippy with `-D warnings`, Rust
tests, TypeScript checking, the frontend build and `tauri build` on macOS,
Linux and Windows. `.github/workflows/release.yml` builds a universal macOS DMG,
Linux deb/AppImage and a Windows NSIS installer on tags, plus portable archives.

# Testing

## Local checks

```bash
npm run check                  # TypeScript
npm run build                  # Vite production bundle
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p z2-core -p z2-platform -p z2-daemon --all-targets
```

## macOS end-to-end (validated)

Environment: macOS 15 arm64, `tpws` built from zapret v72.13, helper installed
as a LaunchDaemon.

1. Install the helper (`z2-daemon --install` via the app/Settings).
2. Start the built-in balanced profile through the daemon IPC.
3. PF anchors load and `tpws` listens on `127.0.0.1:988`.
4. `curl https://www.youtube.com/` through the bypass returned HTTP 200.
5. Stop clears the PF anchors; direct traffic returns to normal.

The end-to-end run also exposed and fixed:

- PF anchor declarations must be inserted next to Apple's anchors, not appended
  after `load anchor`.
- `route-to` must precede the protocol section in the PF rule.
- The installed helper needs its own copy of `resources/`, owned by root.
- Built-in profiles must use resource-relative paths so the GUI and helper can
  resolve them against different resource roots.
- The launchd service binary must be owned by root; bootstrap may need one retry.

## Platform matrix

| Check | macOS | Linux | Windows |
|---|---|---|---|
| Frontend build | ✅ local | CI | CI |
| Rust fmt/clippy | ✅ local | CI | CI |
| Unit tests | ✅ local | CI | CI (logic crates) |
| Bundle build | ✅ local `.app` | CI deb/AppImage | CI NSIS |
| Live engine run | ✅ tpws/PF | not yet | not yet |

## Manual checks still needed

- macOS: clean account, Gatekeeper flow, DMG install, gatekeeper bypass.
- Linux: nftables rules on a real distro/ISP, `pkexec` helper install, arm64.
- Windows: SYSTEM scheduled task, WinDivert start/stop, named-pipe DACL,
  imported Flowseal profiles, antivirus conflicts.
- Telegram bridge lifecycle and DNS/split-tunnel backends.

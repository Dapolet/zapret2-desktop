# Milestones

## M0 — Foundation (done)

- [x] Rust workspace: `z2-core`, `z2-platform`, `z2-daemon`, Tauri app.
- [x] Config model + TOML persistence with validation.
- [x] Profile model, port capture model, built-in macOS/Windows/Linux presets.
- [x] Flowseal `.bat` parser (variables, caret continuations, `--new` profiles).
- [x] Safe zip/tar.gz extraction and versioned strategy store.
- [x] GitHub release checker with ETag cache + Atom fallback.
- [x] Privileged daemon with JSON-lines IPC, log ring buffer, engine supervisor.
- [x] macOS PF + tpws backend, Linux nftables + nfqws2 backend, Windows
      WinDivert + winws2 preparation.
- [x] Root-argument path validation.
- [x] Tauri UI: dashboard, strategies, updates, Telegram settings, DNS, split
      tunnel, Doctor, logs, settings; EN/RU/UK; tray; notifications; autostart.
- [x] CI matrix and release workflow; pinned engine fetch scripts.

## M1 — macOS end-to-end (next)

- [ ] Run the helper installer from a signed/ad-hoc app and verify the
      LaunchDaemon handoff on a clean macOS account.
- [ ] Validate PF redirect + tpws against a real ISP/DPI setup.
- [ ] Add the "force TCP" QUIC-block option to the macOS backend.
- [ ] Auto-tune: try the built-in tpws presets, probe, keep the winner.
- [ ] Watchdog: re-probe on interval, restart with the next preset on failure.
- [ ] Package a universal DMG and test Gatekeeper instructions.

## M2 — Windows parity

- [ ] Windows named-pipe transport (server + client).
- [ ] Verify the SYSTEM scheduled task install/uninstall.
- [ ] Test imported Flowseal 2.0.0 profiles with WinDivert.
- [ ] Monitor/WinDivert conflict diagnosis (FWP_E_IN_USE, antivirus).
- [ ] Per-app split tunneling using the Flowseal `winws2-split` approach or
      WinDivert process filters.

## M3 — Linux parity

- [ ] Verify nftables rules across nft 1.0.1+ and iptables-nft fallback.
- [ ] Package `.deb` / `.rpm` with the systemd unit and WebKitGTK dependency.
- [ ] AppImage flow with a first-run pkexec helper install.
- [ ] Per-app split tunneling via cgroups/UID rules.
- [ ] Arm64 release builds.

## M4 — Remaining parity features

- [ ] Telegram bridge lifecycle in the daemon (`tg-ws-proxy-rs` embedded
      library, secret storage in the OS keychain).
- [ ] DNS apply/reset per platform (networksetup, resolvectl, netsh) + split DNS.
- [ ] Custom profile editor and `.bat` / zapret config import.
- [ ] YouTube speed test and richer probes.
- [ ] Auto-update for the app itself with signed Tauri artifacts.
- [ ] Localization completion for Ukrainian.
- [ ] Bundled/signed Windows and macOS releases.

## Known limitations

- macOS bypass is TCP-only (`tpws`); UDP/QUIC and Discord voice are not covered.
- Flowseal profiles are Windows-only; macOS shows them for reference.
- Windows IPC and per-app split tunneling are not wired yet.
- Builds are unsigned; Gatekeeper/SmartScreen warnings are expected.

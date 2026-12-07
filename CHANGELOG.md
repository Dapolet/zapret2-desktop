# Changelog

## 0.1.0 — foundation

- Cross-platform Rust + Tauri app for the zapret2 DPI-bypass engine.
- macOS: `tpws` + PF anchor backend, validated against YouTube (TCP).
- Linux: `nfqws2` + nftables/NFQUEUE backend, including Flowseal argument
  translation.
- Windows: `winws2` + WinDivert preparation, named-pipe IPC server/client and
  SYSTEM scheduled-task helper.
- Privileged helper (`z2-daemon`) with JSON-lines IPC, engine supervision,
  log ring buffer, PF/nftables cleanup and root-safe profile validation.
- Flowseal strategy importer: `.bat` parser, versioned store, rollback-friendly
  directories, daemon-owned installation into a root-only store.
- GitHub release watcher for Flowseal, bol-van/zapret2 and tg-ws-proxy-rs with
  ETag cache, Atom fallback, desktop notifications and review/import UI.
- Tauri UI: dashboard, strategies (search/filter/pagination), updates, Telegram
  settings + QR link, DNS, split tunneling, Doctor, logs, settings.
- English, Russian and Ukrainian UI; dark/light/system theme; tray; autostart.
- Pinned SHA256 engine fetch scripts and GitHub Actions CI/release workflows.

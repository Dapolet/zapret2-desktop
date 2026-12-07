# Security model

## Trust boundary

`z2-daemon` runs as root (macOS/Linux) or SYSTEM (Windows). The Tauri GUI runs
as the logged-in user and never elevates itself.

The daemon treats the GUI as **untrusted input**:

- The Unix socket is mode `0600` and owned by the interactive console user.
  Other local users cannot connect.
- Every `start` request is validated before the engine is launched:
  - the profile engine must match the platform;
  - arguments must start with `--`;
  - path-bearing options are confined to the app's resource, data, strategy and
    runtime directories; `..` components are rejected;
  - NUL bytes and oversized arguments are rejected.
- Engine binaries are resolved by the daemon from fixed resource paths; the
  client cannot choose an executable.
- The daemon uses `Command` with an argument vector (no shell), so argument
  quoting cannot become shell injection.

On Windows the helper listens on `\\.\pipe\zapret2-desktop` with remote clients
rejected and enforces the same profile validation. Applying a restrictive
DACL (SYSTEM, Administrators, owner user) is the next hardening step; the
default pipe ACL is the current limitation.

## What the daemon can do

The engine intentionally manipulates packets and loads a kernel driver/queue:

- macOS: `pfctl`, `/etc/pf.conf`, `/etc/pf.anchors`, tpws.
- Linux: `nft` table `inet z2_desktop`, NFQUEUE 200, nfqws2.
- Windows: WinDivert driver, winws2.

Starting a profile is equivalent to granting the engine packet-level access.
Only install the helper if you trust this codebase and the pinned engine
artifacts.

## Supply chain

- `scripts/fetch_engines.sh` and `.ps1` pin SHA256 hashes for the Flowseal and
  zapret2 archives and abort on mismatch.
- The macOS `tpws` binary is built from a pinned zapret source archive with
  upstream's `make mac` target.
- GitHub release metadata is fetched over HTTPS; archives are extracted with
  traversal, symlink and size limits.
- App installers are currently unsigned. Verify downloads against the release
  page and the build logs before running them.

## Reporting

Open a private security advisory on GitHub if the repository has advisories
enabled, or contact the maintainer listed in the repository profile. Please do
not publish a working exploit before a fix is available.

Include:

- OS/version and app version;
- the exact command or UI action;
- whether the privileged helper was installed;
- relevant daemon log lines (redact secrets).

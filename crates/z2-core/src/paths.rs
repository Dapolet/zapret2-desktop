use std::fs;
use std::path::{Path, PathBuf};

use directories::BaseDirs;

use crate::error::Result;

/// Every filesystem location the app and the daemon need.
///
/// The daemon runs as root and must use the same *resource* and *data* layout
/// as the GUI, but it uses a system runtime directory for its socket. GUI
/// processes use the per-user paths.
#[derive(Clone, Debug)]
pub struct Paths {
    /// Persistent, user-writable application data.
    pub data: PathBuf,
    /// User configuration (config.toml lives here on Linux).
    pub config_dir: PathBuf,
    /// Non-essential, rebuildable cache.
    pub cache: PathBuf,
    /// Ring logs, crash dumps, exported diagnostics.
    pub logs: PathBuf,
    /// Installed strategy bundles (versioned directories).
    pub strategies: PathBuf,
    /// Runtime sockets and pid files.
    pub runtime: PathBuf,
    /// Bundled engines, Lua presets, lists, helper binaries.
    pub resources: PathBuf,
}

impl Paths {
    /// Normal per-user paths. Used by the GUI and by an unprivileged daemon in
    /// development mode.
    pub fn discover() -> Result<Self> {
        let base = BaseDirs::new()
            .ok_or_else(|| crate::Error::config("cannot determine the home directory"))?;

        #[cfg(target_os = "macos")]
        let (data, config_dir, cache, runtime) = (
            base.data_dir().join("zapret2-desktop"),
            base.data_dir().join("zapret2-desktop"),
            base.cache_dir().join("zapret2-desktop"),
            PathBuf::from("/var/run/zapret2-desktop"),
        );

        #[cfg(target_os = "linux")]
        let (data, config_dir, cache, runtime) = (
            base.data_dir().join("zapret2-desktop"),
            base.config_dir().join("zapret2-desktop"),
            base.cache_dir().join("zapret2-desktop"),
            PathBuf::from("/run/zapret2-desktop"),
        );

        #[cfg(target_os = "windows")]
        let (data, config_dir, cache, runtime) = (
            base.data_local_dir().join("zapret2-desktop"),
            base.config_dir().join("zapret2-desktop"),
            base.data_local_dir().join("zapret2-desktop").join("cache"),
            base.data_local_dir()
                .join("zapret2-desktop")
                .join("runtime"),
        );

        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        let (data, config_dir, cache, runtime) = (
            base.data_dir().join("zapret2-desktop"),
            base.config_dir().join("zapret2-desktop"),
            base.cache_dir().join("zapret2-desktop"),
            base.data_dir().join("zapret2-desktop").join("runtime"),
        );

        let data = env_path("Z2_DATA_DIR").unwrap_or(data);
        let config_dir = env_path("Z2_CONFIG_DIR").unwrap_or(config_dir);
        let cache = env_path("Z2_CACHE_DIR").unwrap_or(cache);
        let runtime = env_path("Z2_RUNTIME_DIR").unwrap_or(runtime);

        let mut paths = Self {
            logs: data.join("logs"),
            strategies: data.join("strategies"),
            resources: discover_resources(),
            data,
            config_dir,
            cache,
            runtime,
        };
        paths.ensure_dirs()?;
        Ok(paths)
    }

    /// Paths suitable for a root daemon: same data/resources, system runtime.
    pub fn discover_system() -> Result<Self> {
        let mut paths = Self::discover()?;
        if cfg!(unix) {
            paths.runtime = env_path("Z2_RUNTIME_DIR").unwrap_or_else(|| {
                if cfg!(target_os = "macos") {
                    PathBuf::from("/var/run/zapret2-desktop")
                } else {
                    PathBuf::from("/run/zapret2-desktop")
                }
            });
        }
        paths.ensure_dirs()?;
        Ok(paths)
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn active_profile_file(&self) -> PathBuf {
        self.data.join("active-profile.json")
    }

    pub fn update_cache_dir(&self) -> PathBuf {
        self.cache.join("releases")
    }

    pub fn socket_path(&self) -> PathBuf {
        #[cfg(unix)]
        {
            self.runtime.join("daemon.sock")
        }
        #[cfg(windows)]
        {
            PathBuf::from(r"\\.\pipe\zapret2-desktop")
        }
        #[cfg(not(any(unix, windows)))]
        {
            self.runtime.join("daemon.port")
        }
    }

    pub fn log_file(&self) -> PathBuf {
        self.logs.join("daemon.log")
    }

    pub fn ensure_dirs(&mut self) -> Result<()> {
        for dir in [
            &self.data,
            &self.config_dir,
            &self.cache,
            &self.logs,
            &self.strategies,
            &self.update_cache_dir(),
        ] {
            fs::create_dir_all(dir)?;
        }
        // The system runtime directory is created by the installer/root daemon.
        // A user-level daemon must be able to create its own fallback.
        if let Err(err) = fs::create_dir_all(&self.runtime) {
            if self.runtime.starts_with("/") && !is_writable_parent(&self.runtime) {
                // Not fatal for the GUI. The daemon reports the real problem.
                let _ = err;
            } else {
                return Err(err.into());
            }
        }
        Ok(())
    }
}

fn is_writable_parent(path: &Path) -> bool {
    // `create_dir_all` on /var/run as a normal user fails. We only need to know
    // whether a fallback is safe, so check the parent of the runtime dir.
    path.parent()
        .map(|parent| {
            let probe = parent.join(format!(".z2-write-test-{}", std::process::id()));
            match fs::write(&probe, b"") {
                Ok(()) => {
                    let _ = fs::remove_file(&probe);
                    true
                }
                Err(_) => false,
            }
        })
        .unwrap_or(false)
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Locate the bundled resources. Tauri can override this with
/// `Z2_RESOURCE_DIR`; in development we fall back to the workspace directory.
fn discover_resources() -> PathBuf {
    if let Some(path) = env_path("Z2_RESOURCE_DIR") {
        return path;
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut candidates = Vec::new();
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources"));
            candidates.push(dir.join("../Resources/resources"));
            candidates.push(dir.join("../Resources"));
        }
        for candidate in candidates {
            if candidate.join("engines").exists() || candidate.join("lua").exists() {
                return candidate;
            }
        }
    }

    // Development: crates/z2-core -> ../../resources
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    if dev.exists() {
        return dev;
    }

    PathBuf::from("resources")
}

/// A writable per-user runtime directory for development and unprivileged
/// daemon runs (no PF/nftables, used only for UI/IPC tests).
pub fn user_runtime_dir(data: &Path) -> PathBuf {
    data.join("runtime")
}

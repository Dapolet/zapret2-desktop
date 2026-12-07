//! OS integration: engine arguments, firewall rules, elevation and the
//! privileged helper installation.

use std::path::{Path, PathBuf};
use std::process::Command;

use z2_core::config::AppConfig;
use z2_core::ipc::{CheckStatus, DoctorCheck};
use z2_core::profile::{CaptureSpec, EngineKind, Profile};
use z2_core::{Error, Paths, Result};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::LinuxPlatform;
#[cfg(target_os = "macos")]
pub use macos::MacPlatform;
#[cfg(windows)]
pub use windows::WindowsPlatform;

/// Everything the daemon needs to launch one engine instance.
#[derive(Clone, Debug)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub workdir: Option<PathBuf>,
    pub capture: CaptureSpec,
    /// Local listen port for proxy engines (tpws).
    pub listen_port: Option<u16>,
    pub engine: EngineKind,
    pub description: String,
}

pub trait Platform: Send + Sync {
    fn name(&self) -> &'static str;
    fn engine_kind(&self) -> EngineKind;

    /// Resolve the bundled engine binary for this platform.
    fn engine_binary(&self, paths: &Paths) -> Result<PathBuf>;

    /// Build the argument vector and decide which packets must be captured.
    fn prepare(&self, profile: &Profile, paths: &Paths, config: &AppConfig) -> Result<LaunchPlan>;

    /// Install the platform firewall rules (PF anchor, nftables table, or
    /// nothing on Windows where WinDivert is configured by the engine).
    fn apply(&self, plan: &LaunchPlan, paths: &Paths) -> Result<()>;

    /// Remove the firewall rules. Must be idempotent and safe to call when
    /// nothing is running.
    fn cleanup(&self, paths: &Paths) -> Result<()>;

    fn is_elevated(&self) -> bool;

    /// Optional startup repair for platform state left behind by an older
    /// version (for example a misplaced PF anchor declaration).
    fn repair(&self, _paths: &Paths) -> Result<()> {
        Ok(())
    }

    fn install_service(&self, daemon_exe: &Path, paths: &Paths) -> Result<()>;
    fn uninstall_service(&self, paths: &Paths) -> Result<()>;

    fn doctor_checks(&self, paths: &Paths, config: &AppConfig) -> Vec<DoctorCheck>;
}

pub fn current() -> Box<dyn Platform> {
    #[cfg(target_os = "macos")]
    {
        Box::new(MacPlatform)
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(LinuxPlatform)
    }
    #[cfg(windows)]
    {
        Box::new(WindowsPlatform)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        Box::new(UnsupportedPlatform)
    }
}

/// Compile-time fallback for platforms we do not target.
pub struct UnsupportedPlatform;

impl Platform for UnsupportedPlatform {
    fn name(&self) -> &'static str {
        "unsupported"
    }
    fn engine_kind(&self) -> EngineKind {
        EngineKind::current()
    }
    fn engine_binary(&self, _paths: &Paths) -> Result<PathBuf> {
        Err(Error::unsupported("no engine for this operating system"))
    }
    fn prepare(
        &self,
        _profile: &Profile,
        _paths: &Paths,
        _config: &AppConfig,
    ) -> Result<LaunchPlan> {
        Err(Error::unsupported("no engine for this operating system"))
    }
    fn apply(&self, _plan: &LaunchPlan, _paths: &Paths) -> Result<()> {
        Err(Error::unsupported("no firewall backend"))
    }
    fn cleanup(&self, _paths: &Paths) -> Result<()> {
        Ok(())
    }
    fn is_elevated(&self) -> bool {
        false
    }
    fn install_service(&self, _daemon_exe: &Path, _paths: &Paths) -> Result<()> {
        Err(Error::unsupported("no service manager"))
    }
    fn uninstall_service(&self, _paths: &Paths) -> Result<()> {
        Err(Error::unsupported("no service manager"))
    }
    fn doctor_checks(&self, _paths: &Paths, _config: &AppConfig) -> Vec<DoctorCheck> {
        vec![]
    }
}

/// Platform-neutral checks shared by every backend.
pub fn common_doctor_checks(platform: &dyn Platform, paths: &Paths) -> Vec<DoctorCheck> {
    let mut checks = Vec::new();

    checks.push(if platform.is_elevated() {
        DoctorCheck {
            id: "elevation".into(),
            title: "Administrator / root access".into(),
            status: CheckStatus::Pass,
            detail: "The daemon is running with the privileges the engine needs.".into(),
            fix_hint: None,
        }
    } else {
        DoctorCheck {
            id: "elevation".into(),
            title: "Administrator / root access".into(),
            status: CheckStatus::Fail,
            detail: "The daemon is not elevated. The engine cannot intercept traffic.".into(),
            fix_hint: Some(
                "Install and start the privileged helper from Settings, or run the daemon as root."
                    .into(),
            ),
        }
    });

    match platform.engine_binary(paths) {
        Ok(binary) => {
            checks.push(DoctorCheck {
                id: "engine-binary".into(),
                title: format!("{} engine", platform.engine_kind().label()),
                status: CheckStatus::Pass,
                detail: format!("Found {}", binary.display()),
                fix_hint: None,
            });
            checks.push(engine_version_check(&binary));
        }
        Err(err) => checks.push(DoctorCheck {
            id: "engine-binary".into(),
            title: format!("{} engine", platform.engine_kind().label()),
            status: CheckStatus::Fail,
            detail: err.to_string(),
            fix_hint: Some(
                "Reinstall the app or run the resource fetcher; the engine binary is missing."
                    .into(),
            ),
        }),
    }

    checks.extend(platform.doctor_checks(paths, &AppConfig::default()));
    checks
}

fn engine_version_check(binary: &Path) -> DoctorCheck {
    let output = Command::new(binary).arg("--version").output();
    match output {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let first = stdout.lines().next().unwrap_or("unknown").trim();
            DoctorCheck {
                id: "engine-version".into(),
                title: "Engine responds".into(),
                status: CheckStatus::Pass,
                detail: first.to_string(),
                fix_hint: None,
            }
        }
        Ok(output) => DoctorCheck {
            id: "engine-version".into(),
            title: "Engine responds".into(),
            status: CheckStatus::Warn,
            detail: format!(
                "`--version` exited with {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
            fix_hint: None,
        },
        Err(err) => DoctorCheck {
            id: "engine-version".into(),
            title: "Engine responds".into(),
            status: CheckStatus::Fail,
            detail: err.to_string(),
            fix_hint: Some("The engine file may be missing execute permission.".into()),
        },
    }
}

/// Find a process name with `pgrep -fl` (Unix) or `tasklist` (Windows).
pub fn find_conflicting_processes() -> Vec<String> {
    #[cfg(unix)]
    {
        let output = Command::new("pgrep")
            .args(["-fl", "goodbyedpi|zapret|winws|nfqws|tpws|byedpi|ciadpi"])
            .output();
        let Ok(output) = output else {
            return Vec::new();
        };
        let own = std::process::id();
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter(|line| {
                let lower = line.to_ascii_lowercase();
                !lower.contains("zapret2-desktop")
                    && !lower.contains("z2-daemon")
                    && !lower.contains("pgrep")
            })
            .filter(|line| {
                line.split_whitespace()
                    .next()
                    .and_then(|pid| pid.parse::<u32>().ok())
                    != Some(own)
            })
            .map(str::to_string)
            .collect()
    }
    #[cfg(windows)]
    {
        let output = Command::new("tasklist")
            .args(["/FO", "CSV", "/NH"])
            .output();
        let Ok(output) = output else {
            return Vec::new();
        };
        let needle = ["goodbyedpi", "zapret", "winws", "byedpi"];
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| {
                let lower = line.to_ascii_lowercase();
                needle.iter().any(|n| lower.contains(*n))
            })
            .map(str::to_string)
            .collect()
    }
}

#[cfg(unix)]
pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(unix))]
pub fn is_root() -> bool {
    false
}

/// Recursively copy a resource tree. Symlinks are rejected so an installer
/// cannot be tricked into following one outside the source tree.
pub fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    if src == dst {
        return Ok(());
    }
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if file_type.is_symlink() {
            return Err(Error::Other(format!(
                "refusing to copy symbolic link {}",
                entry.path().display()
            )));
        }
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

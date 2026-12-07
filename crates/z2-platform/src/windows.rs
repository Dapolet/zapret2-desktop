use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use z2_core::config::AppConfig;
use z2_core::ipc::{CheckStatus, DoctorCheck};
use z2_core::profile::{resolve_profile_args, resolve_resource_paths, EngineKind, Profile};
use z2_core::{Error, Paths, Result};

use crate::{LaunchPlan, Platform};

const TASK_NAME: &str = "zapret2-desktop";

#[derive(Default)]
pub struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn name(&self) -> &'static str {
        "Windows"
    }

    fn engine_kind(&self) -> EngineKind {
        EngineKind::Winws2
    }

    fn engine_binary(&self, paths: &Paths) -> Result<PathBuf> {
        for candidate in [
            paths.resources.join("engines/windows-x86_64/winws2.exe"),
            paths.resources.join("engines/windows-x86/winws2.exe"),
            paths.resources.join("engines/winws2.exe"),
            paths.data.join("bin/winws2.exe"),
        ] {
            if candidate.is_file() {
                return Ok(candidate.canonicalize().unwrap_or(candidate));
            }
        }
        Err(Error::unsupported(
            "winws2.exe is missing. Run `scripts/fetch_engines.ps1` or reinstall the app.",
        ))
    }

    fn prepare(&self, profile: &Profile, paths: &Paths, _config: &AppConfig) -> Result<LaunchPlan> {
        profile.validate()?;
        if profile.engine != EngineKind::Winws2 {
            return Err(Error::unsupported(
                "this profile is not a winws2 profile and cannot run on Windows",
            ));
        }
        let program = self.engine_binary(paths)?;
        let engine_dir = program
            .parent()
            .ok_or_else(|| Error::Other("engine path has no parent".into()))?
            .to_path_buf();

        let mut args = resolve_profile_args(&profile.args, &paths.resources);
        if !args.iter().any(|arg| arg.starts_with("--wf-tcp-out=")) {
            let tcp = profile.capture.tcp_ports_csv();
            if !tcp.is_empty() {
                args.push(format!("--wf-tcp-out={tcp}"));
            }
        }
        if !args.iter().any(|arg| arg.starts_with("--wf-udp-out=")) {
            let udp = profile.capture.udp_ports_csv();
            if !udp.is_empty() {
                args.push(format!("--wf-udp-out={udp}"));
            }
        }
        for hostlist in resolve_resource_paths(&profile.hostlists, &paths.resources) {
            args.push(format!("--hostlist={hostlist}"));
        }
        for exclusion in resolve_resource_paths(&profile.exclusions, &paths.resources) {
            args.push(format!("--hostlist-exclude={exclusion}"));
        }
        for ipset in resolve_resource_paths(&profile.ipsets, &paths.resources) {
            args.push(format!("--ipset={ipset}"));
        }

        let mut env = Vec::new();
        if let Some(path) = std::env::var_os("PATH") {
            let mut paths_vec: Vec<PathBuf> = std::env::split_paths(&path).collect();
            paths_vec.insert(0, engine_dir.clone());
            if let Ok(joined) = std::env::join_paths(paths_vec) {
                env.push(("PATH".to_string(), joined.to_string_lossy().into_owned()));
            }
        }

        Ok(LaunchPlan {
            program,
            args,
            env,
            workdir: Some(engine_dir),
            capture: profile.capture.clone(),
            listen_port: None,
            engine: EngineKind::Winws2,
            description: profile.name.clone(),
        })
    }

    fn apply(&self, plan: &LaunchPlan, _paths: &Paths) -> Result<()> {
        if !self.is_elevated() {
            return Err(Error::permission(
                "WinDivert requires Administrator. Install and start the privileged helper.",
            ));
        }
        let dir = plan
            .program
            .parent()
            .ok_or_else(|| Error::Other("engine path has no parent".into()))?;
        for required in ["WinDivert.dll", "WinDivert64.sys", "cygwin1.dll"] {
            if !dir.join(required).exists() {
                return Err(Error::Other(format!(
                    "{} is missing next to winws2.exe",
                    required
                )));
            }
        }
        Ok(())
    }

    fn cleanup(&self, _paths: &Paths) -> Result<()> {
        Ok(())
    }

    fn is_elevated(&self) -> bool {
        // `net session` only succeeds for an elevated token, but it depends on
        // the Server service. SYSTEM (the scheduled-task identity) is always
        // privileged, so recognise it explicitly as a fallback.
        let net_session = Command::new("net")
            .arg("session")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if net_session {
            return true;
        }
        Command::new("whoami")
            .output()
            .map(|output| {
                let name = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
                name.contains("nt authority\\system")
                    || name.contains("nt authority\\local service")
                    || name.contains("nt authority\\network service")
            })
            .unwrap_or(false)
    }

    fn install_service(&self, daemon_exe: &Path, paths: &Paths) -> Result<()> {
        if !self.is_elevated() {
            return Err(Error::permission(
                "installing the scheduled task requires Administrator",
            ));
        }
        let program_data = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .ok_or_else(|| Error::Other("ProgramData is not set".into()))?;
        let dir = program_data.join("zapret2-desktop");
        fs::create_dir_all(&dir)?;
        let installed = dir.join("z2-daemon.exe");
        fs::copy(daemon_exe, &installed)?;
        crate::copy_dir_all(&paths.resources, &dir.join("resources"))?;

        let tr = format!(
            "\"{}\" --foreground --socket \\\\.\\pipe\\zapret2-desktop",
            installed.display()
        );
        let status = Command::new("schtasks")
            .args([
                "/Create", "/TN", TASK_NAME, "/TR", &tr, "/SC", "ONSTART", "/RU", "SYSTEM", "/RL",
                "HIGHEST", "/F",
            ])
            .status()?;
        if !status.success() {
            return Err(Error::Other("schtasks /Create failed".into()));
        }
        let _ = Command::new("schtasks")
            .args(["/Run", "/TN", TASK_NAME])
            .status();
        Ok(())
    }

    fn uninstall_service(&self, _paths: &Paths) -> Result<()> {
        if !self.is_elevated() {
            return Err(Error::permission(
                "removing the scheduled task requires Administrator",
            ));
        }
        let _ = Command::new("schtasks")
            .args(["/End", "/TN", TASK_NAME])
            .status();
        let status = Command::new("schtasks")
            .args(["/Delete", "/TN", TASK_NAME, "/F"])
            .status()?;
        if !status.success() {
            return Err(Error::Other("schtasks /Delete failed".into()));
        }
        if let Some(program_data) = std::env::var_os("ProgramData") {
            let _ = fs::remove_dir_all(PathBuf::from(program_data).join("zapret2-desktop"));
        }
        Ok(())
    }

    fn doctor_checks(&self, paths: &Paths, _config: &AppConfig) -> Vec<DoctorCheck> {
        let mut checks = Vec::new();
        checks.push(DoctorCheck {
            id: "elevation".into(),
            title: "Administrator".into(),
            status: if self.is_elevated() {
                CheckStatus::Pass
            } else {
                CheckStatus::Fail
            },
            detail: "WinDivert needs an elevated process.".into(),
            fix_hint: Some("Install and start the privileged helper from Settings.".into()),
        });
        match self.engine_binary(paths) {
            Ok(binary) => {
                let dir = binary.parent().unwrap_or(Path::new("."));
                let missing: Vec<_> = ["WinDivert.dll", "WinDivert64.sys", "cygwin1.dll"]
                    .into_iter()
                    .filter(|file| !dir.join(file).exists())
                    .collect();
                checks.push(DoctorCheck {
                    id: "windivert".into(),
                    title: "WinDivert driver files".into(),
                    status: if missing.is_empty() {
                        CheckStatus::Pass
                    } else {
                        CheckStatus::Fail
                    },
                    detail: if missing.is_empty() {
                        "WinDivert.dll, WinDivert64.sys and cygwin1.dll are present.".into()
                    } else {
                        format!("Missing: {}", missing.join(", "))
                    },
                    fix_hint: Some("Reinstall the app or run scripts/fetch_engines.ps1.".into()),
                });
            }
            Err(err) => checks.push(DoctorCheck {
                id: "windivert".into(),
                title: "WinDivert driver files".into(),
                status: CheckStatus::Fail,
                detail: err.to_string(),
                fix_hint: None,
            }),
        }
        let conflicts = crate::find_conflicting_processes();
        checks.push(DoctorCheck {
            id: "conflicts".into(),
            title: "Conflicting bypass tools".into(),
            status: if conflicts.is_empty() {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            },
            detail: if conflicts.is_empty() {
                "No other bypass engine processes found.".into()
            } else {
                conflicts.join("\n")
            },
            fix_hint: Some("Stop the other tool before starting zapret2-desktop.".into()),
        });
        checks
    }
}

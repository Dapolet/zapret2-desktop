use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use z2_core::config::AppConfig;
use z2_core::ipc::{CheckStatus, DoctorCheck};
use z2_core::profile::{resolve_profile_args, resolve_resource_paths, EngineKind, Profile};
use z2_core::{Error, Paths, Result};

use crate::{is_root, LaunchPlan, Platform};

const SERVICE_NAME: &str = "zapret2-desktop.service";
const SERVICE_PATH: &str = "/etc/systemd/system/zapret2-desktop.service";
const INSTALL_DIR: &str = "/usr/local/lib/zapret2-desktop";
const QUEUE_NUM: u16 = 200;

#[derive(Default)]
pub struct LinuxPlatform;

impl Platform for LinuxPlatform {
    fn name(&self) -> &'static str {
        "Linux"
    }

    fn engine_kind(&self) -> EngineKind {
        EngineKind::Nfqws2
    }

    fn engine_binary(&self, paths: &Paths) -> Result<PathBuf> {
        let arch = match std::env::consts::ARCH {
            "x86_64" => "linux-x86_64",
            "aarch64" => "linux-arm64",
            "arm" => "linux-arm",
            other => other,
        };
        for candidate in [
            paths.resources.join(format!("engines/{arch}/nfqws2")),
            paths.resources.join("engines/nfqws2"),
            paths.data.join("bin/nfqws2"),
        ] {
            if candidate.is_file() {
                return Ok(candidate.canonicalize().unwrap_or(candidate));
            }
        }
        Err(Error::unsupported(
            "nfqws2 is missing. Run `scripts/fetch_engines.sh` or reinstall the app.",
        ))
    }

    fn prepare(&self, profile: &Profile, paths: &Paths, _config: &AppConfig) -> Result<LaunchPlan> {
        profile.validate()?;
        if !matches!(profile.engine, EngineKind::Nfqws2 | EngineKind::Winws2) {
            return Err(Error::unsupported(
                "this profile is for the macOS tpws engine and cannot run on Linux",
            ));
        }

        let program = self.engine_binary(paths)?;
        let mut args = translate_args(&resolve_profile_args(&profile.args, &paths.resources));
        if !args.iter().any(|arg| arg.starts_with("--qnum=")) {
            args.insert(0, format!("--qnum={QUEUE_NUM}"));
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

        Ok(LaunchPlan {
            program,
            args,
            env: Vec::new(),
            workdir: Some(paths.resources.clone()),
            capture: profile.capture.clone(),
            listen_port: None,
            engine: EngineKind::Nfqws2,
            description: profile.name.clone(),
        })
    }

    fn apply(&self, plan: &LaunchPlan, _paths: &Paths) -> Result<()> {
        if !is_root() {
            return Err(Error::permission(
                "installing nftables rules requires root. Install and start the privileged helper.",
            ));
        }
        if !command_exists("nft") {
            return Err(Error::unsupported(
                "the `nft` binary is required (package nftables)",
            ));
        }

        let tcp = plan.capture.tcp_ports_csv();
        let udp = plan.capture.udp_ports_csv();
        let mut script = String::from(
            "table inet z2_desktop {\n  chain output {\n    type filter hook output priority 0; policy accept;\n    meta skuid 0 accept\n",
        );
        if !tcp.is_empty() {
            script.push_str(&format!(
                "    tcp dport {{ {tcp} }} queue num {QUEUE_NUM} bypass\n"
            ));
        }
        if !udp.is_empty() {
            script.push_str(&format!(
                "    udp dport {{ {udp} }} queue num {QUEUE_NUM} bypass\n"
            ));
        }
        script.push_str("  }\n}\n");

        // Replace our table atomically from nft's point of view.
        Command::new("nft")
            .args(["delete", "table", "inet", "z2_desktop"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok();
        nft_apply(&script)
    }

    fn cleanup(&self, _paths: &Paths) -> Result<()> {
        if !is_root() {
            return Ok(());
        }
        let _ = Command::new("nft")
            .args(["delete", "table", "inet", "z2_desktop"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        Ok(())
    }

    fn is_elevated(&self) -> bool {
        is_root()
    }

    fn install_service(&self, daemon_exe: &Path, paths: &Paths) -> Result<()> {
        if !is_root() {
            return Err(Error::permission(
                "installing the systemd unit requires root (use the app's Install button)",
            ));
        }
        fs::create_dir_all(INSTALL_DIR)?;
        let installed = Path::new(INSTALL_DIR).join("z2-daemon");
        fs::copy(daemon_exe, &installed)?;
        crate::copy_dir_all(&paths.resources, &Path::new(INSTALL_DIR).join("resources"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&installed, fs::Permissions::from_mode(0o755))?;
        }
        let _ = Command::new("chown")
            .args(["-R", "root:root", INSTALL_DIR])
            .status();

        let unit = format!(
            "[Unit]\nDescription=zapret2-desktop privileged helper\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=simple\nExecStart={} --foreground --socket /run/zapret2-desktop/daemon.sock\nRestart=on-failure\nUser=root\n\n[Install]\nWantedBy=multi-user.target\n",
            installed.display()
        );
        fs::write(SERVICE_PATH, unit)?;
        run("systemctl", &["daemon-reload"])?;
        run("systemctl", &["enable", "--now", SERVICE_NAME])?;
        Ok(())
    }

    fn uninstall_service(&self, _paths: &Paths) -> Result<()> {
        if !is_root() {
            return Err(Error::permission(
                "removing the systemd unit requires root (use the app's Uninstall button)",
            ));
        }
        run("systemctl", &["disable", "--now", SERVICE_NAME]).ok();
        let _ = fs::remove_file(SERVICE_PATH);
        let _ = fs::remove_dir_all(INSTALL_DIR);
        run("systemctl", &["daemon-reload"]).ok();
        Ok(())
    }

    fn doctor_checks(&self, paths: &Paths, _config: &AppConfig) -> Vec<DoctorCheck> {
        let mut checks = Vec::new();
        checks.push(DoctorCheck {
            id: "nft".into(),
            title: "nftables".into(),
            status: if command_exists("nft") {
                CheckStatus::Pass
            } else {
                CheckStatus::Fail
            },
            detail: "nftables redirects the captured ports to the NFQUEUE used by nfqws2.".into(),
            fix_hint: Some("Install the `nftables` package.".into()),
        });
        checks.push(DoctorCheck {
            id: "systemd".into(),
            title: "systemd".into(),
            status: if Path::new("/run/systemd/system").exists() {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            },
            detail: "The privileged helper is installed as a systemd unit.".into(),
            fix_hint: None,
        });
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
        if self.engine_binary(paths).is_ok() {
            checks.push(DoctorCheck {
                id: "nfqws2".into(),
                title: "nfqws2 engine".into(),
                status: CheckStatus::Pass,
                detail: "Bundled static nfqws2 found.".into(),
                fix_hint: None,
            });
        } else {
            checks.push(DoctorCheck {
                id: "nfqws2".into(),
                title: "nfqws2 engine".into(),
                status: CheckStatus::Fail,
                detail: "nfqws2 is missing from resources/engines/linux-*/.".into(),
                fix_hint: Some("Run scripts/fetch_engines.sh or reinstall the app.".into()),
            });
        }
        checks
    }
}

/// Remove WinDivert-only options and keep the zapret2 desync/Lua options. This
/// is what lets imported Flowseal profiles run on Linux with nfqws2.
fn translate_args(args: &[String]) -> Vec<String> {
    args.iter()
        .filter(|arg| {
            !arg.starts_with("--wf-")
                && !arg.starts_with("--ssid-filter=")
                && !arg.starts_with("--wf-filter-lan=")
                && !arg.starts_with("--wf-filter-loopback=")
                && !arg.starts_with("--windivert")
        })
        .cloned()
        .collect()
}

fn nft_apply(script: &str) -> Result<()> {
    let mut child = Command::new("nft")
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .ok_or_else(|| Error::Other("cannot open nft stdin".into()))?
        .write_all(script.as_bytes())?;
    let output = child.wait_with_output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::Other(format!(
            "nft failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn command_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let candidate = dir.join(name);
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let output = Command::new(program).args(args).output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::Other(format!(
            "{} {} failed: {}",
            program,
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

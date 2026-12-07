use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::time::timeout;
use z2_core::config::AppConfig;
use z2_core::ipc::{CheckStatus, DoctorCheck, DoctorReport, ProbeResult, Status};
use z2_core::profile::{BypassMode, Profile};
use z2_core::{Error, Paths, Result};
use z2_platform::{common_doctor_checks, Platform};

use crate::logging::LogBuffer;

pub struct Supervisor {
    platform: Box<dyn Platform>,
    paths: Paths,
    config: AppConfig,
    logs: Arc<LogBuffer>,
    child: Option<Child>,
    profile: Option<Profile>,
    started_at: Option<Instant>,
    last_error: Option<String>,
}

impl Supervisor {
    pub fn new(
        platform: Box<dyn Platform>,
        paths: Paths,
        config: AppConfig,
        logs: Arc<LogBuffer>,
    ) -> Self {
        Self {
            platform,
            paths,
            config,
            logs,
            child: None,
            profile: None,
            started_at: None,
            last_error: None,
        }
    }

    pub fn platform(&self) -> &dyn Platform {
        self.platform.as_ref()
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub async fn start(&mut self, profile: Profile, mode: BypassMode) -> Result<()> {
        if self.child.is_some() {
            return Err(Error::Other(
                "the engine is already running; stop it first".into(),
            ));
        }
        if !self.platform.is_elevated() {
            return Err(Error::permission(
                "the daemon is not running with the privileges needed to intercept traffic",
            ));
        }

        let plan = self.platform.prepare(&profile, &self.paths, &self.config)?;
        self.logs.info(
            "supervisor",
            format!(
                "starting '{}' with {} ({} args)",
                profile.name,
                plan.program.display(),
                plan.args.len()
            ),
        );

        if let Err(err) = self.platform.apply(&plan, &self.paths) {
            self.platform.cleanup(&self.paths).ok();
            self.last_error = Some(err.to_string());
            self.logs.error("supervisor", err.to_string());
            return Err(err);
        }

        let mut command = Command::new(&plan.program);
        command
            .args(&plan.args)
            .envs(plan.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(false);
        if let Some(workdir) = &plan.workdir {
            command.current_dir(workdir);
        }
        #[cfg(unix)]
        {
            // Put the engine in its own process group so stop() can take down
            // any helper children it spawns.
            command.process_group(0);
        }

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(err) => {
                self.platform.cleanup(&self.paths).ok();
                let message = format!("cannot start '{}': {err}", plan.program.display());
                self.last_error = Some(message.clone());
                self.logs.error("supervisor", message.clone());
                return Err(Error::Other(message));
            }
        };

        let pid = child.id().unwrap_or(0);
        if let Some(stdout) = child.stdout.take() {
            let logs = self.logs.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    logs.push(level_for_line(&line), "engine", line);
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let logs = self.logs.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    logs.push(level_for_line(&line), "engine", line);
                }
            });
        }

        // A missing driver, an invalid Lua preset or a busy port exits almost
        // immediately. Surface that as a start error instead of a green UI.
        tokio::time::sleep(Duration::from_millis(900)).await;
        if let Ok(Some(status)) = child.try_wait() {
            self.platform.cleanup(&self.paths).ok();
            let message = format!("engine exited immediately with {status}");
            self.last_error = Some(message.clone());
            self.logs.error("supervisor", message.clone());
            return Err(Error::Other(message));
        }

        self.child = Some(child);
        self.profile = Some(profile);
        self.started_at = Some(Instant::now());
        self.last_error = None;
        let _ = mode;
        self.logs
            .info("supervisor", format!("engine started (pid {pid})"));
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        if let Some(mut child) = self.child.take() {
            let pid = child.id();
            self.logs.info(
                "supervisor",
                format!("stopping engine (pid {})", pid.unwrap_or(0)),
            );
            terminate(&mut child).await;
            self.platform.cleanup(&self.paths).ok();
            self.logs.info("supervisor", "engine stopped");
        } else {
            // Even with no child, leftover PF/nft rules can survive a crash.
            self.platform.cleanup(&self.paths).ok();
        }
        self.profile = None;
        self.started_at = None;
        Ok(())
    }

    pub fn status(&mut self) -> Status {
        if let Some(child) = &mut self.child {
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.child = None;
                    self.profile = None;
                    self.started_at = None;
                    self.last_error = Some(format!("engine exited with {status}"));
                }
                Ok(None) => {}
                Err(err) => {
                    self.last_error = Some(err.to_string());
                }
            }
        }

        Status {
            running: self.child.is_some(),
            profile_id: self.profile.as_ref().map(|p| p.id.clone()),
            profile_name: self.profile.as_ref().map(|p| p.name.clone()),
            engine: self.profile.as_ref().map(|p| p.engine),
            pid: self.child.as_ref().and_then(|child| child.id()),
            uptime_seconds: self
                .started_at
                .map(|started| started.elapsed().as_secs())
                .unwrap_or(0),
            started_at: self.started_at.map(|started| {
                Utc::now()
                    .checked_sub_signed(chrono::Duration::seconds(
                        started.elapsed().as_secs() as i64
                    ))
                    .unwrap_or_else(Utc::now)
                    .to_rfc3339()
            }),
            last_error: self.last_error.clone(),
            elevated: self.platform.is_elevated(),
        }
    }

    pub fn doctor(&mut self) -> DoctorReport {
        let mut checks = common_doctor_checks(self.platform.as_ref(), &self.paths);
        checks.push(DoctorCheck {
            id: "engine-running".into(),
            title: "Engine state".into(),
            status: if self.child.is_some() {
                CheckStatus::Pass
            } else {
                CheckStatus::Skip
            },
            detail: if self.child.is_some() {
                "The bypass engine is running.".into()
            } else {
                "The bypass engine is stopped.".into()
            },
            fix_hint: None,
        });
        DoctorReport {
            generated_at: Utc::now().to_rfc3339(),
            checks,
        }
    }

    pub async fn probe(&self, target: &str, timeout_ms: u64) -> ProbeResult {
        z2_core::probe::probe_url(target, timeout_ms).await
    }

    pub async fn install_service(&self) -> Result<()> {
        let exe = std::env::current_exe()?;
        self.platform.install_service(&exe, &self.paths)
    }

    pub async fn uninstall_service(&self) -> Result<()> {
        self.platform.uninstall_service(&self.paths)
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            #[cfg(unix)]
            if let Some(pid) = child.id() {
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGTERM);
                }
            }
            let _ = child.start_kill();
        }
        self.platform.cleanup(&self.paths).ok();
    }
}

async fn terminate(child: &mut Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        unsafe {
            libc::kill(-(pid as i32), libc::SIGTERM);
        }
    }
    #[cfg(windows)]
    {
        let _ = child.start_kill();
    }

    if timeout(Duration::from_secs(3), child.wait()).await.is_ok() {
        return;
    }

    #[cfg(unix)]
    if let Some(pid) = child.id() {
        unsafe {
            libc::kill(-(pid as i32), libc::SIGKILL);
        }
    }
    let _ = timeout(Duration::from_secs(2), child.wait()).await;
    let _ = child.start_kill();
}

fn level_for_line(line: &str) -> z2_core::ipc::LogLevel {
    let lower = line.to_ascii_lowercase();
    if lower.contains("error") || lower.contains("failed") || lower.contains("fatal") {
        z2_core::ipc::LogLevel::Error
    } else if lower.contains("warn") || lower.contains("warning") {
        z2_core::ipc::LogLevel::Warn
    } else {
        z2_core::ipc::LogLevel::Info
    }
}

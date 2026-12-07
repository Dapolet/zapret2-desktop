use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::profile::{BypassMode, EngineKind, Profile};

/// One JSON object per line on the daemon socket.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum Request {
    Hello {
        protocol: u32,
        client: String,
    },
    Status,
    Start {
        profile: Box<Profile>,
        mode: BypassMode,
    },
    Stop,
    Logs {
        after_seq: u64,
        limit: usize,
    },
    ClearLogs,
    Profiles,
    InstalledVersions,
    ImportStrategy {
        source_id: String,
        version: String,
        filename: String,
        bytes: Vec<u8>,
    },
    Probe {
        target: String,
        timeout_ms: u64,
    },
    Doctor,
    InstallService,
    UninstallService,
    Shutdown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Response {
    Hello {
        protocol: u32,
        daemon_version: String,
        platform: String,
        elevated: bool,
    },
    Status(Status),
    Ok {
        message: String,
    },
    Logs {
        entries: Vec<LogEntry>,
        next_seq: u64,
    },
    Profiles {
        profiles: Vec<Profile>,
    },
    Installed {
        versions: HashMap<String, String>,
    },
    Probe(ProbeResult),
    Doctor(DoctorReport),
    Error {
        code: String,
        message: String,
    },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Status {
    pub running: bool,
    pub profile_id: Option<String>,
    pub profile_name: Option<String>,
    pub engine: Option<EngineKind>,
    pub pid: Option<u32>,
    pub uptime_seconds: u64,
    pub started_at: Option<String>,
    pub last_error: Option<String>,
    pub elevated: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LogEntry {
    pub seq: u64,
    pub timestamp: String,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProbeResult {
    pub target: String,
    pub ok: bool,
    pub status: Option<u16>,
    pub latency_ms: u64,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
    Skip,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub id: String,
    pub title: String,
    pub status: CheckStatus,
    pub detail: String,
    pub fix_hint: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DoctorReport {
    pub generated_at: String,
    pub checks: Vec<DoctorCheck>,
}

impl DoctorReport {
    pub fn worst_status(&self) -> CheckStatus {
        if self.checks.iter().any(|c| c.status == CheckStatus::Fail) {
            CheckStatus::Fail
        } else if self.checks.iter().any(|c| c.status == CheckStatus::Warn) {
            CheckStatus::Warn
        } else {
            CheckStatus::Pass
        }
    }
}

/// Encode a request as a single line for the daemon.
pub fn encode<T: Serialize>(value: &T) -> crate::Result<String> {
    let mut encoded = serde_json::to_string(value)?;
    encoded.push('\n');
    Ok(encoded)
}

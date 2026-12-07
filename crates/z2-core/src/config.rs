use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::profile::BypassMode;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub schema: u32,
    pub ui: UiConfig,
    pub updates: UpdatesConfig,
    pub engine: EngineConfig,
    pub telegram: TelegramConfig,
    pub dns: DnsConfig,
    pub split: SplitConfig,
    pub diagnostics: DiagnosticsConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema: 1,
            ui: UiConfig::default(),
            updates: UpdatesConfig::default(),
            engine: EngineConfig::default(),
            telegram: TelegramConfig::default(),
            dns: DnsConfig::default(),
            split: SplitConfig::default(),
            diagnostics: DiagnosticsConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(path)?;
        let mut config: Self = toml::from_str(&text)?;
        config.normalize();
        Ok(config)
    }

    pub fn load_or_default(path: &Path) -> Self {
        Self::load(path).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text)?;
        #[cfg(windows)]
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(tmp, path)?;
        Ok(())
    }

    /// Clamp values that are user-editable and could otherwise reach a shell
    /// or an engine argument parser with invalid data.
    pub fn normalize(&mut self) {
        if !matches!(self.ui.language.as_str(), "en" | "ru" | "uk") {
            self.ui.language = "en".into();
        }
        if !matches!(self.ui.theme.as_str(), "dark" | "light" | "system") {
            self.ui.theme = "system".into();
        }
        self.updates.interval_hours = self.updates.interval_hours.clamp(1, 168);
        self.updates.sources.retain(|s| {
            !s.repo.trim().is_empty()
                && s.repo.contains('/')
                && !s.repo.chars().any(|c| c.is_whitespace())
        });
        if self.updates.sources.is_empty() {
            self.updates.sources = default_update_sources();
        }
        self.engine.game_filter_tcp =
            sanitize_port_spec(&self.engine.game_filter_tcp, "1024-65535");
        self.engine.game_filter_udp =
            sanitize_port_spec(&self.engine.game_filter_udp, "1024-65535");
        if !matches!(self.dns.mode.as_str(), "system" | "custom" | "split") {
            self.dns.mode = "system".into();
        }
        if !matches!(self.split.mode.as_str(), "off" | "include" | "exclude") {
            self.split.mode = "off".into();
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub language: String,
    pub theme: String,
    pub close_to_tray: bool,
    pub autostart: bool,
    pub notifications: bool,
    pub minimize_on_start: bool,
    pub check_updates_on_start: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: detect_language(),
            theme: "dark".into(),
            close_to_tray: true,
            autostart: false,
            notifications: true,
            minimize_on_start: false,
            check_updates_on_start: true,
        }
    }
}

fn detect_language() -> String {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(var) {
            let lower = value.to_ascii_lowercase();
            if lower.starts_with("ru") {
                return "ru".into();
            }
            if lower.starts_with("uk") {
                return "uk".into();
            }
        }
    }
    "en".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatesConfig {
    pub interval_hours: u64,
    pub notify: bool,
    pub check_on_start: bool,
    pub include_prerelease: bool,
    pub sources: Vec<UpdateSource>,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self {
            interval_hours: 6,
            notify: true,
            check_on_start: true,
            include_prerelease: false,
            sources: default_update_sources(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateSourceKind {
    /// Strategy collection (Flowseal and friends) — importable.
    Strategy,
    /// DPI engine (bol-van/zapret2) — update check only, manual install.
    Engine,
    /// Telegram bridge (tg-ws-proxy-rs) — informational.
    Bridge,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSource {
    pub id: String,
    pub label: String,
    pub repo: String,
    pub kind: UpdateSourceKind,
    pub enabled: bool,
}

impl Default for UpdateSource {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            repo: String::new(),
            kind: UpdateSourceKind::Strategy,
            enabled: true,
        }
    }
}

pub fn default_update_sources() -> Vec<UpdateSource> {
    vec![
        UpdateSource {
            id: "flowseal".into(),
            label: "Flowseal strategies".into(),
            repo: "Flowseal/zapret-discord-youtube".into(),
            kind: UpdateSourceKind::Strategy,
            enabled: true,
        },
        UpdateSource {
            id: "zapret2".into(),
            label: "bol-van/zapret2 engine".into(),
            repo: "bol-van/zapret2".into(),
            kind: UpdateSourceKind::Engine,
            enabled: true,
        },
        UpdateSource {
            id: "tg-ws-proxy".into(),
            label: "tg-ws-proxy-rs bridge".into(),
            repo: "valnesfjord/tg-ws-proxy-rs".into(),
            kind: UpdateSourceKind::Bridge,
            enabled: true,
        },
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    pub mode: BypassMode,
    pub active_profile: Option<String>,
    pub auto_tune: bool,
    pub watchdog: bool,
    pub watchdog_interval_seconds: u64,
    pub game_filter_tcp: String,
    pub game_filter_udp: String,
    pub quic_to_tcp: bool,
    pub monkey_driver: bool,
    pub debug_logs: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            mode: BypassMode::Full,
            active_profile: None,
            auto_tune: true,
            watchdog: true,
            watchdog_interval_seconds: 60,
            game_filter_tcp: "1024-65535".into(),
            game_filter_udp: "1024-65535".into(),
            quic_to_tcp: false,
            monkey_driver: false,
            debug_logs: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TelegramConfig {
    pub enabled: bool,
    pub mode: String,
    pub allow_lan: bool,
    pub secret: String,
    pub domains: Vec<String>,
    pub port: u16,
}

impl Default for TelegramConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: "auto".into(),
            allow_lan: false,
            secret: String::new(),
            domains: Vec::new(),
            port: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DnsConfig {
    pub mode: String,
    pub primary: String,
    pub secondary: String,
    pub split_blocked: String,
    pub split_other: String,
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            mode: "system".into(),
            primary: "1.1.1.1".into(),
            secondary: "1.0.0.1".into(),
            split_blocked: "1.1.1.1".into(),
            split_other: "system".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SplitConfig {
    pub mode: String,
    pub apps: Vec<String>,
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self {
            mode: "off".into(),
            apps: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagnosticsConfig {
    pub speedtest_url: String,
    pub probe_timeout_ms: u64,
}

impl Default for DiagnosticsConfig {
    fn default() -> Self {
        Self {
            speedtest_url: "https://www.youtube.com/generate_204".into(),
            probe_timeout_ms: 8000,
        }
    }
}

/// Validate `1024-65535,443` style port lists. Invalid values fall back to the
/// supplied default so a user-editable config can never reach the engine with
/// garbage.
pub fn sanitize_port_spec(raw: &str, fallback: &str) -> String {
    fn valid_port(s: &str) -> Option<u16> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<u16>().ok()
    }
    let ok = !raw.is_empty()
        && raw.len() <= 64
        && raw.split(',').all(|elem| match elem.split_once('-') {
            Some((from, to)) => match (valid_port(from), valid_port(to)) {
                (Some(f), Some(t)) => f <= t,
                _ => false,
            },
            None => valid_port(elem).is_some(),
        });
    if ok {
        raw.to_string()
    } else {
        fallback.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_spec_accepts_valid_ranges() {
        assert_eq!(
            sanitize_port_spec("80,443,1024-65535", "1"),
            "80,443,1024-65535"
        );
    }

    #[test]
    fn port_spec_rejects_inverted_and_garbage() {
        assert_eq!(sanitize_port_spec("500-400", "1024-65535"), "1024-65535");
        assert_eq!(
            sanitize_port_spec("80; rm -rf /", "1024-65535"),
            "1024-65535"
        );
        assert_eq!(sanitize_port_spec("70000", "1024-65535"), "1024-65535");
    }

    #[test]
    fn config_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let mut config = AppConfig::default();
        config.ui.language = "ru".into();
        config.engine.mode = BypassMode::Strict;
        config.save(&path).unwrap();
        let loaded = AppConfig::load(&path).unwrap();
        assert_eq!(loaded.ui.language, "ru");
        assert_eq!(loaded.engine.mode, BypassMode::Strict);
    }

    #[test]
    fn invalid_values_are_normalized() {
        let mut config = AppConfig::default();
        config.ui.language = "<script>".into();
        config.updates.interval_hours = 0;
        config.engine.mode = BypassMode::Gaming;
        config.normalize();
        assert_eq!(config.ui.language, "en");
        assert_eq!(config.updates.interval_hours, 1);
        assert_eq!(config.engine.mode, BypassMode::Gaming);
    }
}

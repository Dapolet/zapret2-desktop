use std::collections::HashMap;
use std::path::PathBuf;

use parking_lot::Mutex;
use z2_core::config::AppConfig;
use z2_core::profile::{builtin_profiles, EngineKind, Profile};
use z2_core::strategy_store::StrategyStore;
use z2_core::updates::{UpdateCheck, UpdateChecker};
use z2_core::{flowseal, Paths, Result};

use crate::daemon_client::DaemonClient;

pub struct AppState {
    pub paths: Paths,
    pub config: Mutex<AppConfig>,
    pub daemon: DaemonClient,
    pub updater: UpdateChecker,
    pub updates: Mutex<Vec<UpdateCheck>>,
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new() -> Result<Self> {
        let paths = Paths::discover()?;
        let config = AppConfig::load(&paths.config_file()).unwrap_or_default();
        let updater = UpdateChecker::new(paths.update_cache_dir())?;
        let http = reqwest::Client::builder()
            .user_agent(format!("zapret2-desktop/{}", z2_core::version()))
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|err| z2_core::Error::Network(err.to_string()))?;
        Ok(Self {
            daemon: DaemonClient::new(&paths),
            paths,
            config: Mutex::new(config),
            updater,
            updates: Mutex::new(Vec::new()),
            http,
        })
    }

    pub fn store(&self) -> StrategyStore {
        StrategyStore::new(self.paths.strategies.clone())
    }

    pub fn profiles(&self) -> (Vec<Profile>, Vec<String>) {
        let mut warnings = Vec::new();
        let mut profiles = builtin_profiles(EngineKind::current(), &self.paths.resources);

        let store = self.store();
        for bundle in store.list() {
            // Only the active version of a source should produce selectable
            // profiles; older versions remain on disk for rollback.
            let active = store
                .active(&bundle.source_id)
                .map(|active| active.version == bundle.version)
                .unwrap_or(false);
            if !active {
                continue;
            }
            match flowseal::parse_bundle(&bundle.path, &bundle.version) {
                Ok(parsed) => profiles.extend(parsed),
                Err(err) => {
                    warnings.push(format!("{} {}: {err}", bundle.source_id, bundle.version))
                }
            }
        }

        for profile in self.custom_profiles() {
            profiles.push(profile);
        }

        profiles.sort_by(|a, b| {
            b.builtin
                .cmp(&a.builtin)
                .then_with(|| a.source.label().cmp(&b.source.label()))
                .then_with(|| a.name.cmp(&b.name))
        });
        profiles.dedup_by(|a, b| a.id == b.id);
        (profiles, warnings)
    }

    pub fn find_profile(&self, id: &str) -> Option<Profile> {
        self.profiles()
            .0
            .into_iter()
            .find(|profile| profile.id == id)
    }

    pub fn custom_profiles(&self) -> Vec<Profile> {
        let path = self.custom_profiles_path();
        let Ok(text) = std::fs::read_to_string(path) else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<Profile>>(&text).unwrap_or_default()
    }

    pub fn custom_profiles_path(&self) -> PathBuf {
        self.paths.data.join("profiles.json")
    }

    pub fn installed_versions(&self) -> HashMap<String, String> {
        let mut installed = HashMap::new();
        let store = self.store();
        for bundle in store.list() {
            if let Some(active) = store.active(&bundle.source_id) {
                if active.version == bundle.version {
                    installed.insert(bundle.source_id.clone(), bundle.version);
                }
            }
        }
        for (id, file) in [
            ("zapret2", "engines/VERSION"),
            ("tg-ws-proxy", "engines/tg-ws-proxy-rs.VERSION"),
        ] {
            if let Ok(version) = std::fs::read_to_string(self.paths.resources.join(file)) {
                let version = version.trim();
                if !version.is_empty() {
                    installed.insert(id.to_string(), version.to_string());
                }
            }
        }
        installed
    }

    pub fn save_config(&self, mut config: AppConfig) -> Result<AppConfig> {
        config.normalize();
        config.save(&self.paths.config_file())?;
        *self.config.lock() = config.clone();
        Ok(config)
    }

    pub fn helper_installed(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            std::path::Path::new("/Library/LaunchDaemons/app.zapret2.desktop.daemon.plist").exists()
        }
        #[cfg(target_os = "linux")]
        {
            std::path::Path::new("/etc/systemd/system/zapret2-desktop.service").exists()
        }
        #[cfg(windows)]
        {
            std::process::Command::new("schtasks")
                .args(["/Query", "/TN", "zapret2-desktop"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|status| status.success())
                .unwrap_or(false)
        }
    }
}

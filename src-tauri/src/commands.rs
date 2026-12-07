use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use z2_core::config::AppConfig;
use z2_core::ipc::{
    CheckStatus, DoctorCheck, DoctorReport, LogEntry, ProbeResult, Request, Response, Status,
};
use z2_core::profile::{BypassMode, Profile};
use z2_core::updates::UpdateCheck;

use crate::daemon_client::find_daemon_binary;
use crate::state::AppState;

#[derive(Serialize)]
pub struct HelperInfo {
    pub installed: bool,
    pub elevated: bool,
    pub socket: String,
    pub daemon_version: Option<String>,
    pub platform: String,
}

#[derive(Serialize)]
pub struct Bootstrap {
    pub config: AppConfig,
    pub profiles: Vec<Profile>,
    pub warnings: Vec<String>,
    pub status: Status,
    pub updates: Vec<UpdateCheck>,
    pub helper: HelperInfo,
    pub platform: String,
    pub version: String,
}

#[derive(Serialize)]
pub struct ProfilesResponse {
    pub profiles: Vec<Profile>,
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
pub struct LogsPage {
    pub entries: Vec<LogEntry>,
    pub next_seq: u64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct TelegramConfigDto {
    pub enabled: bool,
    pub mode: String,
    pub allow_lan: bool,
    pub secret: String,
    pub domains: Vec<String>,
    pub port: u16,
}

#[tauri::command]
pub async fn get_bootstrap(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Bootstrap, String> {
    let (profiles, warnings) = match state.daemon.request(&Request::Profiles).await {
        Ok(Response::Profiles { profiles }) => (profiles, Vec::new()),
        _ => state.profiles(),
    };
    let (status, daemon_version) = match state.daemon.request(&Request::Status).await {
        Ok(Response::Status(status)) => {
            let version = match state
                .daemon
                .request(&Request::Hello {
                    protocol: z2_core::PROTOCOL_VERSION,
                    client: format!("zapret2-desktop/{}", z2_core::version()),
                })
                .await
            {
                Ok(Response::Hello { daemon_version, .. }) => Some(daemon_version),
                _ => None,
            };
            (status, version)
        }
        Ok(_) => (
            Status {
                last_error: Some("unexpected daemon response".into()),
                ..Status::default()
            },
            None,
        ),
        Err(err) => (
            Status {
                last_error: Some(err),
                ..Status::default()
            },
            None,
        ),
    };

    let helper = HelperInfo {
        installed: state.helper_installed(),
        elevated: status.elevated,
        socket: state.daemon.active_socket().display().to_string(),
        daemon_version,
        platform: platform_label(),
    };

    let _ = app.emit("bootstrap-loaded", ());
    Ok(Bootstrap {
        config: state.config.lock().clone(),
        profiles,
        warnings,
        status,
        updates: state.updates.lock().clone(),
        helper,
        platform: platform_label(),
        version: z2_core::version().to_string(),
    })
}

#[tauri::command]
pub async fn get_profiles(state: State<'_, AppState>) -> Result<ProfilesResponse, String> {
    match state.daemon.request(&Request::Profiles).await {
        Ok(Response::Profiles { profiles }) => Ok(ProfilesResponse {
            profiles,
            warnings: Vec::new(),
        }),
        _ => {
            let (profiles, warnings) = state.profiles();
            Ok(ProfilesResponse { profiles, warnings })
        }
    }
}

#[tauri::command]
pub async fn get_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    Ok(state.config.lock().clone())
}

#[tauri::command]
pub async fn save_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let saved = state.save_config(config).map_err(|err| err.to_string())?;
    let _ = app.emit("config-changed", &saved);
    Ok(saved)
}

#[tauri::command]
pub async fn start_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    mode: BypassMode,
) -> Result<Status, String> {
    state.daemon.ensure_running().await?;
    let profile = match state.daemon.request(&Request::Profiles).await {
        Ok(Response::Profiles { profiles }) => {
            profiles.into_iter().find(|profile| profile.id == id)
        }
        _ => state.find_profile(&id),
    }
    .ok_or_else(|| format!("profile '{id}' was not found"))?;
    match state
        .daemon
        .request(&Request::Start {
            profile: Box::new(profile),
            mode,
        })
        .await?
    {
        Response::Ok { .. } => {}
        other => return Err(format!("unexpected daemon response: {other:?}")),
    }
    {
        let mut config = state.config.lock().clone();
        config.engine.active_profile = Some(id);
        config.engine.mode = mode;
        state.save_config(config).map_err(|err| err.to_string())?;
    }
    let _ = app.emit("status-changed", ());
    get_status(state).await
}

#[tauri::command]
pub async fn stop_bypass(app: AppHandle, state: State<'_, AppState>) -> Result<Status, String> {
    if state.daemon.ping().await {
        match state.daemon.request(&Request::Stop).await? {
            Response::Ok { .. } => {}
            other => return Err(format!("unexpected daemon response: {other:?}")),
        }
    }
    let _ = app.emit("status-changed", ());
    get_status(state).await
}

#[tauri::command]
pub async fn get_status(state: State<'_, AppState>) -> Result<Status, String> {
    match state.daemon.request(&Request::Status).await {
        Ok(Response::Status(status)) => Ok(status),
        Ok(_) => Err("unexpected daemon response".into()),
        Err(err) => Ok(Status {
            last_error: Some(err),
            ..Status::default()
        }),
    }
}

#[tauri::command]
pub async fn get_logs(
    state: State<'_, AppState>,
    after_seq: u64,
    limit: usize,
) -> Result<LogsPage, String> {
    match state
        .daemon
        .request(&Request::Logs { after_seq, limit })
        .await
    {
        Ok(Response::Logs { entries, next_seq }) => Ok(LogsPage { entries, next_seq }),
        Ok(_) => Err("unexpected daemon response".into()),
        Err(_) => Ok(LogsPage {
            entries: Vec::new(),
            next_seq: after_seq,
        }),
    }
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, AppState>) -> Result<(), String> {
    if state.daemon.ping().await {
        state.daemon.request(&Request::ClearLogs).await.map(|_| ())
    } else {
        Ok(())
    }
}

#[tauri::command]
pub async fn run_doctor(state: State<'_, AppState>) -> Result<DoctorReport, String> {
    match state.daemon.request(&Request::Doctor).await {
        Ok(Response::Doctor(report)) => Ok(report),
        Ok(_) => Err("unexpected daemon response".into()),
        Err(err) => Ok(DoctorReport {
            generated_at: chrono::Utc::now().to_rfc3339(),
            checks: vec![
                DoctorCheck {
                    id: "daemon".into(),
                    title: "Privileged helper".into(),
                    status: CheckStatus::Fail,
                    detail: err,
                    fix_hint: Some(
                        "Click 'Install helper' in Settings and approve the administrator prompt."
                            .into(),
                    ),
                },
                DoctorCheck {
                    id: "socket".into(),
                    title: "IPC socket".into(),
                    status: CheckStatus::Warn,
                    detail: state.daemon.active_socket().display().to_string(),
                    fix_hint: None,
                },
            ],
        }),
    }
}

#[tauri::command]
pub async fn probe(
    state: State<'_, AppState>,
    target: String,
    timeout_ms: Option<u64>,
) -> Result<ProbeResult, String> {
    let timeout = timeout_ms.unwrap_or_else(|| state.config.lock().diagnostics.probe_timeout_ms);
    if state.daemon.ping().await {
        match state
            .daemon
            .request(&Request::Probe {
                target: target.clone(),
                timeout_ms: timeout,
            })
            .await
        {
            Ok(Response::Probe(result)) => return Ok(result),
            Ok(_) => {}
            Err(_) => {}
        }
    }
    Ok(z2_core::probe::probe_url(&target, timeout).await)
}

#[tauri::command]
pub async fn check_updates(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<UpdateCheck>, String> {
    let checks = collect_updates(&state).await;
    let _ = app.emit("updates-changed", &checks);
    Ok(checks)
}

async fn collect_updates(state: &AppState) -> Vec<UpdateCheck> {
    let config = state.config.lock().updates.clone();
    let installed = match state.daemon.request(&Request::InstalledVersions).await {
        Ok(Response::Installed { versions }) => versions,
        _ => state.installed_versions(),
    };
    let checks = state.updater.check_all(&config, &installed).await;
    *state.updates.lock() = checks.clone();
    checks
}

#[tauri::command]
pub async fn import_update(
    app: AppHandle,
    state: State<'_, AppState>,
    source_id: String,
) -> Result<ProfilesResponse, String> {
    let check = {
        let cached = state.updates.lock().clone();
        cached
            .into_iter()
            .find(|check| check.source_id == source_id)
    };
    let check = match check {
        Some(check) if check.update_available => check,
        _ => {
            let checks = collect_updates(&state).await;
            checks
                .into_iter()
                .find(|check| check.source_id == source_id)
                .ok_or_else(|| format!("unknown update source '{source_id}'"))?
        }
    };
    if !matches!(check.kind, z2_core::config::UpdateSourceKind::Strategy) {
        return Err(format!(
            "{} updates are not imported automatically; open the release page instead",
            check.source_label
        ));
    }
    let asset = check
        .release
        .preferred_asset()
        .ok_or_else(|| "this release has no zip/tar.gz asset".to_string())?
        .clone();

    let response = state
        .http
        .get(&asset.download_url)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!("download failed: HTTP {}", response.status()));
    }
    if let Some(length) = response.content_length() {
        if length > 256 * 1024 * 1024 {
            return Err("release asset is larger than 256 MB".into());
        }
    }
    let bytes = response.bytes().await.map_err(|err| err.to_string())?;
    if bytes.len() > 256 * 1024 * 1024 {
        return Err("release asset is larger than 256 MB".into());
    }

    if state.daemon.ping().await {
        let response = state
            .daemon
            .request(&Request::ImportStrategy {
                source_id: source_id.clone(),
                version: check.latest_tag.clone(),
                filename: asset.name.clone(),
                bytes: bytes.to_vec(),
            })
            .await?;
        if let Response::Profiles { profiles } = response {
            let _ = app.emit("profiles-changed", ());
            return Ok(ProfilesResponse {
                profiles,
                warnings: Vec::new(),
            });
        }
        return Err("unexpected daemon response while importing the strategy".into());
    }

    state
        .store()
        .install_archive(&source_id, &check.latest_tag, &asset.name, &bytes)
        .map_err(|err| err.to_string())?;

    let (profiles, warnings) = state.profiles();
    let _ = app.emit("profiles-changed", ());
    Ok(ProfilesResponse { profiles, warnings })
}

#[tauri::command]
pub async fn install_helper(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HelperInfo, String> {
    let binary = find_daemon_binary()?;
    install_service(&binary).await?;
    for _ in 0..50 {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        if state.daemon.ping().await {
            break;
        }
    }
    let _ = app.emit("helper-changed", ());
    get_bootstrap(app, state).await.map(|boot| boot.helper)
}

#[tauri::command]
pub async fn uninstall_helper(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HelperInfo, String> {
    let binary = find_daemon_binary()?;
    uninstall_service(&binary).await?;
    let _ = app.emit("helper-changed", ());
    get_bootstrap(app, state).await.map(|boot| boot.helper)
}

#[tauri::command]
pub async fn set_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<AppConfig, String> {
    use tauri_plugin_autostart::ManagerExt;
    if enabled {
        app.autolaunch().enable().map_err(|err| err.to_string())?;
    } else {
        app.autolaunch().disable().map_err(|err| err.to_string())?;
    }
    let mut config = state.config.lock().clone();
    config.ui.autostart = enabled;
    state.save_config(config).map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn open_external(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only http(s) links can be opened".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn get_update_details(state: State<'_, AppState>) -> Result<Vec<UpdateCheck>, String> {
    Ok(state.updates.lock().clone())
}

#[tauri::command]
pub async fn save_telegram_config(
    state: State<'_, AppState>,
    telegram: TelegramConfigDto,
) -> Result<AppConfig, String> {
    let mut config = state.config.lock().clone();
    config.telegram.enabled = telegram.enabled;
    config.telegram.mode = telegram.mode;
    config.telegram.allow_lan = telegram.allow_lan;
    config.telegram.secret = telegram.secret;
    config.telegram.domains = telegram.domains;
    config.telegram.port = telegram.port;
    state.save_config(config).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn platform_info() -> HashMap<String, String> {
    let mut info = HashMap::new();
    info.insert("platform".into(), platform_label());
    info.insert("arch".into(), std::env::consts::ARCH.into());
    info.insert("version".into(), z2_core::version().into());
    info.insert(
        "engine".into(),
        z2_core::profile::EngineKind::current().label().into(),
    );
    info
}

fn platform_label() -> String {
    if cfg!(target_os = "macos") {
        "macOS".into()
    } else if cfg!(target_os = "linux") {
        "Linux".into()
    } else if cfg!(windows) {
        "Windows".into()
    } else {
        std::env::consts::OS.into()
    }
}

async fn install_service(binary: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let command = format!(
            "do shell script \"{} --install\" with administrator privileges",
            applescript_escape(&shell_quote(&binary.display().to_string()))
        );
        let status = tokio::process::Command::new("osascript")
            .args(["-e", &command])
            .status()
            .await
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("the administrator prompt was cancelled or the install failed".into())
        }
    }
    #[cfg(target_os = "linux")]
    {
        let status = tokio::process::Command::new("pkexec")
            .arg(binary)
            .arg("--install")
            .status()
            .await
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("pkexec failed or was cancelled".into())
        }
    }
    #[cfg(windows)]
    {
        let script = format!(
            "Start-Process -FilePath '{}' -ArgumentList '--install' -Verb RunAs -Wait",
            binary.display().to_string().replace('\'', "''")
        );
        let status = tokio::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .status()
            .await
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("the UAC prompt was cancelled or the install failed".into())
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = binary;
        Err("unsupported platform".into())
    }
}

async fn uninstall_service(binary: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let command = format!(
            "do shell script \"{} --uninstall\" with administrator privileges",
            applescript_escape(&shell_quote(&binary.display().to_string()))
        );
        let status = tokio::process::Command::new("osascript")
            .args(["-e", &command])
            .status()
            .await
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("the administrator prompt was cancelled or the uninstall failed".into())
        }
    }
    #[cfg(target_os = "linux")]
    {
        let status = tokio::process::Command::new("pkexec")
            .arg(binary)
            .arg("--uninstall")
            .status()
            .await
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("pkexec failed or was cancelled".into())
        }
    }
    #[cfg(windows)]
    {
        let script = format!(
            "Start-Process -FilePath '{}' -ArgumentList '--uninstall' -Verb RunAs -Wait",
            binary.display().to_string().replace('\'', "''")
        );
        let status = tokio::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .status()
            .await
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("the UAC prompt was cancelled or the uninstall failed".into())
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = binary;
        Err("unsupported platform".into())
    }
}

#[cfg(target_os = "macos")]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(target_os = "macos")]
fn applescript_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

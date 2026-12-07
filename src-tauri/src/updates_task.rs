use std::collections::HashSet;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use z2_core::ipc::{Request, Response};

use crate::state::AppState;

/// Background release watcher. It never mutates the installed strategy set;
/// it only caches release metadata, emits an event and shows a notification.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut notified: HashSet<String> = HashSet::new();
        let mut first_pass = true;
        loop {
            let state = app.state::<AppState>();
            let config = state.config.lock().updates.clone();
            if !first_pass || config.check_on_start {
                let installed = match state.daemon.request(&Request::InstalledVersions).await {
                    Ok(Response::Installed { versions }) => versions,
                    _ => state.installed_versions(),
                };
                let checks = state.updater.check_all(&config, &installed).await;
                *state.updates.lock() = checks.clone();

                if config.notify {
                    for check in &checks {
                        if !check.update_available {
                            continue;
                        }
                        let key = format!("{}@{}", check.source_id, check.latest_tag);
                        if !notified.insert(key) {
                            continue;
                        }
                        let body = format!(
                            "{} {} is available{}",
                            check.source_label,
                            check.latest_tag,
                            check
                                .current_tag
                                .as_deref()
                                .map(|current| format!(" (installed: {current})"))
                                .unwrap_or_default()
                        );
                        let _ = app
                            .notification()
                            .builder()
                            .title("zapret2 Desktop update")
                            .body(body)
                            .show();
                    }
                }
                let _ = app.emit("updates-changed", &checks);
            }
            first_pass = false;
            let hours = config.interval_hours.clamp(1, 168);
            tokio::time::sleep(Duration::from_secs(hours * 3600)).await;
        }
    });
}

mod commands;
mod daemon_client;
mod state;
mod tray;
mod updates_task;

use tauri::{Emitter, Manager};

use state::AppState;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let state = AppState::new().expect("cannot initialize application paths");
    let autostart = std::env::args().any(|arg| arg == "--autostart");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::get_profiles,
            commands::get_config,
            commands::save_config,
            commands::start_profile,
            commands::stop_bypass,
            commands::get_status,
            commands::get_logs,
            commands::clear_logs,
            commands::run_doctor,
            commands::probe,
            commands::check_updates,
            commands::import_update,
            commands::install_helper,
            commands::uninstall_helper,
            commands::set_autostart,
            commands::open_external,
            commands::get_update_details,
            commands::save_telegram_config,
            commands::platform_info,
        ])
        .setup(move |app| {
            let window = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("zapret2 Desktop")
            .inner_size(1180.0, 780.0)
            .min_inner_size(980.0, 660.0)
            .center()
            .build()?;

            let minimize = autostart || app.state::<AppState>().config.lock().ui.minimize_on_start;
            if minimize {
                let _ = window.hide();
            } else {
                let _ = window.show();
                let _ = window.set_focus();
            }

            tray::build(app)?;
            updates_task::spawn(app.handle().clone());
            let _ = app.emit("app-ready", ());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let close_to_tray = app.state::<AppState>().config.lock().ui.close_to_tray;
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    app.exit(0);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running zapret2 Desktop");
}

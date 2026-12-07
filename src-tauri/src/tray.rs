use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use z2_core::ipc::{Request, Response};

use crate::state::AppState;

pub fn build(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show zapret2 Desktop", true, None::<&str>)?;
    let start = MenuItem::with_id(app, "start", "Enable bypass", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Disable bypass", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &start, &stop, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("zapret2 Desktop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "start" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { start_from_tray(app).await });
            }
            "stop" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { stop_from_tray(app).await });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

async fn start_from_tray(app: AppHandle) {
    let state = app.state::<AppState>();
    if state.daemon.ensure_running().await.is_err() {
        return;
    }
    let id = state.config.lock().engine.active_profile.clone();
    let profile = match id {
        Some(id) => state.find_profile(&id),
        None => {
            let profiles = match state.daemon.request(&Request::Profiles).await {
                Ok(Response::Profiles { profiles }) => profiles,
                _ => state.profiles().0,
            };
            z2_core::profile::recommended_profile(&profiles).cloned()
        }
    };
    let Some(profile) = profile else {
        return;
    };
    let mode = state.config.lock().engine.mode;
    if state
        .daemon
        .request(&Request::Start {
            profile: Box::new(profile),
            mode,
        })
        .await
        .is_ok()
    {
        let _ = app.emit("status-changed", ());
    }
}

async fn stop_from_tray(app: AppHandle) {
    let state = app.state::<AppState>();
    if state.daemon.ping().await {
        let _ = state.daemon.request(&Request::Stop).await;
        let _ = app.emit("status-changed", ());
    }
}

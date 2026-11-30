//! F13: tray icon. Closing the window hides OpenBlox here when `minimize_to_tray` is on.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::queue::launcher::resolve_target;
use crate::state::AppState;
use crate::store::models::Status;

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn notify(app: &AppHandle, message: String) {
    let _ = app.emit(
        "app:error",
        serde_json::json!({ "message": message, "accountId": null }),
    );
}

/// Every account not known to be expired or banned, to the target saved in settings.
fn launch_all(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (settings, ids) = {
        let db = state.db.lock().unwrap();
        let settings = db.get_settings().unwrap_or_default();
        let ids: Vec<i64> = db
            .list_accounts()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| !matches!(a.status, Status::Expired | Status::Banned))
            .map(|a| a.id)
            .collect();
        (settings, ids)
    };
    if ids.is_empty() {
        return notify(app, "No accounts to launch".into());
    }
    match resolve_target(None, &settings) {
        Ok(target) => {
            let n = state.launcher.enqueue(&ids, target);
            tracing::info!(queued = n, "tray: launch all");
        }
        Err(e) => notify(app, format!("Launch all: {e}")),
    }
}

pub fn install(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show OpenBlox", true, None::<&str>)?;
    let launch = MenuItem::with_id(app, "launch_all", "Launch all", true, None::<&str>)?;
    let close = MenuItem::with_id(app, "close_all", "Close all Roblox", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit OpenBlox", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &PredefinedMenuItem::separator(app)?,
            &launch,
            &close,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    TrayIconBuilder::with_id("openblox")
        .icon(app.default_window_icon().cloned().expect("bundle icon"))
        .tooltip("OpenBlox")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main(app),
            "launch_all" => launch_all(app),
            "close_all" => {
                let state = app.state::<AppState>();
                state.launcher.reset_tracked();
                let killed = crate::queue::process::kill_all_roblox();
                tracing::info!(killed, "tray: close all");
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
        })
        .build(app)?;
    Ok(())
}

/// Window close → hide to tray (when enabled) instead of quitting.
pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        let to_tray = window
            .app_handle()
            .try_state::<AppState>()
            .and_then(|s| s.db.lock().unwrap().get_settings().ok())
            .is_none_or(|s| s.minimize_to_tray);
        if to_tray {
            api.prevent_close();
            let _ = window.hide();
        }
    }
}

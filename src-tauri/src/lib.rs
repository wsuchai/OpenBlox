mod accounts;
mod commands;
mod error;
mod paths;
mod roblox;
mod secret;
mod state;
mod store;
#[cfg(windows)]
mod win;

use tauri::Manager;

pub fn run() {
    let dirs = paths::AppDirs::resolve().expect("APPDATA is not set");
    let _log_guard = init_logging(&dirs);

    tauri::Builder::default()
        // Must be the first plugin: a second launch focuses the existing window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let state = state::AppState::open(&dirs)?;
            app.manage(state);
            tracing::info!("hive started, data dir {}", dirs.root.display());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::accounts::list_accounts,
            commands::accounts::add_accounts,
            commands::accounts::update_account,
            commands::accounts::remove_accounts,
            commands::accounts::check_accounts,
            commands::settings::get_settings,
            commands::settings::save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hive");
}

fn init_logging(dirs: &paths::AppDirs) -> tracing_appender::non_blocking::WorkerGuard {
    let file = tracing_appender::rolling::daily(&dirs.logs, "hive.log");
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "hive_lib=info".into()),
        )
        .init();
    guard
}

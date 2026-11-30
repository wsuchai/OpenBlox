mod accounts;
mod commands;
mod error;
mod paths;
mod queue;
mod roblox;
mod secret;
mod state;
mod store;
mod win;

use std::time::Duration;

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
            let state = state::AppState::open(&dirs, app.handle().clone())?;

            // Multi-instance is taken when the switch is on, not at launch time.
            let settings = state.db.lock().unwrap().get_settings()?;
            if settings.multi_instance {
                match commands::system::apply_multi_instance(
                    &state,
                    true,
                    &settings.singleton_names,
                ) {
                    Ok(_) => {}
                    Err(e) => tracing::warn!(error = %e, "multi-instance at startup"),
                }
            }

            // Process watcher: maps new Roblox PIDs to accounts, detects exits. Idle when nothing is tracked.
            let launcher = state.launcher.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let l = launcher.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || l.poll()).await;
                }
            });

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
            commands::launch::launch_accounts,
            commands::launch::stop_queue,
            commands::system::close_all_roblox,
            commands::system::set_multi_instance,
            commands::system::get_multi_instance,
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
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "hive_lib=info".into()),
        )
        .init();
    guard
}

mod accounts;
mod commands;
mod error;
mod paths;
mod queue;
mod roblox;
mod secret;
mod state;
mod store;
mod tray;
mod win;

use std::time::Duration;

use tauri::Manager;

pub fn run() {
    let dirs = paths::AppDirs::resolve().expect("APPDATA is not set");
    let _log_guard = init_logging(&dirs);

    tauri::Builder::default()
        // Must be the first plugin: a second launch focuses the existing window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(move |app| {
            let state = state::AppState::open(&dirs, app.handle().clone())?;

            // Multi-instance is taken when the switch is on, not at launch time.
            let settings = state.db.lock().unwrap().get_settings()?;
            // Before multi-instance: the tray player holds the objects it needs.
            commands::system::block_roblox_tray(&settings);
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
            // Presence check for auto rejoin: is each running account still in a game?
            let presence = state.launcher.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    presence.check_presence().await;
                }
            });
            // Accounts in a game OpenBlox did not start show as running. First pass right after startup.
            let sync = state.launcher.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(3)).await;
                loop {
                    sync.sync_presence().await;
                    tokio::time::sleep(Duration::from_secs(30)).await;
                }
            });

            let launcher = state.launcher.clone();
            let db = state.db.clone();
            tauri::async_runtime::spawn(async move {
                let house = std::sync::Arc::new(std::sync::Mutex::new(
                    commands::system::Housekeeping::default(),
                ));
                loop {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let (l, db, house) = (launcher.clone(), db.clone(), house.clone());
                    let _ = tauri::async_runtime::spawn_blocking(move || {
                        l.poll();
                        let settings = db.lock().unwrap().get_settings().unwrap_or_default();
                        let running = l.running_pids();
                        let mut house = house.lock().unwrap();
                        if let Some(path) = house.learn_player(&settings, &running) {
                            let mut s = settings.clone();
                            s.last_player_path = Some(path);
                            let _ = db.lock().unwrap().save_settings(&s);
                        }
                        house.tick(&settings, &running);
                    })
                    .await;
                }
            });

            app.manage(state);
            tray::install(app)?;
            tracing::info!("openblox started, data dir {}", dirs.root.display());
            Ok(())
        })
        .on_window_event(tray::on_window_event)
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
            commands::launch::find_server,
            commands::launch::resolve_share_link,
            commands::launch::lookup_user,
            commands::system::close_all_roblox,
            commands::system::set_multi_instance,
            commands::system::get_multi_instance,
            commands::system::arrange_windows,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OpenBlox");
}

fn init_logging(dirs: &paths::AppDirs) -> tracing_appender::non_blocking::WorkerGuard {
    let file = tracing_appender::rolling::daily(&dirs.logs, "openblox.log");
    let (writer, guard) = tracing_appender::non_blocking(file);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "openblox_lib=info".into()),
        )
        .init();
    guard
}

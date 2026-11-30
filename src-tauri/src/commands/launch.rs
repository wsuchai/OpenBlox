use tauri::State;

use crate::error::{AppError, AppResult};
use crate::queue::launcher::resolve_target;
use crate::roblox::launch_uri::LaunchTarget;
use crate::state::AppState;

#[tauri::command]
pub fn launch_accounts(
    state: State<'_, AppState>,
    ids: Vec<i64>,
    target: Option<LaunchTarget>,
) -> AppResult<usize> {
    if ids.is_empty() {
        return Err(AppError::Invalid("select accounts to launch".into()));
    }
    let settings = state.db.lock().unwrap().get_settings()?;
    if settings.multi_instance && state.singleton.lock().unwrap().is_none() {
        // Whatever held the lock at startup may be gone now: try again before refusing.
        crate::commands::system::apply_multi_instance(&state, true, &settings.singleton_names)?;
        let active = state.singleton.lock().unwrap().is_some();
        if !active && ids.len() > 1 {
            return Err(AppError::Invalid(
                "multi-instance is on but Roblox or another launcher (e.g. weblauncher) holds the lock. Close them and launch again."
                    .into(),
            ));
        }
    }
    let target = resolve_target(target, &settings).map_err(AppError::Invalid)?;
    if settings.fps_cap.is_some() {
        // New versions may have installed since the cap was saved.
        crate::commands::system::apply_fps_cap(settings.fps_cap);
    }
    let queued = state.launcher.enqueue(&ids, target);
    tracing::info!(requested = ids.len(), queued, "launch_accounts");
    Ok(queued)
}

#[tauri::command]
pub fn stop_queue(state: State<'_, AppState>) {
    state.launcher.stop();
}

/// Smart Server: the best public server with room for `slots` accounts.
#[tauri::command]
pub async fn find_server(
    state: State<'_, AppState>,
    place_id: u64,
    slots: u32,
) -> AppResult<crate::roblox::Server> {
    let servers = state
        .roblox
        .public_servers(place_id)
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;
    let seen = servers.len();
    crate::roblox::servers::rank(servers, slots)
        .into_iter()
        .next()
        .ok_or_else(|| {
            AppError::Invalid(format!(
                "no public server with {slots} free slots (checked {seen})"
            ))
        })
}

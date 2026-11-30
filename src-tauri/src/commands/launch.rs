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
    if settings.multi_instance && state.singleton.lock().unwrap().is_none() && ids.len() > 1 {
        return Err(AppError::Invalid(
            "multi-instance is on but not active (Roblox was open when Hive started). Close Roblox and toggle it again."
                .into(),
        ));
    }
    let target = resolve_target(target, &settings).map_err(AppError::Invalid)?;
    let queued = state.launcher.enqueue(&ids, target);
    tracing::info!(requested = ids.len(), queued, "launch_accounts");
    Ok(queued)
}

#[tauri::command]
pub fn stop_queue(state: State<'_, AppState>) {
    state.launcher.stop();
}

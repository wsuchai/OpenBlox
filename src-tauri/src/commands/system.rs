use serde::Serialize;
use tauri::State;

use crate::error::AppResult;
use crate::queue::process;
use crate::state::AppState;
use crate::win::mutex::{self, Acquire};

#[derive(Serialize)]
pub struct Killed {
    killed: u32,
}

#[tauri::command]
pub fn close_all_roblox(state: State<'_, AppState>) -> Killed {
    state.launcher.reset_tracked();
    let killed = process::kill_all_roblox();
    tracing::info!(killed, "close_all_roblox");
    Killed { killed }
}

#[derive(Serialize)]
pub struct MultiInstance {
    ok: bool,
    roblox_running: bool,
}

/// Turning on takes Roblox's single-instance objects; it fails if a Roblox client already holds them.
/// The setting is saved either way so the choice survives a restart.
#[tauri::command]
pub fn set_multi_instance(state: State<'_, AppState>, enabled: bool) -> AppResult<MultiInstance> {
    let mut settings = state.db.lock().unwrap().get_settings()?;
    settings.multi_instance = enabled;
    state.db.lock().unwrap().save_settings(&settings)?;
    apply_multi_instance(&state, enabled, &settings.singleton_names)
}

pub fn apply_multi_instance(
    state: &AppState,
    enabled: bool,
    names: &[String],
) -> AppResult<MultiInstance> {
    let mut slot = state.singleton.lock().unwrap();
    if !enabled {
        *slot = None;
        return Ok(MultiInstance {
            ok: true,
            roblox_running: false,
        });
    }
    if slot.is_some() {
        return Ok(MultiInstance {
            ok: true,
            roblox_running: false,
        });
    }
    Ok(match mutex::acquire(names)? {
        Acquire::Held(guard) => {
            *slot = Some(guard);
            tracing::info!("multi-instance on");
            MultiInstance {
                ok: true,
                roblox_running: false,
            }
        }
        Acquire::RobloxRunning => {
            tracing::warn!("multi-instance: Roblox already running");
            MultiInstance {
                ok: false,
                roblox_running: true,
            }
        }
    })
}

#[derive(Serialize)]
pub struct MultiInstanceStatus {
    enabled: bool,
    active: bool,
}

#[tauri::command]
pub fn get_multi_instance(state: State<'_, AppState>) -> AppResult<MultiInstanceStatus> {
    let enabled = state.db.lock().unwrap().get_settings()?.multi_instance;
    Ok(MultiInstanceStatus {
        enabled,
        active: state.singleton.lock().unwrap().is_some(),
    })
}

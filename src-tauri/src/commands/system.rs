use serde::Serialize;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::queue::process;
use crate::roblox::fps;
use crate::state::AppState;
use crate::store::models::Settings;
use crate::win::mutex::{self, Acquire};
use crate::win::windows;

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

/// With `block_roblox_tray` on: closes Roblox's tray player and deletes its login entry.
/// Roblox may write the entry back, so this runs again on every housekeeping tick.
pub fn block_roblox_tray(s: &Settings) {
    if !s.block_roblox_tray {
        return;
    }
    let killed = process::kill_roblox_tray();
    if killed > 0 {
        tracing::info!(killed, "closed Roblox tray player");
    }
    match crate::win::autostart::remove_roblox_tray() {
        Ok(removed) if !removed.is_empty() => {
            tracing::info!(?removed, "removed Roblox tray login entry")
        }
        Ok(_) => {}
        Err(e) => tracing::warn!(error = %e, "removing Roblox tray login entry"),
    }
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
            tracing::warn!("multi-instance: singleton already held (Roblox or another launcher)");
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

#[derive(Serialize)]
pub struct Arranged {
    arranged: usize,
    running: usize,
}

/// F11: grid-arrange the windows of clients OpenBlox started.
#[tauri::command]
pub fn arrange_windows(state: State<'_, AppState>) -> AppResult<Arranged> {
    let s = state.db.lock().unwrap().get_settings()?;
    let pids = state.launcher.running_pids();
    let arranged = arrange_with(&s, &pids)?;
    Ok(Arranged {
        arranged,
        running: pids.len(),
    })
}

pub fn arrange_with(s: &Settings, pids: &[u32]) -> AppResult<usize> {
    let grid = windows::parse_pair(&s.windows.grid)
        .ok_or_else(|| AppError::Invalid(format!("bad grid {:?}, use e.g. 4x3", s.windows.grid)))?;
    let cell = windows::parse_pair(&s.windows.cell).ok_or_else(|| {
        AppError::Invalid(format!(
            "bad cell size {:?}, use e.g. 480x270",
            s.windows.cell
        ))
    })?;
    Ok(windows::arrange(pids, grid, cell))
}

/// F12: set (or clear) Roblox's Max Frame Rate. Returns whether the settings file was written.
pub fn apply_fps_cap(fps: Option<u32>) -> bool {
    let Some(dir) = fps::roblox_dir() else {
        return false;
    };
    match fps::write(&dir, fps) {
        Ok(file) => {
            tracing::info!(?fps, file = %file.display(), "fps cap applied");
            true
        }
        Err(e) => {
            tracing::warn!(?fps, error = %e, "fps cap not applied");
            false
        }
    }
}

/// Runs every watcher tick (blocking thread): auto-arrange when the running set changes.
#[derive(Default)]
pub struct Housekeeping {
    arranged: Vec<u32>,
    /// Player path already checked for the current set of clients.
    learned: bool,
}

impl Housekeeping {
    /// Returns a player path to remember when it differs from the stored one.
    pub fn learn_player(&mut self, s: &Settings, running: &[u32]) -> Option<String> {
        if running.is_empty() || self.learned {
            return None;
        }
        self.learned = true;
        let exe = process::roblox_exes()
            .into_iter()
            .next()?
            .display()
            .to_string();
        (s.last_player_path.as_deref() != Some(exe.as_str())).then_some(exe)
    }

    pub fn tick(&mut self, s: &Settings, running: &[u32]) {
        block_roblox_tray(s);
        if running.is_empty() {
            self.learned = false;
        }
        if s.windows.auto_arrange && !running.is_empty() && running != self.arranged.as_slice() {
            // Windows appear a few seconds after the process; retry until every client is placed.
            if let Ok(n) = arrange_with(s, running) {
                if n == running.len() {
                    self.arranged = running.to_vec();
                }
            }
        }
        if running.is_empty() {
            self.arranged.clear();
        }
    }
}

use serde::Serialize;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::queue::process;
use crate::roblox::fps;
use crate::state::AppState;
use crate::store::models::Settings;
use crate::win::mutex::{self, Acquire, SingletonGuard};
use crate::win::{memory, windows};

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

/// Whether several Roblox clients can run, and who makes it possible.
pub enum Multi {
    Off,
    /// OpenBlox holds Roblox's single-instance objects.
    Held {
        _guard: SingletonGuard,
    },
    /// Another launcher (e.g. weblauncher) holds them. Any non-Roblox holder that took them before
    /// the clients started gives the same effect, so launching is safe.
    External,
}

impl Multi {
    pub fn active(&self) -> bool {
        !matches!(self, Multi::Off)
    }
}

#[derive(Serialize)]
pub struct MultiInstance {
    pub ok: bool,
    pub roblox_running: bool,
    pub external: bool,
}

/// Turning on takes Roblox's single-instance objects, or accepts another launcher's hold on them.
/// The setting is saved either way so the choice survives a restart.
#[tauri::command]
pub fn set_multi_instance(state: State<'_, AppState>, enabled: bool) -> AppResult<MultiInstance> {
    let mut settings = state.db.lock().unwrap().get_settings()?;
    settings.multi_instance = enabled;
    state.db.lock().unwrap().save_settings(&settings)?;
    apply_multi_instance(&state, enabled, &settings.singleton_names)
}

/// What to do when the objects already exist and OpenBlox does not hold them.
/// No Roblox client open → a launcher holds them: external. Clients open → only trust it if it was
/// already external before they started; otherwise the holder may be a client itself.
pub fn classify_held_elsewhere(roblox_running: bool, was_external: bool) -> bool {
    !roblox_running || was_external
}

pub fn apply_multi_instance(
    state: &AppState,
    enabled: bool,
    names: &[String],
) -> AppResult<MultiInstance> {
    let mut slot = state.singleton.lock().unwrap();
    if !enabled {
        *slot = Multi::Off;
        return Ok(MultiInstance {
            ok: true,
            roblox_running: false,
            external: false,
        });
    }
    if matches!(*slot, Multi::Held { .. }) {
        return Ok(MultiInstance {
            ok: true,
            roblox_running: false,
            external: false,
        });
    }
    let was_external = matches!(*slot, Multi::External);
    Ok(match mutex::acquire(names)? {
        Acquire::Held(guard) => {
            *slot = Multi::Held { _guard: guard };
            tracing::info!("multi-instance on (held by OpenBlox)");
            MultiInstance {
                ok: true,
                roblox_running: false,
                external: false,
            }
        }
        Acquire::HeldElsewhere => {
            let roblox_running = !process::roblox_pids().is_empty();
            if classify_held_elsewhere(roblox_running, was_external) {
                if !was_external {
                    tracing::info!("multi-instance on (held by another launcher)");
                }
                *slot = Multi::External;
                MultiInstance {
                    ok: true,
                    roblox_running,
                    external: true,
                }
            } else {
                tracing::warn!("multi-instance: lock held while a Roblox client is open");
                *slot = Multi::Off;
                MultiInstance {
                    ok: false,
                    roblox_running,
                    external: false,
                }
            }
        }
    })
}

#[derive(Serialize)]
pub struct MultiInstanceStatus {
    enabled: bool,
    active: bool,
    external: bool,
}

#[tauri::command]
pub fn get_multi_instance(state: State<'_, AppState>) -> AppResult<MultiInstanceStatus> {
    let enabled = state.db.lock().unwrap().get_settings()?.multi_instance;
    let slot = state.singleton.lock().unwrap();
    Ok(MultiInstanceStatus {
        enabled,
        active: slot.active(),
        external: matches!(*slot, Multi::External),
    })
}

#[cfg(test)]
mod tests {
    use super::classify_held_elsewhere;

    #[test]
    fn external_holder_rules() {
        assert!(
            classify_held_elsewhere(false, false),
            "no client open: a launcher holds it"
        );
        assert!(
            classify_held_elsewhere(true, true),
            "clients started under the external hold"
        );
        assert!(
            !classify_held_elsewhere(true, false),
            "a client may be the holder"
        );
    }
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

/// F12: write (or clear) the FPS cap into every Roblox install found. Returns files written.
pub fn apply_fps_cap(fps: Option<u32>) -> usize {
    let dirs = fps::version_dirs(&process::roblox_exes());
    let n = fps::write_all(&dirs, fps);
    tracing::info!(?fps, folders = dirs.len(), written = n, "fps cap applied");
    n
}

/// Runs every watcher tick (blocking thread): auto-arrange when the running set changes, RAM trim on its interval.
pub struct Housekeeping {
    arranged: Vec<u32>,
    last_trim: std::time::Instant,
}

impl Default for Housekeeping {
    fn default() -> Self {
        Housekeeping {
            arranged: Vec::new(),
            last_trim: std::time::Instant::now(),
        }
    }
}

impl Housekeeping {
    pub fn tick(&mut self, s: &Settings, running: &[u32]) {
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
        let every = std::time::Duration::from_secs(s.ram_trim.interval_secs.max(30));
        if s.ram_trim.enabled && !running.is_empty() && self.last_trim.elapsed() >= every {
            self.last_trim = std::time::Instant::now();
            let n = memory::trim(running);
            tracing::info!(trimmed = n, "ram trim");
        }
    }
}

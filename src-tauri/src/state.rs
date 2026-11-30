use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

use crate::accounts::StatusEvent;
use crate::error::{AppError, AppResult};
use crate::paths::AppDirs;
use crate::queue::launcher::{Launcher, Os, Progress, Sink};
use crate::queue::process;
use crate::roblox::http::HttpRoblox;
use crate::roblox::{player, RobloxApi};
use crate::store::db::Db;
use crate::store::models::RunState;
use crate::win::mutex::SingletonGuard;

pub struct AppState {
    pub db: Arc<Mutex<Db>>,
    pub roblox: Arc<dyn RobloxApi>,
    pub launcher: Arc<Launcher>,
    /// Held while multi-instance is on.
    pub singleton: Mutex<Option<SingletonGuard>>,
}

impl AppState {
    pub fn open(dirs: &AppDirs, app: AppHandle) -> AppResult<Self> {
        let db = Arc::new(Mutex::new(Db::open(&dirs.db)?));
        let roblox: Arc<dyn RobloxApi> =
            Arc::new(HttpRoblox::new().map_err(|e| AppError::Http(e.to_string()))?);
        let launcher = Launcher::new(
            roblox.clone(),
            db.clone(),
            Arc::new(TauriOs {
                app: app.clone(),
                db: db.clone(),
            }),
            Arc::new(TauriSink(app)),
        );
        Ok(AppState {
            db,
            roblox,
            launcher,
            singleton: Mutex::new(None),
        })
    }
}

struct TauriOs {
    app: AppHandle,
    db: Arc<Mutex<Db>>,
}

impl Os for TauriOs {
    /// Runs RobloxPlayerBeta.exe with the URI when a player is known; otherwise lets Windows open
    /// the `roblox-player:` link (which may start a third-party launcher).
    fn open_uri(&self, uri: &str) -> Result<(), String> {
        let s = self.db.lock().unwrap().get_settings().unwrap_or_default();
        if !s.launch_via_protocol {
            let mut known = process::roblox_exes();
            known.extend(s.last_player_path.iter().map(PathBuf::from));
            let configured = s.player_path.as_deref().map(Path::new);
            if let Some(exe) = player::choose(configured, &known, &player::official_installs()) {
                tracing::info!(exe = %exe.display(), "launching player directly");
                let mut cmd = std::process::Command::new(&exe);
                if let Some(dir) = exe.parent() {
                    cmd.current_dir(dir);
                }
                return cmd
                    .arg(uri)
                    .spawn()
                    .map(drop)
                    .map_err(|e| format!("{}: {e}", exe.display()));
            }
            tracing::info!(
                "no RobloxPlayerBeta.exe found; falling back to the roblox-player: handler"
            );
        }
        self.app
            .opener()
            .open_url(uri, None::<&str>)
            .map_err(|e| e.to_string())
    }
    fn roblox_pids(&self) -> HashSet<u32> {
        process::roblox_pids()
    }
    fn kill(&self, pid: u32) -> bool {
        process::kill_roblox(pid)
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct RunStateEvent {
    id: i64,
    run_state: RunState,
    pid: Option<u32>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ErrorEvent {
    message: String,
    account_id: Option<i64>,
}

struct TauriSink(AppHandle);

impl Sink for TauriSink {
    fn run_state(&self, id: i64, run_state: RunState, pid: Option<u32>) {
        let _ = self
            .0
            .emit("account:run-state", RunStateEvent { id, run_state, pid });
    }
    fn status(&self, e: StatusEvent) {
        let _ = self.0.emit("account:status", e);
    }
    fn progress(&self, p: Progress) {
        let _ = self.0.emit("queue:progress", p);
    }
    fn error(&self, message: String, account_id: Option<i64>) {
        let _ = self.0.emit(
            "app:error",
            ErrorEvent {
                message,
                account_id,
            },
        );
    }
}

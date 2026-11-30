use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

use crate::accounts::StatusEvent;
use crate::commands::system::Multi;
use crate::error::{AppError, AppResult};
use crate::paths::AppDirs;
use crate::queue::launcher::{Launcher, Os, Progress, Sink};
use crate::queue::process;
use crate::roblox::http::HttpRoblox;
use crate::roblox::RobloxApi;
use crate::store::db::Db;
use crate::store::models::RunState;

pub struct AppState {
    pub db: Arc<Mutex<Db>>,
    pub roblox: Arc<dyn RobloxApi>,
    pub launcher: Arc<Launcher>,
    /// Multi-instance state; holds the kernel objects when OpenBlox owns them.
    pub singleton: Mutex<Multi>,
}

impl AppState {
    pub fn open(dirs: &AppDirs, app: AppHandle) -> AppResult<Self> {
        let db = Arc::new(Mutex::new(Db::open(&dirs.db)?));
        let roblox: Arc<dyn RobloxApi> =
            Arc::new(HttpRoblox::new().map_err(|e| AppError::Http(e.to_string()))?);
        let launcher = Launcher::new(
            roblox.clone(),
            db.clone(),
            Arc::new(TauriOs(app.clone())),
            Arc::new(TauriSink(app)),
        );
        Ok(AppState {
            db,
            roblox,
            launcher,
            singleton: Mutex::new(Multi::Off),
        })
    }
}

struct TauriOs(AppHandle);

impl Os for TauriOs {
    fn open_uri(&self, uri: &str) -> Result<(), String> {
        self.0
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

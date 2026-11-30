use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::{AppError, AppResult};
use crate::paths::AppDirs;
use crate::roblox::http::HttpRoblox;
use crate::roblox::RobloxApi;
use crate::store::db::Db;
use crate::store::models::RunState;

pub struct AppState {
    pub db: Arc<Mutex<Db>>,
    pub roblox: Arc<dyn RobloxApi>,
    /// Per-account run state; memory only.
    pub run_states: Mutex<HashMap<i64, RunState>>,
}

impl AppState {
    pub fn open(dirs: &AppDirs) -> AppResult<Self> {
        Ok(AppState {
            db: Arc::new(Mutex::new(Db::open(&dirs.db)?)),
            roblox: Arc::new(HttpRoblox::new().map_err(|e| AppError::Http(e.to_string()))?),
            run_states: Mutex::new(HashMap::new()),
        })
    }
}

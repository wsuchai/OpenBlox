use tauri::State;

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::models::Settings;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<Settings> {
    state.db.lock().unwrap().get_settings()
}

/// Multi-instance is owned by `set_multi_instance`; this keeps whatever it last stored.
#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, mut settings: Settings) -> AppResult<Settings> {
    settings.validate().map_err(AppError::Invalid)?;
    let db = state.db.lock().unwrap();
    settings.multi_instance = db.get_settings()?.multi_instance;
    db.save_settings(&settings)?;
    Ok(settings)
}

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::models::Settings;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<Settings> {
    state.db.lock().unwrap().get_settings()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> AppResult<Settings> {
    settings.validate().map_err(AppError::Invalid)?;
    state.db.lock().unwrap().save_settings(&settings)?;
    Ok(settings)
}

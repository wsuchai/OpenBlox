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
    let previous = {
        let db = state.db.lock().unwrap();
        let previous = db.get_settings()?;
        settings.multi_instance = previous.multi_instance;
        db.save_settings(&settings)?;
        previous
    };
    if previous.fps_cap != settings.fps_cap {
        crate::commands::system::apply_fps_cap(settings.fps_cap);
    }
    Ok(settings)
}

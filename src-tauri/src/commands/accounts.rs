use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::accounts::{self, AddResult, StatusEvent};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::db::AccountRow;
use crate::store::models::{AccountDto, RunState};

fn to_dto(r: AccountRow, run: RunState) -> AccountDto {
    AccountDto {
        id: r.id,
        user_id: r.user_id,
        username: r.username,
        display_name: r.display_name,
        alias: r.alias,
        group: r.group,
        status: r.status,
        run_state: run,
        last_checked: r.last_checked,
    }
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> AppResult<Vec<AccountDto>> {
    let rows = state.db.lock().unwrap().list_accounts()?;
    let run = state.run_states.lock().unwrap();
    Ok(rows.into_iter().map(|r| { let rs = run.get(&r.id).copied().unwrap_or_default(); to_dto(r, rs) }).collect())
}

/// `cookies` is what the user pasted; each entry may hold several lines.
#[tauri::command]
pub async fn add_accounts(
    state: State<'_, AppState>,
    cookies: Vec<String>,
    group: Option<String>,
) -> AppResult<AddResult> {
    let group = clean(group);
    let result = accounts::add(state.roblox.as_ref(), &state.db, &cookies, group.as_deref()).await;
    tracing::info!(added = result.added, updated = result.updated, failed = result.failed.len(), "add_accounts");
    Ok(result)
}

#[tauri::command]
pub fn update_account(
    state: State<'_, AppState>,
    id: i64,
    alias: Option<String>,
    group: Option<String>,
) -> AppResult<AccountDto> {
    let db = state.db.lock().unwrap();
    db.update_account(id, clean(alias).as_deref(), clean(group).as_deref())?;
    let run = state.run_states.lock().unwrap().get(&id).copied().unwrap_or_default();
    Ok(to_dto(db.account(id)?, run))
}

#[tauri::command]
pub fn remove_accounts(state: State<'_, AppState>, ids: Vec<i64>) -> AppResult<()> {
    if ids.is_empty() {
        return Err(AppError::Invalid("no accounts selected".into()));
    }
    let n = state.db.lock().unwrap().remove_accounts(&ids)?;
    let mut run = state.run_states.lock().unwrap();
    ids.iter().for_each(|id| {
        run.remove(id);
    });
    tracing::info!(removed = n, "remove_accounts");
    Ok(())
}

/// Returns at once; each result arrives as an `account:status` event.
#[tauri::command]
pub fn check_accounts(app: AppHandle, state: State<'_, AppState>, ids: Vec<i64>) -> AppResult<()> {
    let (api, db) = (state.roblox.clone(), state.db.clone());
    let emit = Arc::new(move |e: StatusEvent| {
        let _ = app.emit("account:status", e);
    });
    tauri::async_runtime::spawn(accounts::check_many(api, db, ids, emit));
    Ok(())
}

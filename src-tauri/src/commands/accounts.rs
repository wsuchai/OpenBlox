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
        groups: r.groups,
        status: r.status,
        run_state: run,
        last_checked: r.last_checked,
    }
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Trimmed, non-empty, and one entry per name ignoring case (the first spelling wins).
fn clean_groups(groups: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in groups {
        let g = g.trim();
        if !g.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(g)) {
            out.push(g.to_owned());
        }
    }
    out
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> AppResult<Vec<AccountDto>> {
    let rows = state.db.lock().unwrap().list_accounts()?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let rs = state.launcher.run_state(r.id);
            to_dto(r, rs)
        })
        .collect())
}

/// `cookies` is what the user pasted; each entry may hold several lines.
#[tauri::command]
pub async fn add_accounts(
    state: State<'_, AppState>,
    cookies: Vec<String>,
    groups: Vec<String>,
) -> AppResult<AddResult> {
    let groups = clean_groups(groups);
    let result = accounts::add(state.roblox.as_ref(), &state.db, &cookies, &groups).await;
    tracing::info!(
        added = result.added,
        updated = result.updated,
        failed = result.failed.len(),
        "add_accounts"
    );
    Ok(result)
}

#[tauri::command]
pub fn update_account(
    state: State<'_, AppState>,
    id: i64,
    alias: Option<String>,
    groups: Vec<String>,
) -> AppResult<AccountDto> {
    let db = state.db.lock().unwrap();
    db.update_account(id, clean(alias).as_deref(), &clean_groups(groups))?;
    Ok(to_dto(db.account(id)?, state.launcher.run_state(id)))
}

#[tauri::command]
pub fn remove_accounts(state: State<'_, AppState>, ids: Vec<i64>) -> AppResult<()> {
    if ids.is_empty() {
        return Err(AppError::Invalid("no accounts selected".into()));
    }
    let n = state.db.lock().unwrap().remove_accounts(&ids)?;
    ids.iter().for_each(|&id| state.launcher.forget(id));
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

#[cfg(test)]
mod tests {
    use super::clean_groups;

    #[test]
    fn groups_are_trimmed_and_deduplicated() {
        let input = ["farm", " Farm ", "", "  ", "main"]
            .map(String::from)
            .to_vec();
        assert_eq!(clean_groups(input), vec!["farm", "main"]);
    }
}

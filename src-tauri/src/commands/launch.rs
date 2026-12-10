use tauri::State;

use crate::error::{AppError, AppResult};
use crate::queue::launcher::resolve_target;
use crate::roblox::launch_uri::{self, LaunchTarget};
use crate::secret::Cookie;
use crate::state::AppState;
use crate::win::dpapi;

#[tauri::command]
pub fn launch_accounts(
    state: State<'_, AppState>,
    ids: Vec<i64>,
    target: Option<LaunchTarget>,
) -> AppResult<usize> {
    if ids.is_empty() {
        return Err(AppError::Invalid("select accounts to launch".into()));
    }
    let settings = state.db.lock().unwrap().get_settings()?;
    if settings.multi_instance && state.singleton.lock().unwrap().is_none() {
        // Whatever held the lock at startup may be gone now: try again before refusing.
        crate::commands::system::block_roblox_tray(&settings);
        crate::commands::system::apply_multi_instance(&state, true, &settings.singleton_names)?;
        let active = state.singleton.lock().unwrap().is_some();
        if !active && ids.len() > 1 {
            return Err(AppError::Invalid(
                "multi-instance is on but Roblox or another launcher (e.g. weblauncher) holds the lock. Close them and launch again."
                    .into(),
            ));
        }
    }
    let target = resolve_target(target, &settings).map_err(AppError::Invalid)?;
    if settings.fps_cap.is_some() {
        // New versions may have installed since the cap was saved.
        crate::commands::system::apply_fps_cap(settings.fps_cap);
    }
    let queued = state.launcher.enqueue(&ids, target);
    tracing::info!(requested = ids.len(), queued, "launch_accounts");
    Ok(queued)
}

#[tauri::command]
pub fn stop_queue(state: State<'_, AppState>) {
    state.launcher.stop();
}

/// Smart Server: the best public server with room for `slots` accounts.
#[tauri::command]
pub async fn find_server(
    state: State<'_, AppState>,
    place_id: u64,
    slots: u32,
) -> AppResult<crate::roblox::Server> {
    let servers = state
        .roblox
        .public_servers(place_id)
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;
    let seen = servers.len();
    crate::roblox::servers::rank(servers, slots)
        .into_iter()
        .next()
        .ok_or_else(|| {
            AppError::Invalid(format!(
                "no public server with {slots} free slots (checked {seen})"
            ))
        })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VipServer {
    pub place_id: u64,
    pub link_code: String,
}

/// A `roblox.com/share?code=…` VIP link → its place and link code, resolved as `account_id`.
#[tauri::command]
pub async fn resolve_share_link(
    state: State<'_, AppState>,
    account_id: i64,
    link: String,
) -> AppResult<VipServer> {
    let code = launch_uri::parse_share_code(&link)
        .ok_or_else(|| AppError::Invalid("not a roblox.com/share link".into()))?;
    let enc = state.db.lock().unwrap().cookie_enc(account_id)?;
    let cookie = Cookie::from_secret(dpapi::unprotect(&enc)?);
    let (place_id, link_code) = state
        .roblox
        .resolve_share_link(&cookie, &code)
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;
    Ok(VipServer {
        place_id,
        link_code,
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: i64,
    pub name: String,
    pub display_name: String,
}

/// Finds a Roblox user by ID, profile link or username, to follow into their game.
#[tauri::command]
pub async fn lookup_user(state: State<'_, AppState>, query: String) -> AppResult<UserDto> {
    let q = launch_uri::parse_user_input(&query)
        .ok_or_else(|| AppError::Invalid("enter a username, user ID or profile link".into()))?;
    let user = state
        .roblox
        .user(&q)
        .await
        .map_err(|e| AppError::Http(e.to_string()))?
        .ok_or_else(|| AppError::Invalid(format!("no Roblox user {}", query.trim())))?;
    Ok(UserDto {
        id: user.id,
        name: user.name,
        display_name: user.display_name,
    })
}

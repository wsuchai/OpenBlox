//! Account workflows, independent of Tauri so they can be tested against `MockRoblox`.

use std::sync::{Arc, Mutex};

use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::roblox::{AuthOutcome, RobloxApi};
use crate::secret::Cookie;
use crate::store::db::{Db, Upsert};
use crate::store::models::Status;
use crate::win::dpapi;

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct AddResult {
    pub added: u32,
    pub updated: u32,
    pub failed: Vec<Failed>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Failed {
    /// 1-based line number in what the user pasted.
    pub line: usize,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEvent {
    pub id: i64,
    pub status: Status,
    pub last_checked: Option<i64>,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// One cookie per line. Blank lines and `#` comments are skipped. An existing user ID gets its cookie replaced.
pub async fn add(
    api: &dyn RobloxApi,
    db: &Mutex<Db>,
    text: &[String],
    groups: &[String],
) -> AddResult {
    let mut result = AddResult::default();
    let lines = text.iter().flat_map(|chunk| chunk.lines()).enumerate();
    for (i, line) in lines {
        let Some(cookie) = Cookie::parse(line) else {
            continue;
        };
        let line = i + 1;
        match add_one(api, db, &cookie, groups).await {
            Ok(Upsert::Added) => result.added += 1,
            Ok(Upsert::Updated) => result.updated += 1,
            Err(reason) => result.failed.push(Failed { line, reason }),
        }
    }
    result
}

async fn add_one(
    api: &dyn RobloxApi,
    db: &Mutex<Db>,
    cookie: &Cookie,
    groups: &[String],
) -> Result<Upsert, String> {
    let user = match api.authenticated(cookie).await {
        Ok(AuthOutcome::Valid(u)) => u,
        Ok(AuthOutcome::Expired) => return Err("cookie expired or invalid".into()),
        Err(e) => return Err(e.to_string()),
    };
    let enc = dpapi::protect(cookie.expose()).map_err(|e| e.to_string())?;
    db.lock()
        .unwrap()
        .upsert_account(&user, &enc, groups, now())
        .map_err(|e| e.to_string())
}

/// Checks one stored account and records the result.
pub async fn check_one(api: &dyn RobloxApi, db: &Mutex<Db>, id: i64) -> AppResult<StatusEvent> {
    let enc = db.lock().unwrap().cookie_enc(id)?;
    let cookie = Cookie::from_secret(dpapi::unprotect(&enc)?);
    let checked = now();
    let status = match api.authenticated(&cookie).await {
        Ok(AuthOutcome::Valid(user)) => {
            db.lock().unwrap().refresh_profile(id, &user)?;
            Status::Valid
        }
        Ok(AuthOutcome::Expired) => Status::Expired,
        Err(e) => {
            tracing::warn!(account = id, error = %e, "status check failed");
            Status::Error
        }
    };
    db.lock().unwrap().set_status(id, status, checked)?;
    Ok(StatusEvent {
        id,
        status,
        last_checked: Some(checked),
    })
}

/// Checks accounts with at most 4 in flight, calling `emit` as each finishes.
pub async fn check_many(
    api: Arc<dyn RobloxApi>,
    db: Arc<Mutex<Db>>,
    ids: Vec<i64>,
    emit: Arc<dyn Fn(StatusEvent) + Send + Sync>,
) {
    let limit = Arc::new(tokio::sync::Semaphore::new(4));
    let mut tasks = tokio::task::JoinSet::new();
    for id in ids {
        let (api, db, emit, limit) = (api.clone(), db.clone(), emit.clone(), limit.clone());
        tasks.spawn(async move {
            let _permit = limit.acquire_owned().await;
            let event = match check_one(api.as_ref(), &db, id).await {
                Ok(e) => e,
                Err(AppError::NotFound(_)) => return,
                Err(e) => {
                    tracing::warn!(account = id, error = %e, "check failed");
                    let checked = now();
                    let _ = db.lock().unwrap().set_status(id, Status::Error, checked);
                    StatusEvent {
                        id,
                        status: Status::Error,
                        last_checked: Some(checked),
                    }
                }
            };
            emit(event);
        });
    }
    while tasks.join_next().await.is_some() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roblox::mock::MockRoblox;

    fn lines(s: &str) -> Vec<String> {
        vec![s.to_owned()]
    }

    #[tokio::test]
    async fn add_counts_added_updated_failed() {
        let api = MockRoblox::default()
            .valid("c1", 1, "one")
            .valid("c2", 2, "two")
            .expired("dead");
        let db = Mutex::new(Db::memory());

        let r = add(
            &api,
            &db,
            &lines("c1\n\n.ROBLOSECURITY=c2\ndead\n# note\nunknown"),
            &["farm".to_string()],
        )
        .await;
        assert_eq!(r.added, 2);
        assert_eq!(r.updated, 0);
        assert_eq!(
            r.failed.iter().map(|f| f.line).collect::<Vec<_>>(),
            vec![4, 6]
        );

        // Same user again → update, not a duplicate row.
        let api = api.valid("c1-new", 1, "one");
        let r = add(&api, &db, &lines("c1-new"), &[]).await;
        assert_eq!((r.added, r.updated), (0, 1));

        let rows = db.lock().unwrap().list_accounts().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0].groups,
            vec!["farm".to_string()],
            "update keeps the groups when none are given"
        );
        assert_eq!(rows[0].status, Status::Valid);
    }

    #[tokio::test]
    async fn stored_cookie_is_encrypted_and_round_trips() {
        let api = MockRoblox::default().valid("secret-cookie", 7, "seven");
        let db = Mutex::new(Db::memory());
        add(&api, &db, &lines("secret-cookie"), &[]).await;
        let id = db.lock().unwrap().list_accounts().unwrap()[0].id;
        let enc = db.lock().unwrap().cookie_enc(id).unwrap();
        assert!(!enc.windows(6).any(|w| w == b"secret"));
        let e = check_one(&api, &db, id).await.unwrap();
        assert_eq!(e.status, Status::Valid);
    }

    #[tokio::test]
    async fn check_maps_expired_and_errors() {
        let good = MockRoblox::default().valid("a", 1, "a").valid("b", 2, "b");
        let db = Mutex::new(Db::memory());
        add(&good, &db, &lines("a\nb"), &[]).await;
        let ids: Vec<i64> = db
            .lock()
            .unwrap()
            .list_accounts()
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect();

        let later = MockRoblox::default().expired("a"); // "b" unknown → network error
        assert_eq!(
            check_one(&later, &db, ids[0]).await.unwrap().status,
            Status::Expired
        );
        assert_eq!(
            check_one(&later, &db, ids[1]).await.unwrap().status,
            Status::Error
        );
        let rows = db.lock().unwrap().list_accounts().unwrap();
        assert_eq!(
            (rows[0].status, rows[1].status),
            (Status::Expired, Status::Error)
        );
    }

    #[tokio::test]
    async fn check_many_emits_once_per_account() {
        let api = MockRoblox::default()
            .valid("a", 1, "a")
            .valid("b", 2, "b")
            .valid("c", 3, "c");
        let db = Arc::new(Mutex::new(Db::memory()));
        add(&api, &db, &lines("a\nb\nc"), &[]).await;
        let ids: Vec<i64> = db
            .lock()
            .unwrap()
            .list_accounts()
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect();

        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        check_many(
            Arc::new(api),
            db,
            ids,
            Arc::new(move |e: StatusEvent| sink.lock().unwrap().push(e.id)),
        )
        .await;
        let mut seen = seen.lock().unwrap().clone();
        seen.sort();
        assert_eq!(seen, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn undecryptable_cookie_is_stored_as_error() {
        let db = Arc::new(Mutex::new(Db::memory()));
        let user = crate::roblox::User {
            id: 5,
            name: "x".into(),
            display_name: "x".into(),
        };
        db.lock()
            .unwrap()
            .upsert_account(&user, b"not-dpapi", &[], 0)
            .unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        check_many(
            Arc::new(MockRoblox::default()),
            db.clone(),
            vec![1],
            Arc::new(move |e: StatusEvent| sink.lock().unwrap().push(e.status)),
        )
        .await;
        assert_eq!(*seen.lock().unwrap(), vec![Status::Error]);
        assert_eq!(db.lock().unwrap().account(1).unwrap().status, Status::Error);
    }
}

//! Launch queue: opens one account at a time, `launch_delay_secs` apart, never more than
//! `max_concurrent` clients tracked at once. Stoppable mid-queue.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::tracker::{Change, Tracker};
use crate::accounts::{now, StatusEvent};
use crate::roblox::launch_uri::{self, LaunchTarget};
use crate::roblox::{RobloxApi, RobloxError};
use crate::secret::Cookie;
use crate::store::db::Db;
use crate::store::models::{RunState, Settings, Status};
use crate::win::dpapi;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Default)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
    pub running: u32,
}

/// Where launcher output goes (Tauri events in the app, a recorder in tests).
pub trait Sink: Send + Sync {
    fn run_state(&self, id: i64, state: RunState, pid: Option<u32>);
    fn status(&self, e: StatusEvent);
    fn progress(&self, p: Progress);
    fn error(&self, message: String, account: Option<i64>);
}

/// OS side effects, swappable in tests.
pub trait Os: Send + Sync {
    fn open_uri(&self, uri: &str) -> Result<(), String>;
    fn roblox_pids(&self) -> HashSet<u32>;
}

#[derive(Default)]
struct Inner {
    queue: VecDeque<(i64, LaunchTarget)>,
    tracker: Tracker,
    run: HashMap<i64, RunState>,
    progress: Progress,
    worker: bool,
}

pub struct Launcher {
    inner: Mutex<Inner>,
    stop: AtomicBool,
    api: Arc<dyn RobloxApi>,
    db: Arc<Mutex<Db>>,
    os: Arc<dyn Os>,
    sink: Arc<dyn Sink>,
    /// Shortened in tests.
    tick: Duration,
}

impl Launcher {
    pub fn new(
        api: Arc<dyn RobloxApi>,
        db: Arc<Mutex<Db>>,
        os: Arc<dyn Os>,
        sink: Arc<dyn Sink>,
    ) -> Arc<Self> {
        Arc::new(Launcher {
            inner: Mutex::new(Inner::default()),
            stop: AtomicBool::new(false),
            api,
            db,
            os,
            sink,
            tick: Duration::from_millis(250),
        })
    }

    #[cfg(test)]
    fn with_tick(mut self: Arc<Self>, tick: Duration) -> Arc<Self> {
        Arc::get_mut(&mut self).unwrap().tick = tick;
        self
    }

    pub fn run_state(&self, id: i64) -> RunState {
        self.inner
            .lock()
            .unwrap()
            .run
            .get(&id)
            .copied()
            .unwrap_or_default()
    }

    pub fn forget(&self, id: i64) {
        self.inner.lock().unwrap().run.remove(&id);
    }

    fn set_run(&self, inner: &mut Inner, id: i64, state: RunState, pid: Option<u32>) {
        inner.run.insert(id, state);
        self.sink.run_state(id, state, pid);
    }

    fn emit_progress(&self, inner: &mut Inner) {
        inner.progress.running = inner.tracker.active() as u32;
        self.sink.progress(inner.progress);
    }

    /// Queues accounts that are not already queued, launching or running. Starts the worker if idle.
    pub fn enqueue(self: &Arc<Self>, ids: &[i64], target: LaunchTarget) -> usize {
        let mut inner = self.inner.lock().unwrap();
        if !inner.worker {
            self.stop.store(false, Ordering::SeqCst);
            inner.progress = Progress::default();
        }
        let mut added = 0;
        for &id in ids {
            let busy = matches!(
                inner.run.get(&id),
                Some(RunState::Queued | RunState::Launching | RunState::Running)
            );
            if busy {
                continue;
            }
            inner.queue.push_back((id, target.clone()));
            self.set_run(&mut inner, id, RunState::Queued, None);
            added += 1;
        }
        inner.progress.total += added as u32;
        self.emit_progress(&mut inner);
        if added > 0 && !inner.worker {
            inner.worker = true;
            let me = self.clone();
            tauri::async_runtime::spawn(async move { me.work().await });
        }
        added
    }

    /// Stops the queue: launches already in flight continue, queued ones go back to idle.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let mut inner = self.inner.lock().unwrap();
        let drained: Vec<i64> = inner.queue.drain(..).map(|(id, _)| id).collect();
        for id in drained {
            self.set_run(&mut inner, id, RunState::Idle, None);
        }
        inner.progress.total = inner.progress.done;
        self.emit_progress(&mut inner);
    }

    /// Stop the queue, forget tracked clients, and mark them idle. Returns their ids.
    pub fn reset_tracked(&self) -> Vec<i64> {
        self.stop();
        let mut inner = self.inner.lock().unwrap();
        let ids = inner.tracker.clear();
        for &id in &ids {
            self.set_run(&mut inner, id, RunState::Idle, None);
        }
        self.emit_progress(&mut inner);
        ids
    }

    fn settings(&self) -> Settings {
        self.db.lock().unwrap().get_settings().unwrap_or_default()
    }

    async fn sleep_unless_stopped(&self, total: Duration) -> bool {
        let until = Instant::now() + total;
        while Instant::now() < until {
            if self.stop.load(Ordering::SeqCst) {
                return false;
            }
            tokio::time::sleep(self.tick.min(until - Instant::now())).await;
        }
        !self.stop.load(Ordering::SeqCst)
    }

    async fn work(self: Arc<Self>) {
        loop {
            let settings = self.settings();
            // Wait for a free slot.
            loop {
                if self.stop.load(Ordering::SeqCst) {
                    break;
                }
                if self.inner.lock().unwrap().tracker.active() < settings.max_concurrent as usize {
                    break;
                }
                tokio::time::sleep(self.tick).await;
            }
            let next = {
                let mut inner = self.inner.lock().unwrap();
                if self.stop.load(Ordering::SeqCst) {
                    None
                } else {
                    inner.queue.pop_front()
                }
            };
            let Some((id, target)) = next else { break };

            self.launch_one(id, &target).await;

            let more = {
                let mut inner = self.inner.lock().unwrap();
                inner.progress.done += 1;
                self.emit_progress(&mut inner);
                !inner.queue.is_empty()
            };
            if more
                && !self
                    .sleep_unless_stopped(Duration::from_secs(settings.launch_delay_secs))
                    .await
            {
                break;
            }
        }
        self.inner.lock().unwrap().worker = false;
    }

    async fn launch_one(&self, id: i64, target: &LaunchTarget) {
        {
            let mut inner = self.inner.lock().unwrap();
            self.set_run(&mut inner, id, RunState::Launching, None);
        }
        let fail = |message: String| {
            tracing::warn!(account = id, %message, "launch failed");
            let mut inner = self.inner.lock().unwrap();
            self.set_run(&mut inner, id, RunState::Idle, None);
            self.sink.error(message, Some(id));
        };

        let cookie = match self
            .db
            .lock()
            .unwrap()
            .cookie_enc(id)
            .and_then(|enc| dpapi::unprotect(&enc))
        {
            Ok(s) => Cookie::from_secret(s),
            Err(e) => return fail(format!("could not read account: {e}")),
        };
        let ticket = match self.api.ticket(&cookie).await {
            Ok(t) => t,
            Err(RobloxError::Status { status: 401, .. }) => {
                let checked = now();
                let _ = self
                    .db
                    .lock()
                    .unwrap()
                    .set_status(id, Status::Expired, checked);
                self.sink.status(StatusEvent {
                    id,
                    status: Status::Expired,
                    last_checked: Some(checked),
                });
                return fail("cookie expired; paste a new one".into());
            }
            Err(e) => return fail(format!("could not get a game ticket: {e}")),
        };
        drop(cookie);

        let uri = launch_uri::build(
            &ticket,
            target,
            launch_uri::browser_tracker_id(),
            chrono::Utc::now().timestamp_millis(),
        );
        drop(ticket);

        let pids = self.os.roblox_pids();
        self.inner.lock().unwrap().tracker.baseline(&pids);
        if let Err(e) = self.os.open_uri(&uri) {
            return fail(format!("could not open Roblox: {e}"));
        }
        self.inner
            .lock()
            .unwrap()
            .tracker
            .launched(id, Instant::now());
        tracing::info!(account = id, "launch uri opened");
    }

    /// One watcher pass. Cheap no-op when nothing is tracked.
    pub fn poll(&self) {
        if !self.inner.lock().unwrap().tracker.is_tracking() {
            return;
        }
        let pids = self.os.roblox_pids();
        let mut inner = self.inner.lock().unwrap();
        let changes = inner.tracker.observe(&pids, Instant::now());
        if changes.is_empty() {
            return;
        }
        for Change { id, run_state, pid } in changes {
            if run_state == RunState::Crashed {
                tracing::warn!(account = id, "client exited or never started");
            }
            self.set_run(&mut inner, id, run_state, pid);
        }
        self.emit_progress(&mut inner);
    }
}

/// Resolve what the UI sent, falling back to the target saved in settings.
pub fn resolve_target(target: Option<LaunchTarget>, s: &Settings) -> Result<LaunchTarget, String> {
    if let Some(t) = target {
        return Ok(t);
    }
    if s.place_id == 0 {
        return Err("set a Place ID first".into());
    }
    Ok(match (&s.job_id, &s.private_server_link) {
        (Some(job), _) if !job.trim().is_empty() => LaunchTarget::Job {
            place_id: s.place_id,
            job_id: job.trim().into(),
        },
        (_, Some(link)) => match launch_uri::parse_place_input(link) {
            Some((_, Some(code))) => LaunchTarget::Private {
                place_id: s.place_id,
                link_code: code,
            },
            _ => LaunchTarget::Place {
                place_id: s.place_id,
            },
        },
        _ => LaunchTarget::Place {
            place_id: s.place_id,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roblox::mock::MockRoblox;
    use crate::roblox::User;

    #[derive(Default)]
    struct Rec {
        events: Mutex<Vec<String>>,
    }
    impl Sink for Rec {
        fn run_state(&self, id: i64, s: RunState, _pid: Option<u32>) {
            self.events.lock().unwrap().push(format!("{id}:{s:?}"));
        }
        fn status(&self, e: StatusEvent) {
            self.events
                .lock()
                .unwrap()
                .push(format!("{}:status:{:?}", e.id, e.status));
        }
        fn progress(&self, _p: Progress) {}
        fn error(&self, m: String, id: Option<i64>) {
            self.events
                .lock()
                .unwrap()
                .push(format!("{}:error:{m}", id.unwrap_or(0)));
        }
    }

    #[derive(Default)]
    struct FakeOs {
        opened: Mutex<Vec<String>>,
        pids: Mutex<HashSet<u32>>,
    }
    impl Os for FakeOs {
        fn open_uri(&self, uri: &str) -> Result<(), String> {
            self.opened.lock().unwrap().push(uri.to_owned());
            // Each launch "starts" a client.
            let mut pids = self.pids.lock().unwrap();
            let next = 1000 + pids.len() as u32;
            pids.insert(next);
            Ok(())
        }
        fn roblox_pids(&self) -> HashSet<u32> {
            self.pids.lock().unwrap().clone()
        }
    }

    fn setup(
        cookies: &[(&str, i64)],
        settings: Settings,
    ) -> (Arc<Launcher>, Arc<Rec>, Arc<FakeOs>, Vec<i64>) {
        let mut api = MockRoblox::default();
        let db = Db::memory();
        for (c, uid) in cookies {
            api = api.valid(c, *uid, "u");
            let user = User {
                id: *uid,
                name: format!("u{uid}"),
                display_name: "u".into(),
            };
            db.upsert_account(&user, &dpapi::protect(c).unwrap(), None, 0)
                .unwrap();
        }
        db.save_settings(&settings).unwrap();
        let ids = db.list_accounts().unwrap().iter().map(|r| r.id).collect();
        let (rec, os) = (Arc::new(Rec::default()), Arc::new(FakeOs::default()));
        let l = Launcher::new(
            Arc::new(api),
            Arc::new(Mutex::new(db)),
            os.clone(),
            rec.clone(),
        )
        .with_tick(Duration::from_millis(5));
        (l, rec, os, ids)
    }

    async fn wait_idle(l: &Launcher) {
        for _ in 0..400 {
            if !l.inner.lock().unwrap().worker {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("worker did not finish");
    }

    fn fast() -> Settings {
        Settings {
            launch_delay_secs: 0,
            ..Settings::default()
        }
    }

    #[tokio::test]
    async fn launches_in_order_and_tracks_processes() {
        let (l, _rec, os, ids) = setup(&[("a", 1), ("b", 2), ("c", 3)], fast());
        assert_eq!(l.enqueue(&ids, LaunchTarget::Place { place_id: 42 }), 3);
        wait_idle(&l).await;
        let opened = os.opened.lock().unwrap().clone();
        assert_eq!(opened.len(), 3);
        assert!(opened[0].contains("gameinfo:ticket-1+"));
        assert!(opened[2].contains("gameinfo:ticket-3+"));
        l.poll();
        assert!(ids.iter().all(|&id| l.run_state(id) == RunState::Running));
        assert_eq!(
            l.inner.lock().unwrap().progress,
            Progress {
                done: 3,
                total: 3,
                running: 3
            }
        );
    }

    #[tokio::test]
    async fn respects_max_concurrent() {
        let (l, _rec, os, ids) = setup(
            &[("a", 1), ("b", 2), ("c", 3)],
            Settings {
                max_concurrent: 2,
                ..fast()
            },
        );
        l.enqueue(&ids, LaunchTarget::Place { place_id: 1 });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(os.opened.lock().unwrap().len(), 2, "third waits for a slot");
        l.poll(); // watcher sees both clients start
        assert_eq!(l.run_state(ids[0]), RunState::Running);
        // Clients exit → slots free → third launches.
        os.pids.lock().unwrap().clear();
        l.poll();
        wait_idle(&l).await;
        assert_eq!(os.opened.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn stop_returns_queued_to_idle() {
        let (l, _rec, os, ids) = setup(
            &[("a", 1), ("b", 2), ("c", 3)],
            Settings {
                launch_delay_secs: 60,
                ..Settings::default()
            },
        );
        l.enqueue(&ids, LaunchTarget::Place { place_id: 1 });
        tokio::time::sleep(Duration::from_millis(50)).await;
        l.stop();
        wait_idle(&l).await;
        assert_eq!(os.opened.lock().unwrap().len(), 1);
        assert_eq!(l.run_state(ids[1]), RunState::Idle);
        assert_eq!(l.run_state(ids[2]), RunState::Idle);
    }

    #[tokio::test]
    async fn duplicate_enqueue_is_ignored() {
        let (l, _rec, _os, ids) = setup(
            &[("a", 1)],
            Settings {
                launch_delay_secs: 60,
                ..Settings::default()
            },
        );
        l.enqueue(&ids, LaunchTarget::Place { place_id: 1 });
        assert_eq!(l.enqueue(&ids, LaunchTarget::Place { place_id: 1 }), 0);
        l.stop();
    }

    #[tokio::test]
    async fn expired_ticket_marks_account_expired() {
        let (l, rec, os, ids) = setup(&[("a", 1)], fast());
        // Replace the API with one that does not know the cookie → ticket 401.
        let l2 = Launcher::new(
            Arc::new(MockRoblox::default()),
            l.db.clone(),
            os.clone(),
            rec.clone(),
        );
        l2.enqueue(&ids, LaunchTarget::Place { place_id: 1 });
        wait_idle(&l2).await;
        assert!(os.opened.lock().unwrap().is_empty());
        assert_eq!(l2.run_state(ids[0]), RunState::Idle);
        let ev = rec.events.lock().unwrap().join(" ");
        assert!(ev.contains("status:Expired"), "{ev}");
        assert_eq!(
            l.db.lock().unwrap().account(ids[0]).unwrap().status,
            Status::Expired
        );
    }

    #[test]
    fn resolves_target_from_settings() {
        let s = Settings {
            place_id: 5,
            ..Settings::default()
        };
        assert_eq!(
            resolve_target(None, &s).unwrap(),
            LaunchTarget::Place { place_id: 5 }
        );
        let s = Settings {
            place_id: 5,
            job_id: Some(" j ".into()),
            ..Settings::default()
        };
        assert_eq!(
            resolve_target(None, &s).unwrap(),
            LaunchTarget::Job {
                place_id: 5,
                job_id: "j".into()
            }
        );
        assert!(resolve_target(None, &Settings::default()).is_err());
    }
}

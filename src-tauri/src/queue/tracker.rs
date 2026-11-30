//! Matches new RobloxPlayerBeta.exe processes to the accounts that launched them.
//! Pure state: fed process snapshots, returns run-state changes. No OS calls here.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use crate::store::models::RunState;

/// A launched client that never shows a process within this window is reported as crashed.
pub const LAUNCH_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub id: i64,
    pub run_state: RunState,
    pub pid: Option<u32>,
}

#[derive(Default)]
pub struct Tracker {
    /// Accounts whose URI was opened, oldest first, waiting for a process to appear.
    launching: VecDeque<(i64, Instant)>,
    running: HashMap<u32, i64>,
    /// Roblox PIDs seen in the last snapshot (including ones OpenBlox did not start).
    known: HashSet<u32>,
}

impl Tracker {
    /// Call before the first launch so already-open clients are not attributed to anyone.
    pub fn baseline(&mut self, pids: &HashSet<u32>) {
        if self.launching.is_empty() && self.running.is_empty() {
            self.known = pids.clone();
        }
    }

    pub fn launched(&mut self, id: i64, now: Instant) {
        self.launching.push_back((id, now));
    }

    /// Clients OpenBlox is responsible for right now (counts toward max_concurrent).
    pub fn active(&self) -> usize {
        self.launching.len() + self.running.len()
    }

    pub fn is_tracking(&self) -> bool {
        self.active() > 0
    }

    #[cfg(test)]
    pub fn pid_of(&self, id: i64) -> Option<u32> {
        self.running.iter().find(|(_, &a)| a == id).map(|(&p, _)| p)
    }

    /// (account, pid) for every client OpenBlox started that is still running.
    pub fn running(&self) -> Vec<(i64, u32)> {
        let mut v: Vec<(i64, u32)> = self.running.iter().map(|(&p, &id)| (id, p)).collect();
        v.sort_unstable();
        v
    }

    pub fn observe(&mut self, pids: &HashSet<u32>, now: Instant) -> Vec<Change> {
        let mut changes = Vec::new();

        let mut fresh: Vec<u32> = pids.difference(&self.known).copied().collect();
        fresh.sort_unstable(); // PIDs aren't strictly ordered by start time, but this keeps it deterministic
        for pid in fresh {
            let Some((id, _)) = self.launching.pop_front() else {
                break;
            };
            self.running.insert(pid, id);
            changes.push(Change {
                id,
                run_state: RunState::Running,
                pid: Some(pid),
            });
        }

        let gone: Vec<u32> = self
            .running
            .keys()
            .filter(|p| !pids.contains(p))
            .copied()
            .collect();
        for pid in gone {
            let id = self.running.remove(&pid).unwrap();
            changes.push(Change {
                id,
                run_state: RunState::Crashed,
                pid: None,
            });
        }

        while let Some(&(id, at)) = self.launching.front() {
            if now.duration_since(at) < LAUNCH_TIMEOUT {
                break;
            }
            self.launching.pop_front();
            changes.push(Change {
                id,
                run_state: RunState::Crashed,
                pid: None,
            });
        }

        self.known = pids.clone();
        changes
    }

    /// After Close all: forget everything; every tracked account goes back to idle.
    pub fn clear(&mut self) -> Vec<i64> {
        let ids = self
            .launching
            .drain(..)
            .map(|(id, _)| id)
            .chain(self.running.drain().map(|(_, id)| id))
            .collect();
        self.known.clear();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(p: &[u32]) -> HashSet<u32> {
        p.iter().copied().collect()
    }

    #[test]
    fn assigns_new_pids_in_launch_order_and_ignores_preexisting() {
        let t0 = Instant::now();
        let mut t = Tracker::default();
        t.baseline(&set(&[50])); // a client the user opened by hand
        t.launched(1, t0);
        t.launched(2, t0);
        assert_eq!(t.active(), 2);

        let c = t.observe(&set(&[50, 100]), t0);
        assert_eq!(
            c,
            vec![Change {
                id: 1,
                run_state: RunState::Running,
                pid: Some(100)
            }]
        );
        let c = t.observe(&set(&[50, 100, 120]), t0);
        assert_eq!(
            c,
            vec![Change {
                id: 2,
                run_state: RunState::Running,
                pid: Some(120)
            }]
        );
        assert_eq!(t.pid_of(2), Some(120));
        assert_eq!(t.active(), 2);
    }

    #[test]
    fn exit_is_crash() {
        let t0 = Instant::now();
        let mut t = Tracker::default();
        t.launched(1, t0);
        t.observe(&set(&[7]), t0);
        let c = t.observe(&set(&[]), t0);
        assert_eq!(
            c,
            vec![Change {
                id: 1,
                run_state: RunState::Crashed,
                pid: None
            }]
        );
        assert!(!t.is_tracking());
    }

    #[test]
    fn launch_without_process_times_out() {
        let t0 = Instant::now();
        let mut t = Tracker::default();
        t.launched(1, t0);
        assert!(t
            .observe(&set(&[]), t0 + Duration::from_secs(10))
            .is_empty());
        let c = t.observe(&set(&[]), t0 + LAUNCH_TIMEOUT);
        assert_eq!(
            c,
            vec![Change {
                id: 1,
                run_state: RunState::Crashed,
                pid: None
            }]
        );
    }

    #[test]
    fn unrelated_pid_without_pending_launch_is_ignored() {
        let mut t = Tracker::default();
        assert!(t.observe(&set(&[9]), Instant::now()).is_empty());
    }

    #[test]
    fn clear_returns_all_tracked() {
        let t0 = Instant::now();
        let mut t = Tracker::default();
        t.launched(1, t0);
        t.launched(2, t0);
        t.observe(&set(&[5]), t0);
        let mut ids = t.clear();
        ids.sort();
        assert_eq!(ids, vec![1, 2]);
        assert_eq!(t.active(), 0);
    }
}

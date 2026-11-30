use std::collections::HashSet;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const PLAYER: &str = "RobloxPlayerBeta.exe";

fn refreshed() -> System {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys
}

pub fn roblox_pids() -> HashSet<u32> {
    refreshed()
        .processes()
        .iter()
        .filter(|(_, p)| p.name().eq_ignore_ascii_case(PLAYER))
        .map(|(pid, _)| pid.as_u32())
        .collect()
}

/// Kills every RobloxPlayerBeta.exe. Returns how many were killed.
pub fn kill_all_roblox() -> u32 {
    refreshed()
        .processes()
        .values()
        .filter(|p| p.name().eq_ignore_ascii_case(PLAYER))
        .filter(|p| p.kill())
        .count() as u32
}

use std::collections::HashSet;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const PLAYER: &str = "RobloxPlayerBeta.exe";

fn refreshed() -> System {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys
}

/// Game clients only. Roblox's tray process is also RobloxPlayerBeta.exe (`--launch-to-tray`);
/// counting it would hand an account a PID that is not its game.
pub fn roblox_pids() -> HashSet<u32> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(sysinfo::UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .iter()
        .filter(|(_, p)| p.name().eq_ignore_ascii_case(PLAYER))
        .filter(|(_, p)| !p.cmd().iter().any(|a| a == "--launch-to-tray"))
        .map(|(pid, _)| pid.as_u32())
        .collect()
}

/// Kills one Roblox client. Refuses PIDs that are not RobloxPlayerBeta.exe.
pub fn kill_roblox(pid: u32) -> bool {
    refreshed()
        .process(sysinfo::Pid::from_u32(pid))
        .filter(|p| p.name().eq_ignore_ascii_case(PLAYER))
        .is_some_and(|p| p.kill())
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

/// Kills Roblox's windowless tray player (`--launch-to-tray`) and waits for it to exit, so its
/// single-instance objects are gone when this returns. Game clients are left alone.
pub fn kill_roblox_tray() -> u32 {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(sysinfo::UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .values()
        .filter(|p| p.name().eq_ignore_ascii_case(PLAYER))
        .filter(|p| p.cmd().iter().any(|a| a == "--launch-to-tray"))
        .filter(|p| {
            let killed = p.kill();
            if killed {
                p.wait();
            }
            killed
        })
        .count() as u32
}

/// Executable paths of running Roblox clients (to find their version folders).
pub fn roblox_exes() -> Vec<std::path::PathBuf> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(sysinfo::UpdateKind::OnlyIfNotSet),
    );
    sys.processes()
        .values()
        .filter(|p| p.name().eq_ignore_ascii_case(PLAYER))
        .filter_map(|p| p.exe().map(|e| e.to_path_buf()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a running Roblox client: `cargo test -- --ignored live_roblox`.
    #[test]
    #[ignore]
    fn live_roblox_pids() {
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let names: Vec<String> = sys
            .processes()
            .values()
            .map(|p| p.name().to_string_lossy().into_owned())
            .filter(|n| n.to_lowercase().contains("roblox"))
            .collect();
        println!("names containing roblox: {names:?}");
        println!("roblox_pids: {:?}", roblox_pids());
        println!("exes: {:?}", roblox_exes());
        assert!(!roblox_pids().is_empty());
    }
}

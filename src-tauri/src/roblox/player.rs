//! Launch RobloxPlayerBeta.exe directly with the `roblox-player:` URI, the same way the official
//! install's protocol handler does (`RobloxPlayerBeta.exe "%1"`). This skips whatever program owns
//! the protocol (e.g. a third-party launcher that would grab Roblox's single-instance lock).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const PLAYER_EXE: &str = "RobloxPlayerBeta.exe";

/// Picks the player to run, best first: the configured path, a running client's exe (same version
/// the user just played), then the newest official install.
pub fn choose(
    configured: Option<&Path>,
    running: &[PathBuf],
    installed: &[(PathBuf, SystemTime)],
) -> Option<PathBuf> {
    if let Some(p) = configured.filter(|p| p.is_file()) {
        return Some(p.to_path_buf());
    }
    if let Some(p) = running.iter().find(|p| p.is_file()) {
        return Some(p.clone());
    }
    installed
        .iter()
        .max_by_key(|(_, t)| *t)
        .map(|(p, _)| p.clone())
}

/// Official installs: %LOCALAPPDATA%\Roblox\Versions\version-*\RobloxPlayerBeta.exe with its modified time.
pub fn official_installs() -> Vec<(PathBuf, SystemTime)> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return vec![];
    };
    let Ok(rd) = std::fs::read_dir(Path::new(&local).join("Roblox").join("Versions")) else {
        return vec![];
    };
    rd.flatten()
        .map(|e| e.path().join(PLAYER_EXE))
        .filter_map(|p| {
            let t = p.metadata().ok()?.modified().ok()?;
            Some((p, t))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn file(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, b"x").unwrap();
        p
    }

    #[test]
    fn prefers_configured_then_running_then_newest_install() {
        let d = std::env::temp_dir().join(format!("openblox-player-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (conf, run, old, new) = (
            file(&d, "c.exe"),
            file(&d, "r.exe"),
            file(&d, "o.exe"),
            file(&d, "n.exe"),
        );
        let t = SystemTime::UNIX_EPOCH;
        let installed = vec![(old.clone(), t), (new.clone(), t + Duration::from_secs(5))];

        assert_eq!(
            choose(Some(&conf), std::slice::from_ref(&run), &installed),
            Some(conf)
        );
        assert_eq!(
            choose(
                Some(&d.join("missing.exe")),
                std::slice::from_ref(&run),
                &installed
            ),
            Some(run)
        );
        assert_eq!(choose(None, &[d.join("gone.exe")], &installed), Some(new));
        assert_eq!(choose(None, &[], &[]), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}

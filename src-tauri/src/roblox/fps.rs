//! FPS cap via ClientSettings/ClientAppSettings.json (F12).
//! Roblox limits which flags it honours; whether this one still works is spec open question 2.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FLAG: &str = "DFIntTaskSchedulerTargetFps";

/// Returns the new file contents: `existing` with the flag set (Some) or removed (None).
/// Other flags in the file are kept. Unreadable JSON is replaced.
pub fn apply(existing: Option<&str>, fps: Option<u32>) -> String {
    let mut obj = existing
        .and_then(|s| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(s).ok())
        .unwrap_or_default();
    match fps {
        Some(n) => obj.insert(FLAG.into(), n.into()),
        None => obj.remove(FLAG),
    };
    serde_json::to_string_pretty(&obj).unwrap()
}

/// Version folders that hold a RobloxPlayerBeta.exe: the official install plus any running client's folder.
pub fn version_dirs(running_exes: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs = BTreeSet::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        if let Ok(rd) = std::fs::read_dir(Path::new(&local).join("Roblox").join("Versions")) {
            for e in rd.flatten() {
                if e.path().join("RobloxPlayerBeta.exe").is_file() {
                    dirs.insert(e.path());
                }
            }
        }
    }
    for exe in running_exes {
        if let Some(dir) = exe.parent() {
            dirs.insert(dir.to_path_buf());
        }
    }
    dirs.into_iter().collect()
}

/// Writes the cap into every folder. Returns how many files were written.
pub fn write_all(dirs: &[PathBuf], fps: Option<u32>) -> usize {
    dirs.iter()
        .filter(|dir| {
            let settings_dir = dir.join("ClientSettings");
            let file = settings_dir.join("ClientAppSettings.json");
            let existing = std::fs::read_to_string(&file).ok();
            if existing.is_none() && fps.is_none() {
                return false; // nothing to remove
            }
            let next = apply(existing.as_deref(), fps);
            let ok = std::fs::create_dir_all(&settings_dir).is_ok()
                && std::fs::write(&file, next).is_ok();
            if !ok {
                tracing::warn!(dir = %dir.display(), "could not write ClientAppSettings.json");
            }
            ok
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_and_removes_flag_keeping_others() {
        let out = apply(Some(r#"{"FFlagOther": true}"#), Some(30));
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["DFIntTaskSchedulerTargetFps"], 30);
        assert_eq!(v["FFlagOther"], true);
        let out = apply(Some(&out), None);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(v.get("DFIntTaskSchedulerTargetFps").is_none());
        assert_eq!(v["FFlagOther"], true);
    }

    #[test]
    fn garbage_is_replaced() {
        assert_eq!(
            apply(Some("not json"), Some(60)),
            "{\n  \"DFIntTaskSchedulerTargetFps\": 60\n}"
        );
    }

    #[test]
    fn writes_into_a_version_folder() {
        let dir = std::env::temp_dir().join(format!("openblox-fps-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(write_all(std::slice::from_ref(&dir), Some(45)), 1);
        let s = std::fs::read_to_string(dir.join("ClientSettings/ClientAppSettings.json")).unwrap();
        assert!(s.contains("45"));
        assert_eq!(write_all(std::slice::from_ref(&dir), None), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

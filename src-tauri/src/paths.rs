use std::path::{Path, PathBuf};

/// User data lives in %APPDATA%\openblox, never inside the project folder.
pub struct AppDirs {
    pub root: PathBuf,
    pub db: PathBuf,
    pub logs: PathBuf,
}

impl AppDirs {
    pub fn resolve() -> std::io::Result<Self> {
        let appdata = std::env::var_os("APPDATA")
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "APPDATA"))?;
        let dirs = Self::under(Path::new(&appdata));
        migrate_from_hive(Path::new(&appdata), &dirs.root)?;
        std::fs::create_dir_all(&dirs.logs)?;
        Ok(dirs)
    }

    fn under(appdata: &Path) -> Self {
        let root = appdata.join("openblox");
        AppDirs {
            db: root.join("openblox.db"),
            logs: root.join("logs"),
            root,
        }
    }
}

/// The app was called Hive before: move %APPDATA%\hive to %APPDATA%\openblox once, keeping
/// accounts and settings. DPAPI ciphertext is tied to the Windows user, not the path, so cookies
/// still decrypt. Does nothing if the new folder already exists.
fn migrate_from_hive(appdata: &Path, new_root: &Path) -> std::io::Result<()> {
    let old_root = appdata.join("hive");
    if new_root.exists() || !old_root.join("hive.db").is_file() {
        return Ok(());
    }
    std::fs::rename(&old_root, new_root)?;
    for suffix in ["", "-wal", "-shm"] {
        let from = new_root.join(format!("hive.db{suffix}"));
        if from.exists() {
            std::fs::rename(&from, new_root.join(format!("openblox.db{suffix}")))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("openblox-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn moves_hive_data_once() {
        let appdata = temp("migrate");
        std::fs::create_dir_all(appdata.join("hive/logs")).unwrap();
        std::fs::write(appdata.join("hive/hive.db"), b"db").unwrap();
        std::fs::write(appdata.join("hive/hive.db-wal"), b"wal").unwrap();

        let dirs = AppDirs::under(&appdata);
        migrate_from_hive(&appdata, &dirs.root).unwrap();
        assert_eq!(std::fs::read(&dirs.db).unwrap(), b"db");
        assert_eq!(
            std::fs::read(dirs.root.join("openblox.db-wal")).unwrap(),
            b"wal"
        );
        assert!(!appdata.join("hive").exists());

        // A later "hive" folder is left alone once openblox exists.
        std::fs::create_dir_all(appdata.join("hive")).unwrap();
        std::fs::write(appdata.join("hive/hive.db"), b"other").unwrap();
        migrate_from_hive(&appdata, &dirs.root).unwrap();
        assert_eq!(std::fs::read(&dirs.db).unwrap(), b"db");
        std::fs::remove_dir_all(&appdata).unwrap();
    }

    #[test]
    fn fresh_install_does_nothing() {
        let appdata = temp("fresh");
        let dirs = AppDirs::under(&appdata);
        migrate_from_hive(&appdata, &dirs.root).unwrap();
        assert!(!dirs.root.exists());
        std::fs::remove_dir_all(&appdata).unwrap();
    }
}

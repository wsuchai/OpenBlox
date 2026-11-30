use std::path::PathBuf;

/// User data lives in %APPDATA%\hive, never inside the project folder.
pub struct AppDirs {
    pub root: PathBuf,
    pub db: PathBuf,
    pub logs: PathBuf,
}

impl AppDirs {
    pub fn resolve() -> std::io::Result<Self> {
        let appdata = std::env::var_os("APPDATA")
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "APPDATA"))?;
        let root = PathBuf::from(appdata).join("hive");
        let logs = root.join("logs");
        std::fs::create_dir_all(&logs)?;
        Ok(AppDirs {
            db: root.join("hive.db"),
            logs,
            root,
        })
    }
}

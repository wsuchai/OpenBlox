use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Unknown,
    Valid,
    Expired,
    Banned,
    Error,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Unknown => "unknown",
            Status::Valid => "valid",
            Status::Expired => "expired",
            Status::Banned => "banned",
            Status::Error => "error",
        }
    }

    pub fn parse(s: &str) -> Status {
        match s {
            "valid" => Status::Valid,
            "expired" => Status::Expired,
            "banned" => Status::Banned,
            "error" => Status::Error,
            _ => Status::Unknown,
        }
    }
}

/// In-memory only, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RunState {
    #[default]
    Idle,
    Queued,
    Launching,
    Running,
    Crashed,
}

/// What the UI sees. Has no cookie field by construction.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDto {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub alias: Option<String>,
    pub group: Option<String>,
    pub status: Status,
    pub run_state: RunState,
    pub last_checked: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    pub auto_arrange: bool,
    pub grid: String,
    pub cell: String,
}

impl Default for WindowSettings {
    fn default() -> Self {
        WindowSettings {
            auto_arrange: false,
            grid: "4x3".into(),
            cell: "480x270".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RamTrim {
    pub enabled: bool,
    pub interval_secs: u64,
}

impl Default for RamTrim {
    fn default() -> Self {
        RamTrim {
            enabled: false,
            interval_secs: 120,
        }
    }
}

/// A saved game the launch bar can pick, e.g. "Blox Fruits" → 2753915549.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GamePreset {
    pub name: String,
    pub place_id: u64,
}

/// Stored as JSON under key "app" in the settings table. Unknown or missing fields fall back to defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub place_id: u64,
    pub private_server_link: Option<String>,
    pub job_id: Option<String>,
    pub launch_delay_secs: u64,
    pub max_concurrent: u32,
    pub multi_instance: bool,
    pub auto_rejoin: bool,
    pub fps_cap: Option<u32>,
    pub windows: WindowSettings,
    pub ram_trim: RamTrim,
    /// Kernel object names Roblox uses for its single-instance check; kept in config, not hard-coded.
    pub singleton_names: Vec<String>,
    /// Closing the window hides OpenBlox to the tray instead of quitting.
    pub minimize_to_tray: bool,
    /// RobloxPlayerBeta.exe chosen by the user. Wins over detection.
    pub player_path: Option<String>,
    /// Last player exe seen running; used when no client is open.
    pub last_player_path: Option<String>,
    /// Open `roblox-player:` links through Windows instead of running the player directly.
    pub launch_via_protocol: bool,
    /// Saved games to pick from in the launch bar.
    pub games: Vec<GamePreset>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            place_id: 0,
            private_server_link: None,
            job_id: None,
            launch_delay_secs: 8,
            max_concurrent: 10,
            multi_instance: true,
            auto_rejoin: false,
            fps_cap: None,
            windows: WindowSettings::default(),
            ram_trim: RamTrim::default(),
            minimize_to_tray: true,
            player_path: None,
            last_player_path: None,
            launch_via_protocol: false,
            games: Vec::new(),
            singleton_names: vec![
                "ROBLOX_singletonMutex".into(),
                "ROBLOX_singletonEvent".into(),
            ],
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=120).contains(&self.launch_delay_secs) {
            return Err("launch delay must be 1–120 seconds".into());
        }
        if !(1..=40).contains(&self.max_concurrent) {
            return Err("max concurrent must be 1–40".into());
        }
        if crate::win::windows::parse_pair(&self.windows.grid).is_none() {
            return Err("grid must look like 4x3".into());
        }
        if crate::win::windows::parse_pair(&self.windows.cell).is_none() {
            return Err("cell size must look like 480x270".into());
        }
        if self.ram_trim.interval_secs < 30 {
            return Err("RAM trim interval must be at least 30 seconds".into());
        }
        if let Some(fps) = self.fps_cap {
            if !(15..=360).contains(&fps) {
                return Err("FPS cap must be 15–360".into());
            }
        }
        let mut names = std::collections::HashSet::new();
        for game in &self.games {
            let name = game.name.trim();
            if name.is_empty() {
                return Err("every game needs a name".into());
            }
            if game.place_id == 0 {
                return Err(format!("game \"{name}\" needs a Place ID"));
            }
            if !names.insert(name.to_lowercase()) {
                return Err(format!("game \"{name}\" is listed twice"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_fills_defaults() {
        let s: Settings = serde_json::from_str(r#"{"launch_delay_secs": 3}"#).unwrap();
        assert_eq!(s.launch_delay_secs, 3);
        assert_eq!(s.max_concurrent, 10);
        assert_eq!(s.windows.grid, "4x3");
    }

    #[test]
    fn dto_has_no_cookie() {
        let dto = AccountDto {
            id: 1,
            user_id: 2,
            username: "a".into(),
            display_name: "a".into(),
            alias: None,
            group: None,
            status: Status::Valid,
            run_state: RunState::Idle,
            last_checked: None,
        };
        let json = serde_json::to_string(&dto).unwrap();
        assert!(!json.to_lowercase().contains("cookie"));
        assert!(json.contains("\"runState\":\"idle\""));
    }
}

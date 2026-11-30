//! FPS cap via the in-game "Max Frame Rate" setting: `FramerateCap` in
//! %LOCALAPPDATA%\Roblox\GlobalBasicSettings_<n>.xml. Shared by every client on this PC.
//!
//! The older DFIntTaskSchedulerTargetFps flag in ClientAppSettings.json no longer works:
//! Roblox 0.748 logs "Denied local configuration for: DFIntTaskSchedulerTargetFps".

use std::path::{Path, PathBuf};

const OPEN: &str = r#"<int name="FramerateCap">"#;
const CLOSE: &str = "</int>";
/// What Roblox stores when Max Frame Rate is left at its default.
const UNCAPPED: i64 = -1;

/// Returns `xml` with FramerateCap set to `fps` (or the default when None), or None if the
/// file has no place to put it.
pub fn apply(xml: &str, fps: Option<u32>) -> Option<String> {
    let value = fps.map_or(UNCAPPED, i64::from);
    if let Some(start) = xml.find(OPEN) {
        let from = start + OPEN.len();
        let end = from + xml[from..].find(CLOSE)?;
        return Some(format!("{}{value}{}", &xml[..from], &xml[end..]));
    }
    // No FramerateCap yet: add it as the first property of the settings item.
    let at = xml.find("<Properties>")? + "<Properties>".len();
    Some(format!(
        "{}\n\t\t\t{OPEN}{value}{CLOSE}{}",
        &xml[..at],
        &xml[at..]
    ))
}

/// The player's settings file: the highest-numbered GlobalBasicSettings_<n>.xml (not the Studio one).
pub fn settings_file(roblox_dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(roblox_dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let n: u32 = name
                .strip_prefix("GlobalBasicSettings_")?
                .strip_suffix(".xml")?
                .parse()
                .ok()?;
            Some((n, e.path()))
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, path)| path)
}

pub fn roblox_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|local| Path::new(&local).join("Roblox"))
}

/// Writes the cap. Clients read it when they start; a client that exits may save its own value back.
pub fn write(roblox_dir: &Path, fps: Option<u32>) -> Result<PathBuf, String> {
    let file =
        settings_file(roblox_dir).ok_or("GlobalBasicSettings not found: open Roblox once first")?;
    let xml = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let next = apply(&xml, fps).ok_or("GlobalBasicSettings has an unexpected format")?;
    if next != xml {
        std::fs::write(&file, next).map_err(|e| e.to_string())?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<roblox>\n<Item class=\"UserGameSettings\">\n\t<Properties>\n\t\t<bool name=\"Fullscreen\">false</bool>\n\t\t<int name=\"FramerateCap\">-1</int>\n\t</Properties>\n</Item>\n</roblox>";

    #[test]
    fn sets_and_clears_the_cap() {
        let capped = apply(XML, Some(30)).unwrap();
        assert!(capped.contains(r#"<int name="FramerateCap">30</int>"#));
        assert!(capped.contains(r#"<bool name="Fullscreen">false</bool>"#));
        assert_eq!(apply(&capped, None).unwrap(), XML);
    }

    #[test]
    fn adds_the_cap_when_missing() {
        let xml = XML.replace("\t\t<int name=\"FramerateCap\">-1</int>\n", "");
        let out = apply(&xml, Some(60)).unwrap();
        assert!(out.contains(r#"<int name="FramerateCap">60</int>"#));
        assert!(apply("<roblox/>", Some(60)).is_none());
    }

    #[test]
    fn picks_the_newest_player_file() {
        let dir = std::env::temp_dir().join(format!("openblox-fps-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "GlobalBasicSettings_12.xml",
            "GlobalBasicSettings_13.xml",
            "GlobalBasicSettings_13_Studio.xml",
        ] {
            std::fs::write(dir.join(name), XML).unwrap();
        }
        let file = write(&dir, Some(45)).unwrap();
        assert!(file.ends_with("GlobalBasicSettings_13.xml"));
        assert!(std::fs::read_to_string(&file).unwrap().contains(">45<"));
        assert!(
            std::fs::read_to_string(dir.join("GlobalBasicSettings_12.xml"))
                .unwrap()
                .contains(">-1<")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

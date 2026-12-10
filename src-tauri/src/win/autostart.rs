//! Roblox adds itself to `HKCU\...\Run` with `--launch-to-tray`, so a windowless player starts at
//! every login. That process also takes the single-instance objects multi-instance needs.

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
    KEY_QUERY_VALUE, KEY_SET_VALUE, REG_EXPAND_SZ, REG_SZ,
};

use crate::error::{AppError, AppResult};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Only Roblox's own tray entry: the player exe started with `--launch-to-tray`.
fn is_roblox_tray(command: &str) -> bool {
    let command = command.to_ascii_lowercase();
    command.contains("robloxplayerbeta.exe") && command.contains("--launch-to-tray")
}

/// Deletes Roblox's tray entries from the current user's Run key. Returns the names removed.
pub fn remove_roblox_tray() -> AppResult<Vec<String>> {
    remove_matching(RUN_KEY)
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn check(err: WIN32_ERROR, what: &str) -> AppResult<()> {
    if err == ERROR_SUCCESS {
        return Ok(());
    }
    let e = windows::core::Error::from(err.to_hresult());
    Err(AppError::Invalid(format!("{what}: {}", e.message())))
}

fn remove_matching(subkey: &str) -> AppResult<Vec<String>> {
    let mut raw = HKEY::default();
    check(
        unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(subkey),
                0,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                &mut raw,
            )
        },
        "open Run key",
    )?;
    let key = Key(raw);

    // Collect first: deleting while enumerating shifts the indexes.
    let mut doomed = Vec::new();
    for index in 0.. {
        let mut name = vec![0u16; 16_384];
        let mut name_len = name.len() as u32;
        // u16 buffer: string values are UTF-16, and the API counts bytes.
        let mut data = vec![0u16; 32 * 1024];
        let mut data_len = (data.len() * 2) as u32;
        let mut kind = 0u32;
        let err = unsafe {
            RegEnumValueW(
                key.0,
                index,
                PWSTR(name.as_mut_ptr()),
                &mut name_len,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr().cast()),
                Some(&mut data_len),
            )
        };
        if err == ERROR_NO_MORE_ITEMS {
            break;
        }
        if err != ERROR_SUCCESS {
            continue; // a value too large for the buffer is not Roblox's
        }
        if kind != REG_SZ.0 && kind != REG_EXPAND_SZ.0 {
            continue;
        }
        let value = &data[..data_len as usize / 2];
        let value = value.split(|&c| c == 0).next().unwrap_or_default();
        if is_roblox_tray(&String::from_utf16_lossy(value)) {
            doomed.push(String::from_utf16_lossy(&name[..name_len as usize]));
        }
    }

    for name in &doomed {
        check(
            unsafe { RegDeleteValueW(key.0, &HSTRING::from(name.as_str())) },
            "delete Run entry",
        )?;
    }
    Ok(doomed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{
        RegCreateKeyW, RegDeleteKeyW, RegGetValueW, RegSetValueExW, RRF_RT_REG_SZ,
    };

    #[test]
    fn matches_only_the_tray_player() {
        assert!(is_roblox_tray(
            r#""C:\Users\a\AppData\Local\Roblox\Versions\version-1\RobloxPlayerBeta.exe" --launch-to-tray"#
        ));
        assert!(!is_roblox_tray(
            r#""C:\...\RobloxPlayerBeta.exe" roblox-player:1+launchmode:play"#
        ));
        assert!(!is_roblox_tray(
            r#""C:\Program Files (x86)\Steam\steam.exe" -silent"#
        ));
    }

    fn set(key: HKEY, name: &str, value: &str) {
        let bytes: Vec<u8> = value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        let err = unsafe { RegSetValueExW(key, &HSTRING::from(name), 0, REG_SZ, Some(&bytes)) };
        assert_eq!(err, ERROR_SUCCESS);
    }

    fn exists(subkey: &str, name: &str) -> bool {
        let err = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(subkey),
                &HSTRING::from(name),
                RRF_RT_REG_SZ,
                None,
                None,
                None,
            )
        };
        err == ERROR_SUCCESS
    }

    #[test]
    fn removes_tray_entry_and_keeps_others() {
        let subkey = format!(r"Software\OpenBloxTest_autostart_{}", std::process::id());
        let mut raw = HKEY::default();
        assert_eq!(
            unsafe { RegCreateKeyW(HKEY_CURRENT_USER, &HSTRING::from(subkey.as_str()), &mut raw) },
            ERROR_SUCCESS
        );
        let key = Key(raw);
        set(
            key.0,
            "RobloxPlayerBeta",
            r#""C:\r\RobloxPlayerBeta.exe" --launch-to-tray"#,
        );
        set(key.0, "Steam", r#""C:\steam.exe" -silent"#);

        let removed = remove_matching(&subkey).unwrap();

        assert_eq!(removed, vec!["RobloxPlayerBeta".to_string()]);
        assert!(!exists(&subkey, "RobloxPlayerBeta"));
        assert!(exists(&subkey, "Steam"));
        drop(key);
        unsafe {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(subkey.as_str()));
        }
    }
}

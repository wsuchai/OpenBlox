//! Trim Roblox working sets (F12). Pages come back on demand; this only lowers resident RAM.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
};

/// Returns how many processes were trimmed.
pub fn trim(pids: &[u32]) -> usize {
    pids.iter()
        .filter(|&&pid| unsafe {
            let Ok(h) = OpenProcess(
                PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            ) else {
                return false;
            };
            let ok = K32EmptyWorkingSet(h).as_bool();
            let _ = CloseHandle(h);
            ok
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_own_process_and_skips_missing() {
        assert_eq!(trim(&[std::process::id()]), 1);
        assert_eq!(trim(&[u32::MAX]), 0);
    }
}

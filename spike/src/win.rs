use anyhow::{bail, Result};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const MUTEX_NAME: &str = "ROBLOX_singletonMutex";
const EVENT_NAME: &str = "ROBLOX_singletonEvent";

/// Holds Roblox's single-instance objects so each new client thinks it is the first.
/// Released on drop.
pub struct SingletonGuard {
    handles: Vec<HANDLE>,
    pub held: Vec<&'static str>,
    pub roblox_already_running: bool,
}

impl SingletonGuard {
    pub fn acquire(with_event: bool) -> Result<Self> {
        let mut guard = SingletonGuard { handles: Vec::new(), held: Vec::new(), roblox_already_running: false };

        let mutex = unsafe { CreateMutexW(None, true, &HSTRING::from(MUTEX_NAME))? };
        guard.roblox_already_running |= unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        guard.handles.push(mutex);
        guard.held.push(MUTEX_NAME);

        if with_event {
            let event = unsafe { CreateEventW(None, true, false, &HSTRING::from(EVENT_NAME))? };
            guard.roblox_already_running |= unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            guard.handles.push(event);
            guard.held.push(EVENT_NAME);
        }
        Ok(guard)
    }
}

impl Drop for SingletonGuard {
    fn drop(&mut self) {
        for h in self.handles.drain(..) {
            let _ = unsafe { CloseHandle(h) };
        }
    }
}

/// Opens a URI with its registered handler, like clicking a link.
pub fn open_uri(uri: &str) -> Result<()> {
    let result = unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(uri), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
    };
    // ShellExecuteW reports success as a value greater than 32.
    if result.0 as isize <= 32 {
        bail!("ShellExecuteW failed ({})", result.0 as isize);
    }
    Ok(())
}

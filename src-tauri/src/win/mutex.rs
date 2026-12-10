//! Holds Roblox's single-instance kernel objects so every new client believes it is the first.
//! Names come from settings (`singleton_names`) since Roblox can change them.

use windows::core::HSTRING;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_INVALID_HANDLE, HANDLE,
};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW};

use crate::error::{AppError, AppResult};

struct Owned(HANDLE);

// A kernel handle is just an index into the process handle table; any thread may close it.
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}

impl Drop for Owned {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub struct SingletonGuard {
    _handles: Vec<Owned>,
}

pub enum Acquire {
    Held(SingletonGuard),
    /// Another process (a running Roblox) already owns at least one object. Nothing is held.
    RobloxRunning,
}

/// Names ending in "Event" are created as events, everything else as mutexes (matches what Roblox uses).
pub fn acquire(names: &[String]) -> AppResult<Acquire> {
    let mut handles = Vec::with_capacity(names.len());
    let mut existed = false;
    for name in names {
        let h = HSTRING::from(name.as_str());
        let created = if name.ends_with("Event") {
            unsafe { CreateEventW(None, true, false, &h) }
        } else {
            unsafe { CreateMutexW(None, true, &h) }
        };
        let handle = match created {
            Ok(handle) => handle,
            // The name exists as another object type: a multi-instance tool (e.g. Potassium) made
            // a mutex called ROBLOX_singletonEvent. Roblox's own check fails on it the same way,
            // so the name is already neutralised and there is nothing to hold.
            Err(e) if e.code() == ERROR_INVALID_HANDLE.to_hresult() => {
                tracing::info!(name = %name, "singleton name taken as another type; already bypassed");
                continue;
            }
            Err(e) => {
                return Err(AppError::Invalid(format!(
                    "could not create {name}: {}",
                    e.message()
                )))
            }
        };
        existed |= unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        handles.push(Owned(handle));
    }
    if existed {
        return Ok(Acquire::RobloxRunning); // handles drop here
    }
    Ok(Acquire::Held(SingletonGuard { _handles: handles }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_sees_first() {
        let names = vec![
            format!("openblox_test_mutex_{}", std::process::id()),
            format!("openblox_test_{}_Event", std::process::id()),
        ];
        let Acquire::Held(guard) = acquire(&names).unwrap() else {
            panic!("first acquire should hold")
        };
        assert!(matches!(acquire(&names).unwrap(), Acquire::RobloxRunning));
        drop(guard);
        assert!(matches!(acquire(&names).unwrap(), Acquire::Held(_)));
    }

    #[test]
    fn event_name_taken_as_mutex_counts_as_held() {
        let name = format!("openblox_test_clash_{}_Event", std::process::id());
        let h = HSTRING::from(name.as_str());
        let other = Owned(unsafe { CreateMutexW(None, true, &h) }.unwrap());
        assert!(matches!(acquire(&[name]).unwrap(), Acquire::Held(_)));
        drop(other);
    }
}

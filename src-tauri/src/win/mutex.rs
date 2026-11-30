//! Holds Roblox's single-instance kernel objects so every new client believes it is the first.
//! Names come from settings (`singleton_names`) since Roblox can change them.

use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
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
    /// Another process (a Roblox client or another launcher) already has at least one object. Nothing is held.
    HeldElsewhere,
}

/// Names ending in "Event" are created as events, everything else as mutexes (matches what Roblox uses).
pub fn acquire(names: &[String]) -> AppResult<Acquire> {
    let mut handles = Vec::with_capacity(names.len());
    let mut existed = false;
    for name in names {
        let h = HSTRING::from(name.as_str());
        let handle = if name.ends_with("Event") {
            unsafe { CreateEventW(None, true, false, &h) }
        } else {
            unsafe { CreateMutexW(None, true, &h) }
        }
        .map_err(|e| AppError::Invalid(format!("could not create {name}: {}", e.message())))?;
        existed |= unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        handles.push(Owned(handle));
    }
    if existed {
        return Ok(Acquire::HeldElsewhere); // handles drop here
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
        assert!(matches!(acquire(&names).unwrap(), Acquire::HeldElsewhere));
        drop(guard);
        assert!(matches!(acquire(&names).unwrap(), Acquire::Held(_)));
    }
}

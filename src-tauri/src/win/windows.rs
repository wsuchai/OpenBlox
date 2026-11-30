//! Arrange Roblox windows into a grid (F11).

use std::collections::HashMap;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, TRUE};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetWindowPos, ShowWindow, SystemParametersInfoW, SPI_GETWORKAREA,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// "4x3" → (4, 3). Both parts must be ≥ 1.
pub fn parse_pair(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.trim().split_once(['x', 'X'])?;
    let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a >= 1 && b >= 1).then_some((a, b))
}

/// Top-left of slot `i` in a cols×rows grid of w×h cells starting at (ox, oy). Wraps after a full grid.
pub fn cell_origin(
    i: usize,
    (cols, rows): (u32, u32),
    (w, h): (u32, u32),
    (ox, oy): (i32, i32),
) -> (i32, i32) {
    let i = i as u32 % (cols * rows);
    (ox + ((i % cols) * w) as i32, oy + ((i / cols) * h) as i32)
}

/// The main (visible, titled) top-level window of each process.
fn main_windows() -> HashMap<u32, HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, lp: LPARAM) -> BOOL {
        let map = &mut *(lp.0 as *mut HashMap<u32, HWND>);
        if IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            map.entry(pid).or_insert(hwnd);
        }
        TRUE
    }
    let mut map: HashMap<u32, HWND> = HashMap::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut map as *mut _ as isize));
    }
    map
}

fn work_area_origin() -> (i32, i32) {
    let mut r = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_ok() {
        (r.left, r.top)
    } else {
        (0, 0)
    }
}

/// Sizes `hwnd` to `cell` at the origin and returns the size Windows actually gave it, if larger.
fn grow_to_actual(hwnd: HWND, cell: (u32, u32), (ox, oy): (i32, i32)) -> (u32, u32) {
    let mut r = RECT::default();
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            ox,
            oy,
            cell.0 as i32,
            cell.1 as i32,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        if GetWindowRect(hwnd, &mut r).is_err() {
            return cell;
        }
    }
    let (w, h) = (
        (r.right - r.left).max(0) as u32,
        (r.bottom - r.top).max(0) as u32,
    );
    (cell.0.max(w), cell.1.max(h))
}

/// Places the windows of `pids` (in order) on the grid. Returns how many windows were found and moved.
///
/// Roblox enforces a minimum window size (about 816×638 on the dev machine), so a smaller cell is
/// clamped by Roblox. The grid step grows to the real size of the windows to keep them from overlapping.
pub fn arrange(pids: &[u32], grid: (u32, u32), cell: (u32, u32)) -> usize {
    let windows = main_windows();
    let origin = work_area_origin();
    let mut step = cell;
    let mut moved = 0;
    for &pid in pids {
        let Some(&hwnd) = windows.get(&pid) else {
            continue;
        };
        if moved == 0 {
            step = grow_to_actual(hwnd, cell, origin);
        }
        let (x, y) = cell_origin(moved, grid, step, origin);
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            if SetWindowPos(
                hwnd,
                HWND::default(),
                x,
                y,
                cell.0 as i32,
                cell.1 as i32,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .is_ok()
            {
                moved += 1;
            }
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pairs() {
        assert_eq!(parse_pair("4x3"), Some((4, 3)));
        assert_eq!(parse_pair(" 480 X 270 "), Some((480, 270)));
        assert_eq!(parse_pair("0x3"), None);
        assert_eq!(parse_pair("4by3"), None);
    }

    #[test]
    fn grid_positions_wrap() {
        let g = (2, 2);
        let c = (100, 50);
        let o = (10, 20);
        assert_eq!(cell_origin(0, g, c, o), (10, 20));
        assert_eq!(cell_origin(1, g, c, o), (110, 20));
        assert_eq!(cell_origin(2, g, c, o), (10, 70));
        assert_eq!(cell_origin(3, g, c, o), (110, 70));
        assert_eq!(
            cell_origin(4, g, c, o),
            (10, 20),
            "fifth window wraps to the first cell"
        );
    }

    #[test]
    fn enumerates_some_windows_without_crashing() {
        // Smoke test against the real desktop; there may be zero windows on CI.
        let _ = main_windows();
        let _ = work_area_origin();
        assert_eq!(arrange(&[u32::MAX], (1, 1), (10, 10)), 0);
    }
}

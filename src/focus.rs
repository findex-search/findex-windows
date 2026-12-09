//! Bringing the running search window to the front when the hotkey is pressed again, instead of
//! opening a second one. The `unsafe` here is two Win32 calls: enumerating top-level windows and
//! focusing one. The tray may take the foreground because it just received the hotkey input.
#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};

/// What the enumeration looks for and found.
struct Search {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` is the `&mut Search` passed to `EnumWindows` below, alive for the call.
    let search = unsafe { &mut *(lparam as *mut Search) };
    let mut pid = 0u32;
    // SAFETY: `hwnd` comes from the enumeration; `pid` is a valid out pointer.
    unsafe { GetWindowThreadProcessId(hwnd, &raw mut pid) };
    // SAFETY: `hwnd` is a live top-level window during the enumeration.
    if pid == search.pid && unsafe { IsWindowVisible(hwnd) } != 0 {
        search.found = hwnd;
        return 0; // stop
    }
    1
}

/// Brings the visible window of process `pid` to the front; false when it has none.
pub fn bring_to_front(pid: u32) -> bool {
    let mut search = Search {
        pid,
        found: std::ptr::null_mut(),
    };
    // SAFETY: `visit` only touches `search` through the pointer, which outlives the call.
    unsafe { EnumWindows(Some(visit), &raw mut search as LPARAM) };
    if search.found.is_null() {
        return false;
    }
    // SAFETY: `found` is a window handle obtained just above.
    unsafe {
        if IsIconic(search.found) != 0 {
            ShowWindow(search.found, SW_RESTORE);
        }
        SetForegroundWindow(search.found) != 0
    }
}

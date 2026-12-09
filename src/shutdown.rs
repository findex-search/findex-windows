//! Holding off Windows shutdown while the Agent is busy. The only `unsafe` in the app: window
//! subclassing to answer `WM_QUERYENDSESSION`, and the shutdown block reason.
//!
//! While a sync or Transfer runs (and the user hasn't opted out), the app refuses
//! `WM_QUERYENDSESSION` and registers a reason, so Windows lists findex on its shutdown screen
//! ("findex is finishing a sync") where the user can still shut down anyway. After the hold limit,
//! or when the work ends, shutdown goes ahead.
#![allow(unsafe_code)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_QUERYENDSESSION;

static HOLD: AtomicBool = AtomicBool::new(false);
static MAX_SECS: AtomicU64 = AtomicU64::new(120);
/// When the first refused shutdown request arrived (the hold limit counts from it).
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether a shutdown may proceed now; records the start of a hold.
fn may_shut_down() -> bool {
    if !HOLD.load(Ordering::SeqCst) {
        return true;
    }
    let Ok(mut since) = SINCE.lock() else {
        return true;
    };
    let started = *since.get_or_insert_with(Instant::now);
    started.elapsed() >= Duration::from_secs(MAX_SECS.load(Ordering::SeqCst))
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if msg == WM_QUERYENDSESSION && !may_shut_down() {
        return 0; // FALSE: not yet
    }
    // SAFETY: forwards the message unchanged to the next handler of this subclassed window.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Hooks `WM_QUERYENDSESSION` on `hwnd` (a window owned by this thread).
pub fn install(hwnd: isize) -> bool {
    // SAFETY: `hwnd` is a live window created by this process's UI thread, which also calls
    // this; `subclass` matches SUBCLASSPROC and stays valid for the program's life.
    unsafe { SetWindowSubclass(hwnd as HWND, Some(subclass), 1, 0) != 0 }
}

/// Holds off shutdown (`busy`) or allows it again, with `reason` shown by Windows.
pub fn set(hwnd: isize, busy: bool, max_secs: u64, reason: &str) {
    MAX_SECS.store(max_secs, Ordering::SeqCst);
    let was = HOLD.swap(busy, Ordering::SeqCst);
    if busy {
        let text: Vec<u16> = reason.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `hwnd` is our live window; `text` is NUL-terminated and outlives the call.
        unsafe {
            ShutdownBlockReasonCreate(hwnd as HWND, text.as_ptr());
        }
    } else if was {
        if let Ok(mut since) = SINCE.lock() {
            *since = None;
        }
        // SAFETY: `hwnd` is our live window.
        unsafe {
            ShutdownBlockReasonDestroy(hwnd as HWND);
        }
    }
}

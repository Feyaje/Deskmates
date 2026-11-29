//! Finding and focusing the window an agent runs in (Windows only).
//!
//! A hook runs as a child of the agent (deskmates.exe <- shell <- claude.exe
//! <- terminal or editor). Walking up the parent processes, the first one with
//! a visible top-level window is where the user talks to the agent: Windows
//! Terminal, VS Code, the Claude app... Its handle travels with the event, so
//! clicking the pet brings that window to the front. Other systems: no-op.

/// Handle of the window the current process was started from, if any.
#[cfg(windows)]
pub fn agent_window() -> Option<u64> {
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };

    // pid -> parent pid for every process.
    let mut parents = HashMap::new();
    // SAFETY: plain Toolhelp snapshot walk; the entry struct is sized before use
    // and the handle is closed at the end.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    let mut pid = std::process::id();
    for _ in 0..16 {
        pid = *parents.get(&pid)?;
        if pid == 0 {
            return None;
        }
        if let Some(hwnd) = visible_window_of(pid) {
            return Some(hwnd as usize as u64);
        }
    }
    None
}

#[cfg(windows)]
fn visible_window_of(pid: u32) -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER,
    };

    struct Search {
        pid: u32,
        found: HWND,
    }

    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the &mut Search passed to EnumWindows below.
        let search = unsafe { &mut *(data as *mut Search) };
        let mut owner_pid = 0u32;
        // SAFETY: read-only window queries on a handle EnumWindows gave us.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut owner_pid);
            if owner_pid == search.pid
                && IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER).is_null()
                && GetWindowTextLengthW(hwnd) > 0
            {
                search.found = hwnd;
                return 0; // stop
            }
        }
        1
    }

    let mut search = Search { pid, found: std::ptr::null_mut() };
    // SAFETY: the callback only touches `search`, which outlives the call.
    unsafe { EnumWindows(Some(each), &mut search as *mut Search as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}

/// Brings a window to the front (restoring it if minimised). False when the
/// handle is not a visible window any more.
#[cfg(windows)]
pub fn focus(handle: u64) -> bool {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
        SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let hwnd = handle as usize as HWND;
    // SAFETY: the handle is checked with IsWindow before it is used; these calls
    // do not touch memory. The click went to the WebView's own process, so this
    // thread borrows the input state of the foreground window (the pet) for the
    // switch, which Windows allows, and gives it back right after.
    unsafe {
        if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        let me = GetCurrentThreadId();
        let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut());
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, 1) != 0;
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        if attached {
            AttachThreadInput(me, fg_thread, 0);
        }
        GetForegroundWindow() == hwnd
    }
}

#[cfg(windows)]
pub fn is_foreground(handle: u64) -> bool {
    // SAFETY: only compares handles.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as usize as u64 == handle }
}

#[cfg(windows)]
pub fn exists(handle: u64) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};
    let hwnd = handle as usize as windows_sys::Win32::Foundation::HWND;
    // SAFETY: IsWindow accepts any value.
    unsafe { IsWindow(hwnd) != 0 && IsWindowVisible(hwnd) != 0 }
}

/// Puts a window back at the top of the "always on top" band without
/// activating it. The taskbar is in that band too and moves itself up whenever
/// it is clicked or shows a flyout, hiding the pet's legs that hang over it.
#[cfg(windows)]
pub fn raise_topmost(handle: u64) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    };
    let hwnd = handle as usize as windows_sys::Win32::Foundation::HWND;
    // SAFETY: z-order change only; an invalid handle just makes the call fail.
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}

#[cfg(not(windows))]
pub fn raise_topmost(_handle: u64) {}

#[cfg(not(windows))]
pub fn is_foreground(_handle: u64) -> bool {
    false
}

#[cfg(not(windows))]
pub fn exists(_handle: u64) -> bool {
    false
}

#[cfg(not(windows))]
pub fn agent_window() -> Option<u64> {
    None
}

#[cfg(not(windows))]
pub fn focus(_handle: u64) -> bool {
    false
}

/// Adds `deskmates_window` to a hook's JSON body so the event knows where the
/// agent runs. Bodies that are not JSON objects are left alone.
pub fn tag_body(body: &str, window: Option<u64>) -> String {
    let Some(window) = window else { return body.to_string() };
    match serde_json::from_str::<serde_json::Value>(body.trim_start_matches('\u{feff}')) {
        Ok(serde_json::Value::Object(mut map)) => {
            map.insert("deskmates_window".into(), window.into());
            serde_json::Value::Object(map).to_string()
        }
        _ => body.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_json_objects_only() {
        assert_eq!(tag_body(r#"{"a":1}"#, Some(42)), r#"{"a":1,"deskmates_window":42}"#);
        assert_eq!(tag_body(r#"{"a":1}"#, None), r#"{"a":1}"#);
        assert_eq!(tag_body("not json", Some(42)), "not json");
        assert_eq!(tag_body("[1]", Some(42)), "[1]");
    }

    #[test]
    fn a_closed_window_is_not_focused() {
        assert!(!focus(0));
    }
}

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, TRUE};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, SetFocus, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_CONTROL, VK_ESCAPE, VK_V,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetDlgCtrlID, GetForegroundWindow,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SendMessageW, SetForegroundWindow,
    ShowWindow, CB_GETCOUNT, CB_GETLBTEXT, CB_SETCURSEL, CBN_SELCHANGE, SW_RESTORE, WM_COMMAND,
    WM_GETTEXT,
};

const CF_UNICODETEXT: u32 = 13;

pub fn is_escape_pressed() -> bool {
    unsafe { (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0 }
}

pub fn check_abort(cancel_flag: &AtomicBool) -> bool {
    if cancel_flag.load(Ordering::Relaxed) || is_escape_pressed() {
        cancel_flag.store(true, Ordering::Relaxed);
        true
    } else {
        false
    }
}

pub fn get_window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    OsString::from_wide(&buf[..len as usize])
        .to_string_lossy()
        .to_string()
}

pub fn get_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    OsString::from_wide(&buf[..len as usize])
        .to_string_lossy()
        .to_string()
}

pub fn find_indesign_hwnd() -> Option<HWND> {
    struct SearchCtx {
        found: HWND,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return TRUE;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return TRUE;
        }
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if hproc != 0 {
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(hproc);
            if ok != 0 && size > 0 {
                let exe = OsString::from_wide(&buf[..size as usize])
                    .to_string_lossy()
                    .to_ascii_lowercase();
                if exe.ends_with("indesign.exe") {
                    let ctx = &mut *(lparam as *mut SearchCtx);
                    ctx.found = hwnd;
                    return 0; // stop enumeration
                }
            }
        }
        TRUE
    }

    let mut ctx = SearchCtx { found: 0 };
    unsafe {
        EnumWindows(Some(enum_proc), &mut ctx as *mut SearchCtx as LPARAM);
    }
    if ctx.found != 0 {
        Some(ctx.found)
    } else {
        None
    }
}

pub fn activate_window(hwnd: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if fg != 0 {
            GetWindowThreadProcessId(fg, std::ptr::null_mut())
        } else {
            0
        };
        let target_tid = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());

        if fg_tid != 0 && fg_tid != cur_tid {
            AttachThreadInput(cur_tid, fg_tid, 1);
        }
        if target_tid != 0 && target_tid != cur_tid {
            AttachThreadInput(cur_tid, target_tid, 1);
        }

        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);

        if target_tid != 0 && target_tid != cur_tid {
            AttachThreadInput(cur_tid, target_tid, 0);
        }
        if fg_tid != 0 && fg_tid != cur_tid {
            AttachThreadInput(cur_tid, fg_tid, 0);
        }
    }
}

pub fn wait_for_active_window_title(
    title_substr: &str,
    timeout: Duration,
    cancel_flag: &AtomicBool,
) -> Option<HWND> {
    let needle = title_substr.to_ascii_lowercase();
    let start = Instant::now();
    while start.elapsed() < timeout {
        if check_abort(cancel_flag) {
            return None;
        }
        let fg = unsafe { GetForegroundWindow() };
        if fg != 0 {
            let title = get_window_title(fg).to_ascii_lowercase();
            if title.contains(&needle) {
                return Some(fg);
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
    None
}

fn make_vk_input(vk: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if key_up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

pub fn send_key(vk: u16) {
    let inputs = [make_vk_input(vk, false), make_vk_input(vk, true)];
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

pub fn send_chord(modifier_vk: u16, key_vk: u16) {
    let inputs = [
        make_vk_input(modifier_vk, false),
        make_vk_input(key_vk, false),
        make_vk_input(key_vk, true),
        make_vk_input(modifier_vk, true),
    ];
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

pub fn send_unicode_text(text: &str) {
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    if !inputs.is_empty() {
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }
}

fn enum_child_hwnds(parent: HWND) -> Vec<HWND> {
    unsafe extern "system" fn proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam as *mut Vec<HWND>);
        list.push(hwnd);
        TRUE
    }
    let mut list = Vec::new();
    unsafe {
        EnumChildWindows(parent, Some(proc), &mut list as *mut Vec<HWND> as LPARAM);
    }
    list
}

/// Searches all ComboBox children of `parent` for an item satisfying `matcher`.
/// If found, selects it with `CB_SETCURSEL` + `WM_COMMAND(CBN_SELCHANGE)` and returns the matched text.
pub fn select_combobox_item_matching<F>(parent: HWND, matcher: F) -> Option<String>
where
    F: Fn(&str) -> bool,
{
    for child in enum_child_hwnds(parent) {
        let cls = get_class_name(child).to_ascii_lowercase();
        if !cls.contains("combobox") {
            continue;
        }
        let count = unsafe { SendMessageW(child, CB_GETCOUNT, 0, 0) };
        if count <= 0 {
            continue;
        }
        for idx in 0..count {
            let mut buf = [0u16; 512];
            let len = unsafe {
                SendMessageW(
                    child,
                    CB_GETLBTEXT,
                    idx as usize,
                    buf.as_mut_ptr() as isize,
                )
            };
            if len <= 0 {
                continue;
            }
            let item = OsString::from_wide(&buf[..len as usize])
                .to_string_lossy()
                .to_string();
            if matcher(&item) {
                unsafe {
                    SendMessageW(child, CB_SETCURSEL, idx as usize, 0);
                    let ctrl_id = GetDlgCtrlID(child) as usize;
                    let wparam = ((CBN_SELCHANGE as usize) << 16) | (ctrl_id & 0xFFFF);
                    SendMessageW(parent, WM_COMMAND, wparam, child);
                }
                return Some(item);
            }
        }
    }
    None
}

fn get_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(0) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let result = if h != 0 {
            let ptr = GlobalLock(h as *mut _) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = OsString::from_wide(slice).to_string_lossy().to_string();
                GlobalUnlock(h as *mut _);
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        CloseClipboard();
        result
    }
}

fn set_clipboard_text(text: &str) -> bool {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    let byte_len = wide.len() * 2;
    unsafe {
        if OpenClipboard(0) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            GlobalUnlock(hmem);
            SetClipboardData(CF_UNICODETEXT, hmem as isize);
        }
        CloseClipboard();
        true
    }
}

/// Focuses `TLMDFileOpenEdit` child control and pastes `path_str` while preserving original clipboard.
pub fn paste_into_lmd_file_edit(parent: HWND, path_str: &str) -> bool {
    let saved_clip = get_clipboard_text();
    let target = enum_child_hwnds(parent)
        .into_iter()
        .find(|&h| get_class_name(h).contains("TLMDFileOpenEdit"));

    if let Some(edit_hwnd) = target {
        unsafe {
            SetFocus(edit_hwnd);
        }
        thread::sleep(Duration::from_millis(80));
        if set_clipboard_text(path_str) {
            send_chord(VK_CONTROL, VK_V);
            thread::sleep(Duration::from_millis(120));
        } else {
            send_unicode_text(path_str);
        }
        if let Some(orig) = saved_clip {
            let _ = set_clipboard_text(&orig);
        }
        true
    } else {
        // Fallback: paste directly into currently focused control
        if set_clipboard_text(path_str) {
            send_chord(VK_CONTROL, VK_V);
            thread::sleep(Duration::from_millis(120));
        }
        if let Some(orig) = saved_clip {
            let _ = set_clipboard_text(&orig);
        }
        false
    }
}

/// Checks if any child control inside `hwnd` contains `needle` (case-insensitive).
pub fn window_contains_text(hwnd: HWND, needle: &str) -> bool {
    let low = needle.to_ascii_lowercase();
    if get_window_title(hwnd).to_ascii_lowercase().contains(&low) {
        return true;
    }
    for child in enum_child_hwnds(hwnd) {
        let mut buf = [0u16; 512];
        let len = unsafe { SendMessageW(child, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize) };
        if len > 0 {
            let txt = OsString::from_wide(&buf[..len as usize])
                .to_string_lossy()
                .to_ascii_lowercase();
            if txt.contains(&low) {
                return true;
            }
        }
    }
    false
}

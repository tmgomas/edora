use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, VK_F4};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

/// Spawns a lightweight Win32 message-loop thread listening for global `F4`.
/// Sets `triggered` to `true` whenever `F4` is pressed.
pub fn spawn_f4_hotkey_listener(triggered: Arc<AtomicBool>) {
    thread::spawn(move || unsafe {
        const HOTKEY_ID: i32 = 1;
        if RegisterHotKey(0, HOTKEY_ID, 0, VK_F4 as u32) == 0 {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            if msg.message == WM_HOTKEY && msg.wParam as i32 == HOTKEY_ID {
                triggered.store(true, Ordering::Relaxed);
            }
        }
        UnregisterHotKey(0, HOTKEY_ID);
    });
}

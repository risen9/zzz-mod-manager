//! Auto reload: press F10 in the game after mods change, so a toggle shows in
//! game without alt-tabbing. 3DMigoto only reads keys while the game window is
//! in front, so the game is brought forward for a moment, F10 is sent, and
//! focus goes back to whatever had it. Opt-in (Settings), because sending
//! keys to another program can look suspicious to some antivirus tools.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Reload once mods stop changing for a moment (a profile switch toggles many).
pub fn schedule() {
    let g = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if GENERATION.load(Ordering::SeqCst) == g {
            tauri::async_runtime::spawn_blocking(|| {
                if let Err(e) = reload_now() {
                    log::warn!("auto reload: {e}");
                }
            });
        }
    });
}

/// True when the game window was found and F10 sent.
#[cfg(windows)]
pub fn reload_now() -> Result<bool, String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_F10};
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetForegroundWindow, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};

    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe {
        let class = wide("UnityWndClass");
        let title = wide("ZenlessZoneZero");
        let mut game = FindWindowW(class.as_ptr(), title.as_ptr());
        if game.is_null() {
            game = FindWindowW(std::ptr::null(), title.as_ptr());
        }
        if game.is_null() {
            return Ok(false); // game not running
        }
        let previous = GetForegroundWindow();
        if IsIconic(game) != 0 {
            ShowWindow(game, SW_RESTORE);
        }
        SetForegroundWindow(game);
        std::thread::sleep(Duration::from_millis(150));
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_F10, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        };
        let down = [key(0)];
        SendInput(1, down.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        std::thread::sleep(Duration::from_millis(60));
        let up = [key(KEYEVENTF_KEYUP)];
        SendInput(1, up.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        std::thread::sleep(Duration::from_millis(150));
        if !previous.is_null() && previous != game {
            SetForegroundWindow(previous);
        }
    }
    Ok(true)
}

#[cfg(not(windows))]
pub fn reload_now() -> Result<bool, String> {
    Ok(false)
}

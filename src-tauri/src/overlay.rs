//! The in-game hotkey overlay: a transparent, click-through, always-on-top
//! window over the game that lists the hotkeys of every enabled mod.
//!
//! The window is created when the overlay is shown and closed when it's
//! hidden, so nothing sits over the game the rest of the time. It's built
//! unfocused and non-focusable, so showing it never takes focus (or the
//! mouse) away from the game.

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";
pub const DEFAULT_HOTKEY: &str = "Ctrl+Shift+KeyH";

/// Never call this on the main thread (an event handler, a sync command or
/// run_on_main_thread): on Windows, building a webview there deadlocks the
/// event loop, which leaves the app looking alive while every command hangs.
pub fn toggle(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        w.destroy().ok();
        return;
    }
    if let Err(e) = show(app) {
        log::error!("couldn't open the hotkey overlay: {e}");
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        w.destroy().ok();
    }
}

/// Cover the monitor the mouse is on (the game's, since games keep the
/// cursor), falling back to the primary monitor.
fn target_monitor(app: &AppHandle) -> Option<tauri::Monitor> {
    app.cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

fn show(app: &AppHandle) -> tauri::Result<()> {
    let mon = target_monitor(app);
    let (pos, size, scale) = match &mon {
        Some(m) => (*m.position(), *m.size(), m.scale_factor()),
        None => (PhysicalPosition::new(0, 0), PhysicalSize::new(1920, 1080), 1.0),
    };
    let w = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html#overlay".into()))
        .title("ZZZ Mod Hotkeys")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .position(pos.x as f64 / scale, pos.y as f64 / scale)
        .inner_size(size.width as f64 / scale, size.height as f64 / scale)
        .visible(true)
        .build()?;
    // Exact placement on mixed-DPI setups; these moves never activate.
    w.set_position(pos).ok();
    w.set_size(size).ok();
    // Clicks go straight through to the game.
    w.set_ignore_cursor_events(true).ok();
    Ok(())
}

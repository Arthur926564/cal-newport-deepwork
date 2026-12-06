//! The mini window: a small timer that stays with you while you work in other windows.
//!
//! It shows during a session whenever the main window isn't in front, and hides when you
//! come back to it or the session ends. You can also toggle it by hand (`M`, the tray,
//! `deepwork --mini`); that choice holds until the session ends.
//!
//! Staying on top and on every workspace is up to the window manager: Tauri asks for it
//! (works on X11, macOS, Windows), Wayland compositors need rules (README, Hyprland).

use std::sync::Mutex;

use deepwork_core::{sessions, settings};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::state::{now_ms, AppState};

pub const LABEL: &str = "mini";
/// Stable title so compositor rules can match it.
pub const TITLE: &str = "Deep Work mini";

#[derive(Debug, Default)]
pub struct Mini {
    /// Set by a manual toggle; cleared when the session ends.
    manual: Option<bool>,
    main_focused: bool,
}

pub static STATE: Mutex<Mini> = Mutex::new(Mini {
    manual: None,
    main_focused: true,
});

fn lock() -> std::sync::MutexGuard<'static, Mini> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Pure decision, unit-tested below.
pub fn should_show(
    session_open: bool,
    main_in_front: bool,
    enabled: bool,
    manual: Option<bool>,
) -> bool {
    session_open && manual.unwrap_or(enabled && !main_in_front)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(TITLE)
        // Not `.resizable(false)`: GTK would then pin the window to WebKit's natural size,
        // 200 px tall, whatever size is asked for. It has no frame to resize it by anyway.
        .inner_size(320.0, 48.0)
        .decorations(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .focused(false)
        // Clicking its buttons must not pull keyboard focus away from your work.
        .focusable(false)
        .visible(false)
        .build()?;
    Ok(())
}

fn main_in_front(app: &AppHandle) -> bool {
    let Some(main) = app.get_webview_window("main") else {
        return false;
    };
    main.is_visible().unwrap_or(false)
        && !main.is_minimized().unwrap_or(false)
        && lock().main_focused
}

/// Bring the mini window in line with the session and the main window. Cheap; called on
/// every tick and after anything that may change the answer.
pub fn sync(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    // Window events can arrive before setup has registered the state.
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let (open, enabled) = {
        let db = state.db();
        let open = sessions::current(&db, now_ms()).ok().flatten().is_some();
        let enabled = settings::load(db.conn())
            .map(|s| s.mini_window)
            .unwrap_or(true);
        (open, enabled)
    };
    if !open {
        lock().manual = None;
    }
    let show = should_show(open, main_in_front(app), enabled, lock().manual);
    if show != window.is_visible().unwrap_or(false) {
        let _ = if show { window.show() } else { window.hide() };
    }
}

pub fn set_main_focused(app: &AppHandle, focused: bool) {
    lock().main_focused = focused;
    sync(app);
}

/// Manual toggle; returns whether it is now shown.
pub fn toggle(app: &AppHandle) -> bool {
    let visible = app
        .get_webview_window(LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);
    lock().manual = Some(!visible);
    sync(app);
    is_visible(app)
}

/// Closing the mini window (e.g. a compositor keybind) hides it for this session.
pub fn hide_for_session(app: &AppHandle) {
    lock().manual = Some(false);
    sync(app);
}

pub fn is_visible(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::should_show;

    #[test]
    fn shows_while_away_from_the_main_window() {
        assert!(should_show(true, false, true, None));
        assert!(
            !should_show(true, true, true, None),
            "hidden while the app is in front"
        );
        assert!(
            !should_show(false, false, true, None),
            "only during a session"
        );
        assert!(
            !should_show(true, false, false, None),
            "turned off in settings"
        );
    }

    #[test]
    fn a_manual_choice_wins_for_the_session() {
        assert!(should_show(true, true, true, Some(true)));
        assert!(should_show(true, false, false, Some(true)));
        assert!(!should_show(true, false, true, Some(false)));
        assert!(
            !should_show(false, false, true, Some(true)),
            "never without a session"
        );
    }
}

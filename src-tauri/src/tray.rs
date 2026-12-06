//! Tray icon: remaining time in the title and first menu row, start/pause/end controls.

use deepwork_core::sessions::{self, OpenSession, SessionStatus};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::actions::{self, Action};
use crate::events;
use crate::state::{now_ms, AppState};

const ID: &str = "main";

pub fn clock(ms: i64) -> String {
    let secs = ms.abs() / 1000;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let sign = if ms < 0 { "+" } else { "" };
    if h > 0 {
        format!("{sign}{h}:{m:02}:{s:02}")
    } else {
        format!("{sign}{m:02}:{s:02}")
    }
}

/// Title text: remaining time, or overtime prefixed with "+".
pub fn label(open: &OpenSession) -> String {
    let remaining = open.session.planned_minutes * 60_000 - open.focused_ms;
    // Round up so the display reaches 00:00 exactly when time is up.
    let shown = if remaining > 0 {
        remaining + 999
    } else {
        remaining
    };
    let time = clock(if remaining > 0 { shown } else { -(-remaining) });
    match open.session.status {
        SessionStatus::Paused => format!("Paused {time}"),
        _ => time,
    }
}

fn build_menu(app: &AppHandle, open: Option<&OpenSession>) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    match open {
        Some(o) => {
            let status = MenuItem::with_id(app, "status", label(o), false, None::<&str>)?;
            let toggle_text = if o.session.status == SessionStatus::Paused {
                "Resume"
            } else {
                "Pause"
            };
            menu.append(&status)?;
            menu.append(&MenuItem::with_id(
                app,
                "toggle",
                toggle_text,
                true,
                None::<&str>,
            )?)?;
            menu.append(&MenuItem::with_id(
                app,
                "end",
                "End session",
                true,
                None::<&str>,
            )?)?;
            menu.append(&MenuItem::with_id(
                app,
                "mini",
                if crate::mini::is_visible(app) {
                    "Hide mini window"
                } else {
                    "Show mini window"
                },
                true,
                None::<&str>,
            )?)?;
            menu.append(&MenuItem::with_id(
                app,
                "distraction",
                format!("Log distraction ({})", o.distraction_count),
                true,
                None::<&str>,
            )?)?;
        }
        None => {
            menu.append(&MenuItem::with_id(
                app,
                "start",
                "Start session…",
                true,
                None::<&str>,
            )?)?;
        }
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "show",
        "Open Deep Work",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;
    Ok(menu)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let icon = app.default_window_icon().cloned();
    let mut builder = TrayIconBuilder::with_id(ID)
        .tooltip(app.package_info().name.clone())
        .menu(&build_menu(app, None)?)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "start" | "show" => actions::run(app, Action::Show),
            "toggle" => actions::run(app, Action::Toggle),
            "distraction" => actions::run(app, Action::Distraction),
            "mini" => actions::run(app, Action::Mini),
            "end" => {
                // Ending needs the log form, so it happens in the window.
                actions::show_window(app);
                events::changed(app, "focus-end");
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = icon {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    refresh(app);
    Ok(())
}

/// Rebuild the menu when the shape changes; otherwise just update the time.
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(ID) else {
        return;
    };
    let state = app.state::<AppState>();
    let open = sessions::current(&state.db(), now_ms()).ok().flatten();
    let title = open.as_ref().map(label);
    let _ = tray.set_title(title.as_deref());
    let name = app.package_info().name.clone();
    let _ = tray.set_tooltip(Some(title.as_deref().unwrap_or(&name)));
    if let Ok(menu) = build_menu(app, open.as_ref()) {
        let _ = tray.set_menu(Some(menu));
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn clock_format() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(61_000), "01:01");
        assert_eq!(clock(3_725_000), "1:02:05");
        assert_eq!(clock(-5_000), "+00:05");
    }
}

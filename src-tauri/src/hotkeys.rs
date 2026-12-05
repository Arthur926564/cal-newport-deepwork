//! Global shortcuts. They rely on X11 key grabs, so under Wayland they only fire for
//! XWayland focus; bind `deepwork --toggle` etc. in the compositor instead (README).

use deepwork_core::settings::Settings;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::actions::{self, Action};

/// Replace all registrations with the ones in `settings`. Returns what failed.
pub fn apply(app: &AppHandle, settings: &Settings) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut failed = Vec::new();
    for (keys, action) in [
        (&settings.hotkey_start, Action::Toggle),
        (&settings.hotkey_distraction, Action::Distraction),
        (&settings.hotkey_open, Action::Show),
    ] {
        if keys.trim().is_empty() {
            continue;
        }
        let result = keys
            .parse::<Shortcut>()
            .map_err(|e| e.to_string())
            .and_then(|shortcut| {
                gs.on_shortcut(shortcut, move |app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        actions::run(app, action);
                    }
                })
                .map_err(|e| e.to_string())
            });
        if let Err(e) = result {
            failed.push(format!("{keys}: {e}"));
        }
    }
    failed
}

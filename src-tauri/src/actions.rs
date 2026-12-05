//! Actions shared by the tray, global shortcuts and the command line.

use deepwork_core::sessions;
use tauri::{AppHandle, Manager};

use crate::state::{now_ms, tz, AppState};
use crate::{events, tray};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Show the window and focus whatever comes next: the start form, or the session.
    Show,
    /// Pause or resume the open session; with none open, show the start form.
    Toggle,
    Distraction,
    /// Show or hide the mini window.
    Mini,
}

impl Action {
    pub const CLI: &'static [(&'static str, Action)] = &[
        ("--show", Action::Show),
        ("--toggle", Action::Toggle),
        ("--distraction", Action::Distraction),
        ("--mini", Action::Mini),
    ];

    pub fn from_args(args: &[String]) -> Option<Action> {
        args.iter().find_map(|a| {
            Self::CLI
                .iter()
                .find(|(flag, _)| flag == a)
                .map(|(_, x)| *x)
        })
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn run(app: &AppHandle, action: Action) {
    let state = app.state::<AppState>();
    let now = now_ms();
    match action {
        Action::Show => show_window(app),
        Action::Toggle => {
            let has_open = matches!(sessions::current(&state.db(), now), Ok(Some(_)));
            if has_open {
                if let Err(e) = sessions::toggle_pause(&mut state.db(), now) {
                    eprintln!("toggle failed: {e}");
                }
            } else {
                show_window(app);
                events::changed(app, "focus-start");
            }
        }
        Action::Mini => {
            crate::mini::toggle(app);
        }
        Action::Distraction => {
            if let Err(e) = sessions::record_distraction(&mut state.db(), "", now, &tz()) {
                eprintln!("distraction failed: {e}");
            }
        }
    }
    events::changed(app, "sessions");
    tray::refresh(app);
    crate::mini::sync(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(Action::from_args(&args(&["deepwork"])), None);
        assert_eq!(
            Action::from_args(&args(&["deepwork", "--toggle"])),
            Some(Action::Toggle)
        );
        assert_eq!(
            Action::from_args(&args(&["/x/deepwork", "--distraction"])),
            Some(Action::Distraction)
        );
    }
}

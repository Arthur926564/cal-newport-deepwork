//! Once a second: session upkeep, tray time, end-of-session notification.

use std::time::Duration;

use deepwork_core::sessions;
use tauri::{AppHandle, Manager};

use crate::state::{now_ms, AppState};
use crate::{events, tray};

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || loop {
        step(&app);
        std::thread::sleep(Duration::from_secs(1));
    });
}

pub fn step(app: &AppHandle) {
    let state = app.state::<AppState>();
    let result = sessions::tick(&mut state.db(), now_ms());
    let tick = match result {
        Ok(t) => t,
        Err(e) => {
            eprintln!("tick failed: {e}");
            return;
        }
    };
    if tick.target_reached {
        if let Some(open) = &tick.open {
            events::notify(
                app,
                "Session time is up",
                &format!(
                    "{} minutes on: {}. End and log it when you're ready.",
                    open.session.planned_minutes, open.session.intention
                ),
            );
        }
    }
    if tick.interrupted || tick.target_reached {
        events::changed(app, "sessions");
    }
    if tick.open.is_some() || tick.interrupted {
        tray::refresh(app);
    }
}

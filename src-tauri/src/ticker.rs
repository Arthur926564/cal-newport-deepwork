//! Once a second: session upkeep, tray time, end-of-session notification.

use std::sync::Mutex;
use std::time::Duration;

use cloister_core::reminders::{self, Reminder, Sent};
use cloister_core::sessions;
use tauri::{AppHandle, Manager};

use crate::state::{now_ms, tz, AppState};

/// Reminders already sent today. In memory: a restart may repeat one, at most once.
static SENT: Mutex<Sent> = Mutex::new(Sent {
    shutdown: None,
    review: None,
});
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
    let due = {
        let mut sent = SENT.lock().unwrap_or_else(|p| p.into_inner());
        reminders::check(&state.db(), now_ms(), &tz(), &mut sent)
    };
    for reminder in due.unwrap_or_default() {
        match reminder {
            Reminder::Shutdown => events::notify(
                app,
                "Time to shut down",
                "Run your shutdown ritual and end the workday.",
            ),
            Reminder::WeeklyReview => events::notify(
                app,
                "Weekly review",
                "Look back at the week and plan the deep blocks for the next one.",
            ),
        }
    }
    // Blocking follows the session and the internet schedule, re-evaluated every tick.
    let plan = cloister_core::blocking::evaluate(&state.db(), now_ms(), &tz());
    match plan {
        Ok(plan) => state.blocker().sync(plan, now_ms()),
        Err(e) => eprintln!("blocking evaluation failed: {e}"),
    }
    if tick.interrupted || tick.target_reached {
        events::changed(app, "sessions");
    }
    if tick.open.is_some() || tick.interrupted {
        tray::refresh(app);
    }
    crate::mini::sync(app);
}

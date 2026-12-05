use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use deepwork_core::db::Db;

use crate::blocker::Engine;
use tauri::{AppHandle, Manager};

pub struct AppState {
    db: Mutex<Db>,
    pub data_dir: PathBuf,
    blocker: Mutex<Engine>,
}

impl AppState {
    /// `DEEPWORK_DATA_DIR` overrides the platform data directory (used by tests).
    pub fn open(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let data_dir = match std::env::var_os("DEEPWORK_DATA_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => app.path().app_data_dir()?,
        };
        std::fs::create_dir_all(&data_dir)?;
        let db = Db::open(&data_dir.join("deepwork.db"))?;
        let mut blocker = Engine::from_env();
        blocker.startup();
        Ok(Self {
            db: Mutex::new(db),
            data_dir,
            blocker: Mutex::new(blocker),
        })
    }

    pub fn blocker(&self) -> MutexGuard<'_, Engine> {
        self.blocker.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn db(&self) -> MutexGuard<'_, Db> {
        // Writes are transactional, so a panic elsewhere cannot leave the DB half-written.
        self.db
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// `DEEPWORK_FAKE_NOW` (epoch ms) shifts the clock for end-to-end tests; time still advances.
pub fn now_ms() -> i64 {
    let real = chrono::Utc::now().timestamp_millis();
    static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    real + OFFSET.get_or_init(|| {
        std::env::var("DEEPWORK_FAKE_NOW")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .map_or(0, |fake| fake - real)
    })
}

/// The user's time zone. Core functions take it explicitly so they stay testable.
pub fn tz() -> chrono::Local {
    chrono::Local
}

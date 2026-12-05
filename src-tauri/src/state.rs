use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use deepwork_core::db::Db;
use tauri::{AppHandle, Manager};

pub struct AppState {
    db: Mutex<Db>,
    pub data_dir: PathBuf,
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
        Ok(Self {
            db: Mutex::new(db),
            data_dir,
        })
    }

    pub fn db(&self) -> MutexGuard<'_, Db> {
        // Writes are transactional, so a panic elsewhere cannot leave the DB half-written.
        self.db
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

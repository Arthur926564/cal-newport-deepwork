//! IPC surface. Commands translate arguments and call into `deepwork-core`; no logic here.

use deepwork_core::settings::{self, Settings};
use serde::Serialize;
use tauri::State;

use crate::state::{now_ms, AppState};

#[derive(Debug, Serialize)]
pub struct CommandError {
    kind: &'static str,
    message: String,
}

impl From<deepwork_core::Error> for CommandError {
    fn from(e: deepwork_core::Error) -> Self {
        Self {
            kind: e.kind(),
            message: e.to_string(),
        }
    }
}

pub type CommandResult<T> = Result<T, CommandError>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    data_dir: String,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.data_dir.display().to_string(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> CommandResult<Settings> {
    Ok(settings::load(state.db().conn())?)
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> CommandResult<Settings> {
    let mut db = state.db();
    settings::save(&mut db, &settings, now_ms())?;
    Ok(settings::load(db.conn())?)
}

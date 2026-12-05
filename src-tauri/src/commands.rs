//! IPC surface. Commands translate arguments and call into `deepwork-core`; no logic here.

use deepwork_core::sessions::{self, EndedSession, NewSession, OpenSession, Session, SessionLog};
use deepwork_core::settings::{self, Settings};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::state::{now_ms, tz, AppState};
use crate::{events, hotkeys, tray};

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

/// After a write: the tray and other views must catch up.
fn touched(app: &AppHandle, topic: &str) {
    events::changed(app, topic);
    tray::refresh(app);
}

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSettings {
    settings: Settings,
    /// Shortcuts the system refused, e.g. because another app holds them.
    hotkey_errors: Vec<String>,
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> CommandResult<SavedSettings> {
    let saved = {
        let mut db = state.db();
        settings::save(&mut db, &settings, now_ms())?;
        settings::load(db.conn())?
    };
    let hotkey_errors = hotkeys::apply(&app, &saved);
    events::changed(&app, "settings");
    Ok(SavedSettings {
        settings: saved,
        hotkey_errors,
    })
}

#[tauri::command]
pub fn session_current(state: State<'_, AppState>) -> CommandResult<Option<OpenSession>> {
    Ok(sessions::current(&state.db(), now_ms())?)
}

#[tauri::command]
pub fn session_start(
    app: AppHandle,
    state: State<'_, AppState>,
    session: NewSession,
) -> CommandResult<OpenSession> {
    let open = sessions::start(&mut state.db(), session, now_ms(), &tz())?;
    touched(&app, "sessions");
    Ok(open)
}

#[tauri::command]
pub fn session_pause(app: AppHandle, state: State<'_, AppState>) -> CommandResult<OpenSession> {
    let open = sessions::pause(&mut state.db(), now_ms())?;
    touched(&app, "sessions");
    Ok(open)
}

#[tauri::command]
pub fn session_resume(app: AppHandle, state: State<'_, AppState>) -> CommandResult<OpenSession> {
    let open = sessions::resume(&mut state.db(), now_ms())?;
    touched(&app, "sessions");
    Ok(open)
}

#[tauri::command]
pub fn session_end(
    app: AppHandle,
    state: State<'_, AppState>,
    abandoned: bool,
) -> CommandResult<EndedSession> {
    let ended = sessions::end(&mut state.db(), abandoned, now_ms())?;
    touched(&app, "sessions");
    Ok(ended)
}

#[tauri::command]
pub fn session_log(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    entry: SessionLog,
) -> CommandResult<Session> {
    let session = sessions::log(&mut state.db(), &id, entry, now_ms())?;
    touched(&app, "sessions");
    Ok(session)
}

#[tauri::command]
pub fn session_awaiting_log(state: State<'_, AppState>) -> CommandResult<Vec<EndedSession>> {
    Ok(sessions::awaiting_log(&state.db())?)
}

#[tauri::command]
pub fn session_recent(state: State<'_, AppState>, limit: i64) -> CommandResult<Vec<Session>> {
    Ok(sessions::recent(&state.db(), limit)?)
}

#[tauri::command]
pub fn session_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> CommandResult<()> {
    sessions::delete(&mut state.db(), &id, now_ms())?;
    touched(&app, "sessions");
    Ok(())
}

#[tauri::command]
pub fn distraction_record(
    app: AppHandle,
    state: State<'_, AppState>,
    note: String,
) -> CommandResult<()> {
    sessions::record_distraction(&mut state.db(), &note, now_ms(), &tz())?;
    touched(&app, "sessions");
    Ok(())
}

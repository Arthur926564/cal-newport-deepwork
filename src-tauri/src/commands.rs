//! IPC surface. Commands translate arguments and call into `cloister-core`; no logic here.

use cloister_core::calendar;
use cloister_core::sessions::{self, EndedSession, NewSession, OpenSession, Session, SessionLog};
use cloister_core::settings::{self, Settings};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::state::{now_ms, tz, AppState};
use crate::{events, hotkeys, tray};

#[derive(Debug, Serialize)]
pub struct CommandError {
    kind: &'static str,
    message: String,
}

impl From<cloister_core::Error> for CommandError {
    fn from(e: cloister_core::Error) -> Self {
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
    crate::mini::sync(app);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    data_dir: String,
    dev: bool,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.data_dir.display().to_string(),
        dev: state.dev,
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

use cloister_core::scoreboard::{self, Goal, Scoreboard, WeekTarget};

#[tauri::command]
pub fn scoreboard_load(state: State<'_, AppState>) -> CommandResult<Scoreboard> {
    Ok(scoreboard::load(&state.db(), now_ms(), &tz())?)
}

#[tauri::command]
pub fn goal_set(
    app: AppHandle,
    state: State<'_, AppState>,
    statement: String,
) -> CommandResult<Goal> {
    let goal = scoreboard::set_goal(&mut state.db(), &statement, now_ms(), &tz())?;
    touched(&app, "scoreboard");
    Ok(goal)
}

#[tauri::command]
pub fn goal_history(state: State<'_, AppState>) -> CommandResult<Vec<Goal>> {
    Ok(scoreboard::goal_history(&state.db())?)
}

/// `week_of` is any date (YYYY-MM-DD) in the week to change; omitted means this week.
#[tauri::command]
pub fn target_set(
    app: AppHandle,
    state: State<'_, AppState>,
    minutes: i64,
    week_of: Option<String>,
) -> CommandResult<WeekTarget> {
    let week_of = week_of
        .map(|d| {
            d.parse()
                .map_err(|_| cloister_core::Error::invalid("Invalid date."))
        })
        .transpose()?;
    let target = scoreboard::set_target(&mut state.db(), minutes, week_of, now_ms(), &tz())?;
    touched(&app, "scoreboard");
    Ok(target)
}

use cloister_core::planner::{self, DayPlan, Draft};

#[tauri::command]
pub fn plan_load(
    state: State<'_, AppState>,
    date: Option<String>,
    revision: Option<i64>,
) -> CommandResult<DayPlan> {
    Ok(planner::load(
        &state.db(),
        date.as_deref(),
        revision,
        now_ms(),
        &tz(),
    )?)
}

#[tauri::command]
pub fn plan_save(
    app: AppHandle,
    state: State<'_, AppState>,
    date: String,
    blocks: Vec<Draft>,
) -> CommandResult<()> {
    planner::save(&mut state.db(), &date, blocks, now_ms(), &tz())?;
    touched(&app, "plan");
    Ok(())
}

#[tauri::command]
pub fn plan_replan(app: AppHandle, state: State<'_, AppState>) -> CommandResult<i64> {
    let number = planner::replan(&mut state.db(), now_ms(), &tz())?;
    touched(&app, "plan");
    Ok(number)
}

#[tauri::command]
pub fn plan_start_block(
    app: AppHandle,
    state: State<'_, AppState>,
    block_id: String,
) -> CommandResult<OpenSession> {
    let open = planner::start_block(&mut state.db(), &block_id, now_ms(), &tz())?;
    touched(&app, "sessions");
    Ok(open)
}

use cloister_core::review::{self, ReviewData, ReviewInput, WeeklyReview};
use cloister_core::shutdown::{self, ItemText, ShutdownItem, ShutdownState};

#[tauri::command]
pub fn shutdown_state(state: State<'_, AppState>) -> CommandResult<ShutdownState> {
    Ok(shutdown::state(&mut state.db(), now_ms(), &tz())?)
}

#[tauri::command]
pub fn shutdown_check(
    app: AppHandle,
    state: State<'_, AppState>,
    item_id: String,
    checked: bool,
) -> CommandResult<()> {
    shutdown::set_checked(&mut state.db(), &item_id, checked, now_ms(), &tz())?;
    touched(&app, "shutdown");
    Ok(())
}

#[tauri::command]
pub fn shutdown_complete(app: AppHandle, state: State<'_, AppState>) -> CommandResult<()> {
    shutdown::complete(&mut state.db(), now_ms(), &tz())?;
    touched(&app, "shutdown");
    Ok(())
}

#[tauri::command]
pub fn shutdown_reopen(app: AppHandle, state: State<'_, AppState>) -> CommandResult<()> {
    shutdown::reopen(&mut state.db(), now_ms(), &tz())?;
    touched(&app, "shutdown");
    Ok(())
}

#[tauri::command]
pub fn shutdown_set_items(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<ItemText>,
) -> CommandResult<Vec<ShutdownItem>> {
    let items = shutdown::set_items(&mut state.db(), items, now_ms())?;
    touched(&app, "shutdown");
    Ok(items)
}

#[tauri::command]
pub fn review_load(state: State<'_, AppState>) -> CommandResult<ReviewData> {
    Ok(review::load(&mut state.db(), now_ms(), &tz())?)
}

#[tauri::command]
pub fn review_save(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ReviewInput,
    complete: bool,
) -> CommandResult<WeeklyReview> {
    let r = review::save(&mut state.db(), input, complete, now_ms(), &tz())?;
    touched(&app, "review");
    if complete {
        events::changed(&app, "scoreboard");
    }
    Ok(r)
}

#[tauri::command]
pub fn plan_add_block(
    app: AppHandle,
    state: State<'_, AppState>,
    date: String,
    block: Draft,
) -> CommandResult<()> {
    planner::add_block(&mut state.db(), &date, block, now_ms(), &tz())?;
    touched(&app, "plan");
    Ok(())
}

#[tauri::command]
pub fn plan_remove_block(
    app: AppHandle,
    state: State<'_, AppState>,
    date: String,
    block_id: String,
) -> CommandResult<()> {
    planner::remove_block(&mut state.db(), &date, &block_id, now_ms(), &tz())?;
    touched(&app, "plan");
    Ok(())
}

use cloister_core::planner::recurring::{self, Recurring, RecurringChange, Repeat};

/// Imported timetables (D29).
#[tauri::command]
pub fn calendar_list(state: State<'_, AppState>) -> CommandResult<Vec<calendar::Calendar>> {
    Ok(calendar::list(&state.db(), now_ms(), &tz())?)
}

/// What importing a file would do; `calendar_id` previews an update of that calendar.
#[tauri::command]
pub fn calendar_preview(
    state: State<'_, AppState>,
    content: String,
    file_name: String,
    calendar_id: Option<String>,
) -> CommandResult<calendar::Preview> {
    Ok(calendar::preview(
        &state.db(),
        &content,
        &file_name,
        calendar_id.as_deref(),
        now_ms(),
        &tz(),
    )?)
}

#[tauri::command]
pub fn calendar_import(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
    file_name: String,
    calendar_id: Option<String>,
) -> CommandResult<calendar::ImportResult> {
    let result = calendar::import(
        &mut state.db(),
        &content,
        &file_name,
        calendar_id.as_deref(),
        now_ms(),
        &tz(),
    )?;
    touched(&app, "plan");
    Ok(result)
}

#[tauri::command]
pub fn calendar_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<()> {
    calendar::remove(&mut state.db(), &id, now_ms(), &tz())?;
    touched(&app, "plan");
    Ok(())
}

#[tauri::command]
pub fn recurring_list(state: State<'_, AppState>) -> CommandResult<Vec<Recurring>> {
    Ok(recurring::list(&state.db())?)
}

#[tauri::command]
pub fn recurring_create(
    app: AppHandle,
    state: State<'_, AppState>,
    date: String,
    block_id: String,
    repeat: Repeat,
) -> CommandResult<RecurringChange> {
    let change = recurring::create(&mut state.db(), &date, &block_id, repeat, now_ms(), &tz())?;
    touched(&app, "plan");
    Ok(change)
}

#[tauri::command]
pub fn recurring_update(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    date: String,
    block_id: String,
    repeat: Repeat,
) -> CommandResult<RecurringChange> {
    let change = recurring::update(
        &mut state.db(),
        &id,
        &date,
        &block_id,
        repeat,
        now_ms(),
        &tz(),
    )?;
    touched(&app, "plan");
    Ok(change)
}

#[tauri::command]
pub fn recurring_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    from: String,
) -> CommandResult<RecurringChange> {
    let change = recurring::stop(&mut state.db(), &id, &from, now_ms(), &tz())?;
    touched(&app, "plan");
    Ok(change)
}

use cloister_core::blocking::{self, BlockEntry, Enforcement, EntryKind, Helper};

#[tauri::command]
pub fn blocking_status(state: State<'_, AppState>) -> CommandResult<Option<Enforcement>> {
    Ok(state.blocker().status())
}

/// One `systemctl` at a time: a second click (or the page reopened) while the password dialog
/// is up must not start another.
static ENABLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Holds `ENABLING` until dropped, on every path out (errors, panics, a dropped future).
struct Enabling;

impl Enabling {
    fn take() -> Option<Self> {
        (!ENABLING.swap(true, std::sync::atomic::Ordering::SeqCst)).then_some(Self)
    }
}

impl Drop for Enabling {
    fn drop(&mut self) {
        ENABLING.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Turn the site-blocking helper on for this user. The system asks for the password, so
/// this waits on a background thread; the Blocking view's poll shows the helper connect.
/// Error kinds tell the page what to suggest: `auth` and `failed` the terminal command,
/// `start` the helper's log, `conflict` and `busy` nothing.
#[tauri::command]
pub async fn helper_enable(app: AppHandle) -> CommandResult<()> {
    let refuse = |kind: &'static str, message: &str| CommandError {
        kind,
        message: message.into(),
    };
    {
        let state = app.state::<AppState>();
        let mut blocker = state.blocker();
        if state.dev || !blocker.can_enable_helper() {
            return Err(refuse(
                "conflict",
                "Only the installed app turns the system's helper on.",
            ));
        }
        // Checked here, not only in the page: never enable it next to another account's.
        if blocker.helper() != Helper::Off {
            return Err(refuse(
                "conflict",
                "Site blocking isn't off: there is nothing to turn on.",
            ));
        }
    }
    let Some(_enabling) = Enabling::take() else {
        return Err(refuse("busy", "Already waiting for the password."));
    };
    let uid = unsafe { libc::getuid() };
    tauri::async_runtime::spawn_blocking(move || crate::blocker::enable_helper(uid))
        .await
        .map_err(|e| CommandError {
            kind: "internal",
            message: e.to_string(),
        })?
        .map_err(|e| CommandError {
            kind: e.kind,
            message: e.message,
        })
}

#[tauri::command]
pub fn blocklist_list(state: State<'_, AppState>) -> CommandResult<Vec<BlockEntry>> {
    Ok(blocking::list(&state.db())?)
}

#[tauri::command]
pub fn blocklist_add(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: EntryKind,
    value: String,
) -> CommandResult<BlockEntry> {
    let entry = blocking::add(&mut state.db(), kind, &value, now_ms())?;
    touched(&app, "blocking");
    Ok(entry)
}

#[tauri::command]
pub fn blocklist_set_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> CommandResult<()> {
    blocking::set_enabled(&mut state.db(), &id, enabled, now_ms())?;
    touched(&app, "blocking");
    Ok(())
}

#[tauri::command]
pub fn blocklist_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<()> {
    blocking::remove(&mut state.db(), &id, now_ms())?;
    touched(&app, "blocking");
    Ok(())
}

use cloister_core::transfer;

fn stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string()
}

/// `CLOISTER_EXPORT_DIR` (tests), else Downloads, else the data folder.
fn export_dir(app: &AppHandle, state: &AppState) -> std::path::PathBuf {
    std::env::var_os("CLOISTER_EXPORT_DIR")
        .map(Into::into)
        .or_else(|| app.path().download_dir().ok())
        .unwrap_or_else(|| state.data_dir.join("exports"))
}

fn io_err(e: impl std::fmt::Display) -> CommandError {
    cloister_core::Error::invalid(e.to_string()).into()
}

#[tauri::command]
pub fn data_export_json(app: AppHandle, state: State<'_, AppState>) -> CommandResult<String> {
    let doc = transfer::export_json(&state.db(), now_ms())?;
    let dir = export_dir(&app, &state);
    std::fs::create_dir_all(&dir).map_err(io_err)?;
    let path = dir.join(format!("cloister-export-{}.json", stamp()));
    let text = serde_json::to_string_pretty(&doc).map_err(io_err)?;
    std::fs::write(&path, text).map_err(io_err)?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn data_export_csv(app: AppHandle, state: State<'_, AppState>) -> CommandResult<String> {
    let dir = export_dir(&app, &state).join(format!("cloister-csv-{}", stamp()));
    transfer::export_csv(&state.db(), &dir)?;
    Ok(dir.display().to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    rows: usize,
    backup: String,
}

/// Replace all data with an export. The current database is backed up first.
#[tauri::command]
pub fn data_import_json(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> CommandResult<Imported> {
    let doc: serde_json::Value = serde_json::from_str(&content)
        .map_err(|_| cloister_core::Error::invalid("This file is not valid JSON."))?;
    let backup = state
        .data_dir
        .join("backups")
        .join(format!("before-import-{}.db", stamp()));
    let rows = {
        let mut db = state.db();
        transfer::backup(&db, &backup)?;
        transfer::import_json(&mut db, &doc)?
    };
    for topic in [
        "sessions",
        "settings",
        "scoreboard",
        "plan",
        "shutdown",
        "review",
        "blocking",
    ] {
        events::changed(&app, topic);
    }
    tray::refresh(&app);
    Ok(Imported {
        rows,
        backup: backup.display().to_string(),
    })
}

#[tauri::command]
pub fn mini_toggle(app: AppHandle) -> bool {
    let shown = crate::mini::toggle(&app);
    events::changed(&app, "mini");
    shown
}

#[tauri::command]
pub fn mini_visible(app: AppHandle) -> bool {
    crate::mini::is_visible(&app)
}

/// From the mini window: bring the main window to the front.
#[tauri::command]
pub fn show_main(app: AppHandle) {
    crate::actions::show_window(&app);
    crate::mini::set_main_focused(&app, true);
}

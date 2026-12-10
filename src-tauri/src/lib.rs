mod actions;
mod blocker;
mod commands;
mod events;
mod hotkeys;
mod mini;
mod state;
mod ticker;
mod tray;

use tauri::{Manager, WindowEvent};

use actions::Action;

pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch hands its arguments to the running app and exits.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            actions::run(app, Action::from_args(&args).unwrap_or(Action::Show));
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let state = state::AppState::open(app.handle())?;
            let settings = cloister_core::settings::load(state.db().conn())?;
            app.manage(state);
            // Recover a session interrupted by a crash before anything is displayed.
            ticker::step(app.handle());
            for failure in hotkeys::apply(app.handle(), &settings) {
                eprintln!("shortcut not registered: {failure}");
            }
            if let Err(e) = mini::create(app.handle()) {
                eprintln!("mini window unavailable: {e}");
            }
            if let Err(e) = tray::create(app.handle()) {
                eprintln!("tray unavailable: {e}");
            }
            ticker::spawn(app.handle().clone());
            let args: Vec<String> = std::env::args().collect();
            if let Some(action) = Action::from_args(&args) {
                actions::run(app.handle(), action);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();
            match event {
                WindowEvent::CloseRequested { api, .. } if window.label() == mini::LABEL => {
                    api.prevent_close();
                    mini::hide_for_session(app);
                }
                // Closing hides to the tray; the session keeps running. Quit from the tray.
                WindowEvent::CloseRequested { api, .. } => {
                    if app.tray_by_id("main").is_some() {
                        api.prevent_close();
                        let _ = window.hide();
                        mini::set_main_focused(app, false);
                    }
                }
                WindowEvent::Focused(focused) if window.label() == "main" => {
                    mini::set_main_focused(app, *focused);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::session_current,
            commands::session_start,
            commands::session_pause,
            commands::session_resume,
            commands::session_end,
            commands::session_log,
            commands::session_awaiting_log,
            commands::session_recent,
            commands::session_delete,
            commands::distraction_record,
            commands::scoreboard_load,
            commands::goal_set,
            commands::goal_history,
            commands::target_set,
            commands::plan_load,
            commands::plan_save,
            commands::plan_replan,
            commands::plan_start_block,
            commands::plan_add_block,
            commands::plan_remove_block,
            commands::calendar_list,
            commands::calendar_preview,
            commands::calendar_import,
            commands::calendar_remove,
            commands::recurring_list,
            commands::recurring_create,
            commands::recurring_update,
            commands::recurring_stop,
            commands::shutdown_state,
            commands::shutdown_check,
            commands::shutdown_complete,
            commands::shutdown_reopen,
            commands::shutdown_set_items,
            commands::review_load,
            commands::review_save,
            commands::blocking_status,
            commands::helper_enable,
            commands::blocklist_list,
            commands::blocklist_add,
            commands::blocklist_set_enabled,
            commands::blocklist_remove,
            commands::data_export_json,
            commands::data_export_csv,
            commands::data_import_json,
            commands::mini_toggle,
            commands::mini_visible,
            commands::show_main,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Cloister")
        .run(|app, event| {
            // Never leave sites blocked behind us (the helper's lease is the backstop).
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app.try_state::<state::AppState>() {
                    state.blocker().shutdown();
                }
            }
        });
}

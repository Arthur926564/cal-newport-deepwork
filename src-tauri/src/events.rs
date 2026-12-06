use tauri::{AppHandle, Emitter};

/// Tell the UI that data changed; it refetches what it shows.
pub fn changed(app: &AppHandle, topic: &str) {
    let _ = app.emit("changed", topic);
}

/// Only three things may notify: session end, shutdown time, weekly review.
pub fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        eprintln!("notification failed: {e}");
    }
}

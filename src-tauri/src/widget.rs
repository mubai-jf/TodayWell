use crate::commands::AppState;
use crate::settings;
use tauri::{AppHandle, Manager};

/// Task 15 占位：先持久化显隐开关，Task 17 接入真实挂件窗口显隐。
pub fn toggle(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    if let Ok(conn) = state.db.lock() {
        let cur = settings::get_bool(&conn, "widget_visible", false).unwrap_or(false);
        let next = !cur;
        let _ = settings::set_bool(&conn, "widget_visible", next);
        return next;
    }
    false
}

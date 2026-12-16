use crate::commands::AppState;
use crate::settings;
use tauri::{AppHandle, Manager};

/// 窗口管理将在 Task 17 接入，这里先实现显隐状态的持久化。
pub fn current_visible(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let guard = state.db.lock();
    match guard {
        Ok(conn) => settings::get_bool(&conn, "widget_visible", false).unwrap_or(false),
        Err(_) => false,
    }
}

pub fn toggle(app: &AppHandle) -> bool {
    let next = !current_visible(app);
    set_visible(app, next);
    next
}

pub fn set_visible(app: &AppHandle, visible: bool) -> bool {
    let state = app.state::<AppState>();
    if let Ok(conn) = state.db.lock() {
        let _ = settings::set_bool(&conn, "widget_visible", visible);
    }
    crate::tray::refresh_tray(app);
    visible
}

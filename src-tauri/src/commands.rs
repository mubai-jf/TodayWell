use crate::model::*;
use crate::{entries, profile, settings};
use rusqlite::Connection;
use serde_json::Value;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    pub db: Mutex<Connection>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn today_local() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn emit_profile(app: &AppHandle, state: ProfileState, leveled_up: bool) {
    let _ = app.emit("profile:changed", state.clone());
    if leveled_up {
        let new_titles: Vec<Title> = profile::TITLES
            .iter()
            .filter(|t| t.min_level == state.level)
            .map(|t| Title {
                id: t.id.to_string(),
                name: t.name.to_string(),
                min_level: t.min_level,
            })
            .collect();
        let _ = app.emit(
            "profile:level-up",
            serde_json::json!({ "level": state.level, "new_titles": new_titles }),
        );
    }
}

#[tauri::command]
pub fn entries_list_month(
    state: State<'_, AppState>,
    year: i32,
    month: u32,
) -> Result<Vec<Entry>, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    entries::list_month(&conn, year, month)
}

#[tauri::command]
pub fn entries_list_by_date(
    state: State<'_, AppState>,
    date: String,
) -> Result<Vec<Entry>, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    entries::list_by_date(&conn, &date)
}

#[tauri::command]
pub fn entries_list_overdue(
    state: State<'_, AppState>,
    today: String,
    now_time: Option<String>,
) -> Result<Vec<Entry>, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    let now_time = now_time.unwrap_or_else(|| chrono::Local::now().format("%H:%M").to_string());
    entries::list_overdue(&conn, &today, &now_time)
}

#[tauri::command]
pub fn entries_create(
    app: AppHandle,
    state: State<'_, AppState>,
    input: EntryInput,
) -> Result<Entry, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    let now = now_ms();
    let entry = entries::create(&conn, input, now, uuid::Uuid::new_v4().to_string())?;
    let (profile_state, leveled_up) =
        profile::on_record_created(&conn, now, &today_local())?;
    drop(conn);
    crate::reminders::wake();
    crate::tray::refresh_tray(&app);
    crate::sync_worker::notify();
    let _ = app.emit("entries:changed", ());
    emit_profile(&app, profile_state, leveled_up);
    Ok(entry)
}

#[tauri::command]
pub fn entries_update(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    patch: EntryPatch,
) -> Result<Entry, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    let entry = entries::update(&conn, &id, patch, now_ms())?;
    drop(conn);
    crate::reminders::wake();
    crate::tray::refresh_tray(&app);
    crate::sync_worker::notify();
    let _ = app.emit("entries:changed", ());
    Ok(entry)
}

#[tauri::command]
pub fn entries_remove(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    entries::remove(&conn, &id, now_ms())?;
    drop(conn);
    crate::reminders::wake();
    crate::tray::refresh_tray(&app);
    crate::sync_worker::notify();
    let _ = app.emit("entries:changed", ());
    Ok(())
}

#[tauri::command]
pub fn entries_set_done(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    done: bool,
) -> Result<Entry, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    let now = now_ms();
    let entry = entries::set_done(&conn, &id, done, now)?;
    let profile_update = if done {
        Some(profile::on_todo_done(&conn, &id, now)?)
    } else {
        None
    };
    drop(conn);
    crate::reminders::wake();
    crate::tray::refresh_tray(&app);
    crate::sync_worker::notify();
    let _ = app.emit("entries:changed", ());
    if let Some((profile_state, leveled_up, _quota)) = profile_update {
        emit_profile(&app, profile_state, leveled_up);
    }
    Ok(entry)
}

#[tauri::command]
pub fn settings_get(
    state: State<'_, AppState>,
    key: String,
    fallback: Value,
) -> Result<Value, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    settings::get_json(&conn, &key, fallback)
}

#[tauri::command]
pub fn settings_set(
    state: State<'_, AppState>,
    key: String,
    value: Value,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    settings::set_json(&conn, &key, &value)
}

// ---- 以下命令在后续任务中接入真实实现，当前为占位 ----

#[tauri::command]
pub fn autostart_get(app: AppHandle) -> Result<bool, String> {
    Ok(crate::autostart::is_enabled(&app))
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, enabled: bool) -> Result<(), String> {
    crate::autostart::set_enabled(&app, enabled)?;
    crate::tray::refresh_tray(&app);
    Ok(())
}

#[tauri::command]
pub async fn backup_export(app: AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    use tauri_plugin_dialog::DialogExt;
    let file_name = format!(
        "todaywell-backup-{}.json",
        chrono::Local::now().format("%Y%m%d")
    );
    let chosen = app
        .dialog()
        .file()
        .set_file_name(&file_name)
        .blocking_save_file();
    let Some(file_path) = chosen else {
        return Ok(serde_json::json!({ "canceled": true }));
    };
    let path = file_path.into_path().map_err(|e| e.to_string())?;
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    crate::backup::export_to_file(&conn, &path, now_ms())?;
    Ok(serde_json::json!({
        "canceled": false,
        "filePath": path.to_string_lossy()
    }))
}

#[tauri::command]
pub async fn backup_import(app: AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    use tauri_plugin_dialog::DialogExt;
    let chosen = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .blocking_pick_file();
    let Some(file_path) = chosen else {
        return Ok(serde_json::json!({ "canceled": true }));
    };
    let path = file_path.into_path().map_err(|e| e.to_string())?;
    let result = {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        let result = crate::backup::import_from_file(&conn, &path)?;
        let profile_state = profile::get_state(&conn, now_ms())?;
        (result, profile_state)
    };
    let (result, profile_state) = result;
    let _ = app.emit("entries:changed", ());
    let _ = app.emit("profile:changed", profile_state);
    crate::tray::refresh_tray(&app);
    crate::reminders::wake();
    crate::sync_worker::notify();
    Ok(serde_json::json!({
        "canceled": false,
        "created": result.created,
        "updated": result.updated,
        "skipped": result.skipped
    }))
}

#[tauri::command]
pub fn profile_get(state: State<'_, AppState>) -> Result<ProfileState, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    profile::get_state(&conn, now_ms())
}

#[tauri::command]
pub fn profile_set_title(
    app: AppHandle,
    state: State<'_, AppState>,
    title_id: String,
) -> Result<ProfileState, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    let state_after = profile::select_title(&conn, &title_id, now_ms())?;
    drop(conn);
    crate::sync_worker::notify();
    let _ = app.emit("profile:changed", state_after.clone());
    Ok(state_after)
}

#[tauri::command]
pub fn widget_set_visible(app: AppHandle, visible: bool) -> Result<(), String> {
    crate::widget::set_visible(&app, visible);
    crate::tray::refresh_tray(&app);
    Ok(())
}

#[tauri::command]
pub fn widget_pointer_inside(app: AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::widget::pointer_inside(&app)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        false
    }
}

#[tauri::command]
pub fn widget_open_main(
    app: AppHandle,
    entry_id: Option<String>,
    date: Option<String>,
) -> Result<(), String> {
    crate::tray::show_main(&app);
    let payload = match (entry_id, date) {
        (Some(id), date) => serde_json::json!({ "entryId": id, "date": date }),
        (None, _) => serde_json::json!({}),
    };
    let _ = app.emit("app:focus-entry", payload);
    Ok(())
}

#[tauri::command]
pub fn account_state(state: State<'_, AppState>) -> Result<AccountState, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    crate::account::get_state(&conn)
}

fn server_config(state: &State<'_, AppState>) -> Result<(String, String), String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    Ok((
        crate::http::server_url(&conn)?,
        crate::http::tenant_id(&conn)?,
    ))
}

#[tauri::command]
pub async fn account_register(
    state: State<'_, AppState>,
    phone: String,
    password: String,
) -> Result<AccountState, String> {
    let (base, tenant) = server_config(&state)?;
    let phone = phone.trim().to_string();
    // 网络请求期间不持有数据库锁
    let token = crate::account::register_request(&base, &tenant, &phone, &password)?;
    let state_after = {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        crate::account::store_session(&conn, &phone, &token, &password)?
    };
    crate::sync_worker::notify();
    Ok(state_after)
}

#[tauri::command]
pub async fn account_login(
    state: State<'_, AppState>,
    phone: String,
    password: String,
) -> Result<AccountState, String> {
    let (base, tenant) = server_config(&state)?;
    let phone = phone.trim().to_string();
    let token = crate::account::login_request(&base, &tenant, &phone, &password)?;
    let state_after = {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        crate::account::store_session(&conn, &phone, &token, &password)?
    };
    crate::sync_worker::notify();
    Ok(state_after)
}

#[tauri::command]
pub async fn account_change_password(
    state: State<'_, AppState>,
    password: String,
) -> Result<(), String> {
    let (base, tenant, token) = {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        (
            crate::http::server_url(&conn)?,
            crate::http::tenant_id(&conn)?,
            crate::account::token(&conn)?,
        )
    };
    // 网络请求期间不持有数据库锁
    crate::account::change_password_request(&base, &tenant, token.as_deref(), &password)?;
    // 修改成功后同步更新本地记下的密码，设置页「密码」行可直接看到新密码
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    crate::account::set_saved_password(&conn, &password)
}

#[tauri::command]
pub fn account_saved_password(state: State<'_, AppState>) -> Result<String, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    crate::account::saved_password(&conn)
}

#[tauri::command]
pub async fn account_logout(state: State<'_, AppState>) -> Result<AccountState, String> {
    let (base, tenant, token) = {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        (
            crate::http::server_url(&conn)?,
            crate::http::tenant_id(&conn)?,
            crate::account::token(&conn)?,
        )
    };
    // 尽力通知服务端吊销令牌，网络失败不阻塞本地退出
    crate::account::logout_request(&base, &tenant, token.as_deref());
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    crate::account::clear_session(&conn)
}

#[tauri::command]
pub fn sync_set_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<AccountState, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    let state_after = crate::account::set_sync_enabled(&conn, enabled)?;
    drop(conn);
    if enabled {
        crate::sync_worker::notify();
    }
    Ok(state_after)
}

#[tauri::command]
pub fn sync_state(state: State<'_, AppState>) -> Result<SyncState, String> {
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    crate::sync_worker::get_state(&conn)
}

#[tauri::command]
pub async fn sync_now(app: AppHandle) -> Result<SyncState, String> {
    crate::sync_worker::sync_now_impl(&app)
}




#[tauri::command]
pub fn reminder_current() -> Result<Value, String> {
    Ok(crate::reminders::current_payload()
        .unwrap_or_else(|| serde_json::json!({ "headline": "", "items": [] })))
}

#[tauri::command]
pub fn reminder_popup_show(app: AppHandle, height: f64) -> Result<(), String> {
    crate::reminders::show_popup(&app, height);
    Ok(())
}

#[tauri::command]
pub fn reminder_dismiss(app: AppHandle) -> Result<(), String> {
    crate::reminders::dismiss_popup(&app);
    Ok(())
}

#[tauri::command]
pub fn tray_summary(app: AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let (done, total, notes, widget_visible) = {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        let (d, t, n) = entries::today_stats(&conn, &today)?;
        let wv = settings::get_bool(&conn, "widget_visible", false)?;
        (d, t, n, wv)
    };
    let autostart_enabled = crate::autostart::is_enabled(&app);
    Ok(serde_json::json!({
        "todo_done": done,
        "todo_total": total,
        "note_total": notes,
        "widget_visible": widget_visible,
        "autostart": autostart_enabled
    }))
}

#[tauri::command]
pub fn tray_action(app: AppHandle, action: String) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("tray-menu") {
        let _ = w.hide();
    }
    match action.as_str() {
        "open_todo" | "open_note" => crate::tray::show_main(&app),
        "quick_add" => {
            crate::tray::show_main(&app);
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            let _ = app.emit(
                "app:focus-entry",
                serde_json::json!({ "date": today, "kind": "todo" }),
            );
        }
        "new_todo" => crate::shortcuts::quick_new(&app, "todo"),
        "new_note" => crate::shortcuts::quick_new(&app, "note"),
        "toggle_main" => crate::tray::toggle_main(&app),
        "toggle_widget" => {
            crate::widget::toggle(&app);
            crate::tray::refresh_tray(&app);
        }
        "toggle_autostart" => {
            let next = !crate::autostart::is_enabled(&app);
            crate::autostart::set_enabled(&app, next)?;
            crate::tray::refresh_tray(&app);
        }
        "quit" => {
            app.state::<crate::tray::AppLifecycle>()
                .quitting
                .store(true, std::sync::atomic::Ordering::SeqCst);
            app.exit(0);
        }
        _ => {}
    }
    Ok(())
}

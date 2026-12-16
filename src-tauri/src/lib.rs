use std::sync::Mutex;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;

pub mod commands;
pub mod db;
pub mod entries;
pub mod model;
pub mod profile;
pub mod reminders;
pub mod settings;

pub use commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            std::fs::create_dir_all(&dir).expect("failed to create app data dir");
            let conn = db::open_database(&dir.join("todaywell.db")).expect("failed to open database");
            app.manage(AppState {
                db: Mutex::new(conn),
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || reminders::start_scanner(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::entries_list_month,
            commands::entries_list_by_date,
            commands::entries_list_overdue,
            commands::entries_create,
            commands::entries_update,
            commands::entries_remove,
            commands::entries_set_done,
            commands::settings_get,
            commands::settings_set,
            commands::autostart_get,
            commands::autostart_set,
            commands::backup_export,
            commands::backup_import,
            commands::profile_get,
            commands::profile_set_title,
            commands::widget_open_main,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

use std::sync::atomic::Ordering;
use std::sync::Mutex;
use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

pub mod account;
pub mod autostart;
pub mod backup;
pub mod commands;
pub mod db;
pub mod entries;
pub mod model;
pub mod profile;
pub mod reminders;
pub mod settings;
pub mod shortcuts;
pub mod tray;
pub mod widget;

pub use commands::AppState;


fn build_app_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{AboutMetadata, Menu, PredefinedMenuItem, Submenu};
    let about = AboutMetadata {
        name: Some("今日事".into()),
        version: Some(app.package_info().version.to_string()),
        ..Default::default()
    };
    let app_menu = Submenu::with_items(
        app,
        "今日事",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("关于今日事"), Some(about))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some("隐藏今日事"))?,
            &PredefinedMenuItem::hide_others(app, Some("隐藏其他"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some("退出今日事"))?,
        ],
    )?;
    let edit_menu = Submenu::with_items(
        app,
        "编辑",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("撤销"))?,
            &PredefinedMenuItem::redo(app, Some("重做"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some("剪切"))?,
            &PredefinedMenuItem::copy(app, Some("复制"))?,
            &PredefinedMenuItem::paste(app, Some("粘贴"))?,
            &PredefinedMenuItem::select_all(app, Some("全选"))?,
        ],
    )?;
    let window_menu = Submenu::with_items(
        app,
        "窗口",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("最小化"))?,
            &PredefinedMenuItem::maximize(app, Some("缩放"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some("关闭窗口"))?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit_menu, &window_menu])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            std::fs::create_dir_all(&dir).expect("failed to create app data dir");
            let conn =
                db::open_database(&dir.join("todaywell.db")).expect("failed to open database");
            app.manage(AppState {
                db: Mutex::new(conn),
            });
            app.manage(tray::AppLifecycle {
                quitting: std::sync::atomic::AtomicBool::new(false),
            });
            if let Some(w) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                let win = w.clone();
                w.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let quitting = handle
                            .state::<tray::AppLifecycle>()
                            .quitting
                            .load(Ordering::SeqCst);
                        if !quitting {
                            api.prevent_close();
                            let _ = win.hide();
                            tray::set_accessory_policy(&handle);
                        }
                    }
                });
            }
            autostart::refresh_if_enabled(app.handle());
            tray::set_accessory_policy(app.handle());
            tray::setup_tray(app.handle())?;
            if let Ok(menu) = build_app_menu(app.handle()) {
                let _ = app.handle().set_menu(menu);
            }
            let start_hidden = std::env::args().any(|a| a == "--hidden");
            if !start_hidden {
                tray::show_main(app.handle());
            }
            app.on_menu_event(|app, event| {
                let id = event.id().as_ref().to_string();
                if let Some(action) = id.strip_prefix("tray:") {
                    let _ = commands::tray_action(app.clone(), action.to_string());
                }
            });
            if let Err(e) = shortcuts::register_shortcuts(app.handle()) {
                eprintln!("register global shortcuts failed: {e}");
            }
            widget::restore(app.handle());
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
            commands::widget_set_visible,
            commands::widget_open_main,
            commands::account_state,
            commands::account_register,
            commands::account_login,
            commands::account_logout,
            commands::sync_set_enabled,
            commands::tray_summary,
            commands::tray_action,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Reopen { .. } = event {
            tray::show_main(app_handle);
        }
    });
}

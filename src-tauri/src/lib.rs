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
pub mod http;
pub mod model;
pub mod profile;
pub mod reminders;
pub mod settings;
pub mod shortcuts;
pub mod sync;
pub mod sync_worker;
pub mod tray;
pub mod widget;

pub use commands::AppState;


#[cfg(target_os = "macos")]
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

#[cfg(windows)]
mod rounded_corners {
    use std::ffi::c_void;
    use tauri::WebviewWindow;

    type Hwnd = *mut c_void;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: i32 = 2;

    #[link(name = "user32")]
    extern "system" {
        fn CreateRoundRectRgn(
            x1: i32,
            y1: i32,
            x2: i32,
            y2: i32,
            w: i32,
            h: i32,
        ) -> *mut c_void;
        fn SetWindowRgn(hwnd: Hwnd, hrgn: *mut c_void, redraw: i32) -> i32;
        fn DeleteObject(obj: *mut c_void) -> i32;
        fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    }

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: Hwnd,
            attr: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    pub fn apply(win: &WebviewWindow) {
        let Ok(hwnd) = win.hwnd() else { return };
        let h = hwnd.0;
        let maximized = win.is_maximized().unwrap_or(false);
        let pref = DWMWCP_ROUND;
        let dwm_ok = unsafe {
            DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const i32 as *const c_void,
                4,
            )
        } == 0;
        if dwm_ok || maximized {
            // Win11 原生圆角；最大化时清掉可能残留的裁剪区域
            unsafe {
                SetWindowRgn(h, std::ptr::null_mut(), 1);
            }
            return;
        }
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(h, &mut rect) } == 0 {
            return;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return;
        }
        let scale = win.scale_factor().unwrap_or(1.0);
        let radius = ((12.0 * scale).round() as i32).max(1);
        let rgn = unsafe {
            CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2)
        };
        if rgn.is_null() {
            return;
        }
        if unsafe { SetWindowRgn(h, rgn, 1) } == 0 {
            unsafe {
                DeleteObject(rgn);
            }
        }
    }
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
                #[cfg(target_os = "macos")]
                {
                    let _ = w.set_resizable(true);
                    let _ = w.set_maximizable(true);
                    let _ = w.set_min_size(Some(tauri::LogicalSize::new(1000.0, 680.0)));
                    let _ = w.set_size(tauri::LogicalSize::new(1000.0, 680.0));
                    let _ = w.center();
                }
                #[cfg(windows)]
                {
                    let _ = w.set_shadow(false);
                    let _ = w.set_decorations(false);
                    rounded_corners::apply(&w);
                }
                let handle = app.handle().clone();
                let win = w.clone();
                w.on_window_event(move |event| {
                    // 主窗口重新获得焦点时补一轮同步，尽快拉取其他设备的改动
                    if let WindowEvent::Focused(true) = event {
                        sync_worker::notify();
                    }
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
                    #[cfg(windows)]
                    if let WindowEvent::Resized(_) = event {
                        rounded_corners::apply(&win);
                    }
                });
            }
            autostart::refresh_if_enabled(app.handle());
            tray::set_accessory_policy(app.handle());
            tray::setup_tray(app.handle())?;
            #[cfg(target_os = "macos")]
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
            // macOS 沿用系统通知提醒，不创建自绘弹窗窗口
            #[cfg(not(target_os = "macos"))]
            reminders::ensure_popup_window(app.handle());
            let handle = app.handle().clone();
            std::thread::spawn(move || reminders::start_scanner(handle));
            sync_worker::start(app.handle().clone());
            sync_worker::notify();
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
            commands::widget_pointer_inside,
            commands::widget_open_main,
            commands::account_state,
            commands::account_register,
            commands::account_login,
            commands::account_change_password,
            commands::account_saved_password,
            commands::account_logout,
            commands::sync_set_enabled,
            commands::sync_state,
            commands::sync_now,
            commands::tray_summary,
            commands::tray_action,
            commands::reminder_current,
            commands::reminder_popup_show,
            commands::reminder_dismiss,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event {
            tray::show_main(app_handle);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}

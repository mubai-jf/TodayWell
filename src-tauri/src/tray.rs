use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::AppState;
use crate::{autostart, entries, settings, widget};

pub struct AppLifecycle {
    pub quitting: std::sync::atomic::AtomicBool,
}

#[cfg(target_os = "macos")]
fn activate_app_macos() {
    #[allow(deprecated)]
    unsafe {
        let current = objc2_app_kit::NSRunningApplication::currentApplication();
        let _ = current.activateWithOptions(
            objc2_app_kit::NSApplicationActivationOptions::NSApplicationActivateAllWindows
                | objc2_app_kit::NSApplicationActivationOptions::NSApplicationActivateIgnoringOtherApps,
        );
        let mtm = objc2_foundation::MainThreadMarker::new_unchecked();
        let ns_app = objc2_app_kit::NSApplication::sharedApplication(mtm);
        ns_app.activateIgnoringOtherApps(true);
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        #[cfg(target_os = "macos")]
        {
            // 其他应用在前台时，需要显式激活应用并把 NSWindow 置前
            let win = w.clone();
            let _ = app.run_on_main_thread(move || {
                if let Ok(ptr) = win.ns_window() {
                    let ns_win = unsafe { &*(ptr as *const objc2_app_kit::NSWindow) };
                    unsafe {
                        ns_win.deminiaturize(None);
                        ns_win.makeKeyAndOrderFront(None);
                        ns_win.orderFrontRegardless();
                    }
                }
                let _ = win.show();
                let _ = win.set_focus();
                activate_app_macos();
            });
        }
    }
}

pub fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let visible = w.is_visible().unwrap_or(false);
        let focused = w.is_focused().unwrap_or(false);
        if visible && focused {
            let _ = w.hide();
        } else {
            show_main(app);
        }
    }
}

fn widget_visible(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let guard = state.db.lock();
    match guard {
        Ok(conn) => settings::get_bool(&conn, "widget_visible", false).unwrap_or(false),
        Err(_) => false,
    }
}

fn today_stats(app: &AppHandle) -> (i64, i64, i64) {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let state = app.state::<AppState>();
    let guard = state.db.lock();
    match guard {
        Ok(conn) => entries::today_stats(&conn, &today).unwrap_or((0, 0, 0)),
        Err(_) => (0, 0, 0),
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let (done, total, notes) = today_stats(app);
    let stats_todo = MenuItem::with_id(
        app,
        "open_todo",
        format!("待办  {done}/{total}"),
        true,
        None::<&str>,
    )?;
    let stats_note = MenuItem::with_id(
        app,
        "open_note",
        format!("备注  {notes}"),
        true,
        None::<&str>,
    )?;
    let quick = MenuItem::with_id(app, "quick_add", "快速新建", true, None::<&str>)?;
    let toggle_main_item =
        MenuItem::with_id(app, "toggle_main", "显示/隐藏主窗口", true, None::<&str>)?;
    let toggle_widget = CheckMenuItem::with_id(
        app,
        "toggle_widget",
        "显示桌面挂件",
        true,
        widget_visible(app),
        None::<&str>,
    )?;
    let toggle_autostart = CheckMenuItem::with_id(
        app,
        "toggle_autostart",
        "开机自启",
        true,
        autostart::is_enabled(app),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    Menu::with_items(
        app,
        &[
            &stats_todo,
            &stats_note,
            &sep1,
            &quick,
            &toggle_main_item,
            &sep2,
            &toggle_widget,
            &toggle_autostart,
            &sep3,
            &quit,
        ],
    )
}

pub fn refresh_tray(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id("main-tray") {
        if let Ok(menu) = build_menu(app) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../resources/trayTemplate.png"))
        .expect("tray icon bytes");
    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .icon_as_template(true)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(true)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle().clone();
                let _ = app.clone().run_on_main_thread(move || {
                    #[cfg(target_os = "macos")]
                    activate_app_macos();
                    if let Some(t) = app.tray_by_id("main-tray") {
                        let _ = t.show_menu();
                    }
                });
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open_todo" | "open_note" => show_main(app),
            "quick_add" => {
                show_main(app);
                let today = chrono::Local::now().format("%Y-%m-%d").to_string();
                let _ = app.emit(
                    "app:focus-entry",
                    serde_json::json!({ "date": today, "kind": "todo" }),
                );
            }
            "toggle_main" => toggle_main(app),
            "toggle_widget" => {
                widget::toggle(app);
            }
            "toggle_autostart" => {
                let next = !autostart::is_enabled(app);
                let _ = autostart::set_enabled(app, next);
                refresh_tray(app);
            }
            "quit" => {
                app.state::<AppLifecycle>()
                    .quitting
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}

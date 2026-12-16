use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::AppState;
use crate::{autostart, settings, widget};

pub struct AppLifecycle {
    pub quitting: std::sync::atomic::AtomicBool,
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn toggle_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let visible = w.is_visible().unwrap_or(false);
        let focused = w.is_focused().unwrap_or(false);
        if visible && focused {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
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

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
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
    Menu::with_items(
        app,
        &[
            &quick,
            &toggle_main_item,
            &sep1,
            &toggle_widget,
            &toggle_autostart,
            &sep2,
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
        .on_menu_event(|app, event| match event.id.as_ref() {
            "quick_add" => {
                show_main(app);
                let today = chrono::Local::now().format("%Y-%m-%d").to_string();
                let _ = app.emit("app:focus-entry", serde_json::json!({ "date": today }));
            }
            "toggle_main" => toggle_main(app),
            "toggle_widget" => {
                let _ = widget::toggle(app);
                refresh_tray(app);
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
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

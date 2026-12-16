use std::sync::atomic::AtomicBool;
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

pub struct AppLifecycle {
    pub quitting: AtomicBool,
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

pub fn set_regular_policy(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
}

pub fn set_accessory_policy(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

pub fn show_main(app: &AppHandle) {
    set_regular_policy(app);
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
            set_accessory_policy(app);
        } else {
            show_main(app);
        }
    }
}

fn tray_stats(app: &AppHandle) -> (i64, i64, i64, bool, bool) {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let (done, total, notes, widget_visible) = {
        let state = app.state::<crate::commands::AppState>();
        let data = state.db.lock().ok().map(|conn| {
            let (d, t, n) = crate::entries::today_stats(&conn, &today).unwrap_or((0, 0, 0));
            let wv = crate::settings::get_bool(&conn, "widget_visible", false).unwrap_or(false);
            (d, t, n, wv)
        });
        data.unwrap_or((0, 0, 0, false))
    };
    let autostart = crate::autostart::is_enabled(app);
    (done, total, notes, widget_visible, autostart)
}

#[cfg(target_os = "macos")]
mod native_menu {
    use super::tray_stats;
    use muda::{CheckMenuItem, ContextMenu, Menu, MenuItem, PredefinedMenuItem};
    use std::cell::RefCell;
    use tauri::AppHandle;

    thread_local! {
        static TRAY_MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
    }

    pub fn build(app: &AppHandle) -> Menu {
        let (done, total, notes, widget_visible, autostart) = tray_stats(app);
        let menu = Menu::new();
        let todo = MenuItem::with_id(
            "tray:open_todo",
            format!("待办  {done}/{total}"),
            true,
            None,
        );
        let note = MenuItem::with_id("tray:open_note", format!("备注  {notes}"), true, None);
        let sep1 = PredefinedMenuItem::separator();
        let quick = MenuItem::with_id("tray:quick_add", "快速新建", true, None);
        let toggle_main = MenuItem::with_id("tray:toggle_main", "显示/隐藏主窗口", true, None);
        let widget = CheckMenuItem::with_id(
            "tray:toggle_widget",
            "显示桌面挂件",
            true,
            widget_visible,
            None,
        );
        let autostart_item = CheckMenuItem::with_id(
            "tray:toggle_autostart",
            "开机自启",
            true,
            autostart,
            None,
        );
        let sep2 = PredefinedMenuItem::separator();
        let quit = MenuItem::with_id("tray:quit", "退出", true, None);
        for item in [
            &todo as &dyn muda::IsMenuItem,
            &note,
            &sep1,
            &quick,
            &toggle_main,
            &widget,
            &autostart_item,
            &sep2,
            &quit,
        ] {
            let _ = menu.append(item);
        }
        menu
    }

    pub fn apply(app: &AppHandle, menu: Menu) {
        let Some(tray) = app.tray_by_id("main-tray") else {
            return;
        };
        let ns_menu_ptr = menu.ns_menu() as usize;
        let _ = tray.with_inner_tray_icon(move |inner| {
            let Some(item) = inner.ns_status_item() else {
                return;
            };
            unsafe {
                let item_ptr = (&*item) as *const _ as *const objc2_app_kit::NSStatusItem;
                let item = &*item_ptr;
                let mtm = objc2_foundation::MainThreadMarker::new_unchecked();
                if let Some(button) = item.button(mtm) {
                    let subs = button.subviews();
                    for sub in subs.to_vec() {
                        sub.removeFromSuperview();
                    }
                }
                if ns_menu_ptr != 0 {
                    let ns_menu = &*(ns_menu_ptr as *const objc2_app_kit::NSMenu);
                    item.setMenu(Some(ns_menu));
                }
            }
        });
        TRAY_MENU.with(|cell| {
            *cell.borrow_mut() = Some(menu);
        });
    }
}

#[cfg(not(target_os = "macos"))]
mod system_menu {
    use super::tray_stats;
    use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
    use tauri::AppHandle;

    pub fn build(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
        let (done, total, notes, widget_visible, autostart) = tray_stats(app);
        let todo = MenuItem::with_id(
            app,
            "tray:open_todo",
            format!("待办  {done}/{total}"),
            true,
            None::<&str>,
        )?;
        let note = MenuItem::with_id(
            app,
            "tray:open_note",
            format!("备注  {notes}"),
            true,
            None::<&str>,
        )?;
        let sep1 = PredefinedMenuItem::separator(app)?;
        let quick = MenuItem::with_id(app, "tray:quick_add", "快速新建", true, None::<&str>)?;
        let toggle_main =
            MenuItem::with_id(app, "tray:toggle_main", "显示/隐藏主窗口", true, None::<&str>)?;
        let widget = CheckMenuItem::with_id(
            app,
            "tray:toggle_widget",
            "显示桌面挂件",
            true,
            widget_visible,
            None::<&str>,
        )?;
        let autostart_item = CheckMenuItem::with_id(
            app,
            "tray:toggle_autostart",
            "开机自启",
            true,
            autostart,
            None::<&str>,
        )?;
        let sep2 = PredefinedMenuItem::separator(app)?;
        let quit = MenuItem::with_id(app, "tray:quit", "退出", true, None::<&str>)?;
        Menu::with_items(
            app,
            &[
                &todo,
                &note,
                &sep1,
                &quick,
                &toggle_main,
                &widget,
                &autostart_item,
                &sep2,
                &quit,
            ],
        )
    }
}

pub fn refresh_tray(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    native_menu::apply(app, native_menu::build(app));
    #[cfg(not(target_os = "macos"))]
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main-tray"), system_menu::build(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let icon = tauri::image::Image::from_bytes(include_bytes!("../resources/trayTemplate.png"))
            .expect("tray icon bytes");
        TrayIconBuilder::with_id("main-tray")
            .icon_templated(icon)
            .show_menu_on_left_click(false)
            .show_menu_on_right_click(false)
            .build(app)?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))
            .expect("tray icon bytes");
        let menu = system_menu::build(app)?;
        TrayIconBuilder::with_id("main-tray")
            .icon(icon)
            .tooltip("今日事 TodayWell")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .show_menu_on_right_click(true)
            .on_tray_icon_event(|tray, event| {
                if let tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                } = event
                {
                    show_main(tray.app_handle());
                }
            })
            .build(app)?;
    }
    refresh_tray(app);
    Ok(())
}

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
    // 主窗口被唤出（托盘、托盘菜单、快捷方式、单实例、挂件跳转）时补一轮同步，尽快拉取其他设备的改动
    crate::sync_worker::notify();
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

#[cfg(target_os = "macos")]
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
mod win_menu {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use tauri::{
        AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
        WebviewWindowBuilder, WindowEvent,
    };

    const MENU_W: f64 = 270.0;
    const MENU_H: f64 = 310.0;
    const BLUR_HIDE_GUARD: Duration = Duration::from_millis(250);

    static LAST_BLUR_HIDE: Mutex<Option<Instant>> = Mutex::new(None);

    pub fn ensure_window(app: &AppHandle) -> Option<WebviewWindow> {
        if let Some(w) = app.get_webview_window("tray-menu") {
            return Some(w);
        }
        let win = WebviewWindowBuilder::new(app, "tray-menu", WebviewUrl::App("index.html".into()))
            .title("今日事")
            .inner_size(MENU_W, MENU_H)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .skip_taskbar(true)
            .always_on_top(true)
            .shadow(false)
            .visible(false)
            .accept_first_mouse(true)
            .build()
            .ok()?;
        let ww = win.clone();
        win.on_window_event(move |event| {
            if let WindowEvent::Focused(false) = event {
                if ww.is_visible().unwrap_or(false) {
                    let _ = ww.hide();
                    if let Ok(mut guard) = LAST_BLUR_HIDE.lock() {
                        *guard = Some(Instant::now());
                    }
                }
            }
        });
        Some(win)
    }

    pub fn toggle(app: &AppHandle) {
        let Some(win) = ensure_window(app) else {
            return;
        };
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
            if let Ok(mut guard) = LAST_BLUR_HIDE.lock() {
                *guard = None;
            }
            return;
        }
        // 点击托盘图标时窗口可能先失焦隐藏，避免同一次点击又把菜单重新弹出
        if let Ok(mut guard) = LAST_BLUR_HIDE.lock() {
            if let Some(t) = guard.take() {
                if t.elapsed() < BLUR_HIDE_GUARD {
                    return;
                }
            }
        }
        place_near_cursor(app, &win);
        let _ = win.show();
        let _ = win.set_focus();
        let _ = app.emit("tray-menu:refresh", ());
    }

    fn place_near_cursor(app: &AppHandle, win: &WebviewWindow) {
        let Ok(cursor) = app.cursor_position() else {
            return;
        };
        let monitor = app.monitor_from_point(cursor.x, cursor.y).ok().flatten();
        let scale = monitor
            .as_ref()
            .map(|m| m.scale_factor())
            .unwrap_or_else(|| win.scale_factor().unwrap_or(1.0));
        let w = MENU_W * scale;
        let h = MENU_H * scale;
        // 菜单底部在托盘图标/光标上方弹出，符合 Windows 托盘菜单习惯
        let mut x = cursor.x - w / 2.0;
        let mut y = cursor.y - h - 12.0 * scale;
        if let Some(m) = monitor {
            let mp = m.position();
            let ms = m.size();
            let margin = 8.0 * scale;
            x = x.clamp(
                mp.x as f64 + margin,
                (mp.x as f64 + ms.width as f64 - w - margin).max(mp.x as f64 + margin),
            );
            y = y.clamp(
                mp.y as f64 + margin,
                (mp.y as f64 + ms.height as f64 - h - margin).max(mp.y as f64 + margin),
            );
        }
        let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    }
}

pub fn refresh_tray(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    native_menu::apply(app, native_menu::build(app));
    #[cfg(not(target_os = "macos"))]
    {
        use tauri::Emitter;
        let _ = app.emit("tray-menu:refresh", ());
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
        win_menu::ensure_window(app);
        TrayIconBuilder::with_id("main-tray")
            .icon(icon)
            .tooltip("今日事 TodayWell")
            .show_menu_on_left_click(false)
            .show_menu_on_right_click(false)
            .on_tray_icon_event(|tray, event| match event {
                tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                } => show_main(tray.app_handle()),
                tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Right,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                } => {
                    let app = tray.app_handle().clone();
                    let _ = app.clone().run_on_main_thread(move || win_menu::toggle(&app));
                }
                _ => {}
            })
            .build(app)?;
    }
    refresh_tray(app);
    Ok(())
}

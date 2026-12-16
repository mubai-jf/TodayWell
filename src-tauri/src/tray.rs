use std::sync::atomic::{AtomicBool, Ordering};
use std::io::Write;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};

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

#[cfg(target_os = "macos")]
fn bring_tray_menu_front(win: &tauri::WebviewWindow) {
    if let Ok(ptr) = win.ns_window() {
        let ns_win = unsafe { &*(ptr as *const objc2_app_kit::NSWindow) };
        unsafe {
            // 浮动菜单层级，确保盖在其他应用最大化/全屏窗口之上
            ns_win.setLevel(101);
            ns_win.setCollectionBehavior(
                objc2_app_kit::NSWindowCollectionBehavior::CanJoinAllSpaces
                    | objc2_app_kit::NSWindowCollectionBehavior::FullScreenAuxiliary
                    | objc2_app_kit::NSWindowCollectionBehavior::IgnoresCycle
                    | objc2_app_kit::NSWindowCollectionBehavior::Transient,
            );
            ns_win.setHidesOnDeactivate(false);
            ns_win.orderFrontRegardless();
            ns_win.makeKeyAndOrderFront(None);
        }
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

static TRAY_MENU_FOCUSED: AtomicBool = AtomicBool::new(false);

fn debug_log(line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("/tmp/tw-tray.log")
    {
        let _ = writeln!(f, "{} {}", chrono::Local::now().format("%H:%M:%S%.3f"), line);
    }
}

/// 托盘菜单改为自绘窗口，不再使用原生菜单，无需刷新
pub fn refresh_tray(_app: &AppHandle) {}

const TRAY_MENU_W: f64 = 236.0;
const TRAY_MENU_H: f64 = 330.0;

fn show_or_hide_tray_menu(app: &AppHandle, rect: Option<tauri::Rect>) {
    let win = match app.get_webview_window("tray-menu") {
        Some(w) => w,
        None => {
            let built = WebviewWindowBuilder::new(app, "tray-menu", WebviewUrl::App("index.html".into()))
                .title("今日事菜单")
                .inner_size(TRAY_MENU_W, TRAY_MENU_H)
                .resizable(false)
                .decorations(false)
                .transparent(true)
                .skip_taskbar(true)
                .always_on_top(true)
                .shadow(false)
                .accept_first_mouse(true)
                .visible(false)
                .build();
            match built {
                Ok(w) => {
                    let ww = w.clone();
                    w.on_window_event(move |event| {
                        match event {
                            WindowEvent::Focused(true) => {
                                TRAY_MENU_FOCUSED.store(true, Ordering::SeqCst);
                            }
                            WindowEvent::Focused(false) => {
                                // 只有曾经真正获得焦点时才在失焦后收起，避免全屏/最大化应用场景下刚显示就被误隐藏
                                if TRAY_MENU_FOCUSED.swap(false, Ordering::SeqCst) {
                                    let _ = ww.hide();
                                    debug_log("hide on blur");
                                }
                            }
                            _ => {}
                        }
                    });
                    w
                }
                Err(_) => return,
            }
        }
    };

    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
        return;
    }

    let mut placed = false;
    if let Ok(cursor) = app.cursor_position() {
        let scale = app
            .monitor_from_point(cursor.x, cursor.y)
            .ok()
            .flatten()
            .map(|m| m.scale_factor())
            .unwrap_or(1.0);
        let w = TRAY_MENU_W * scale;
        let h = TRAY_MENU_H * scale;
        let mut x = cursor.x - w / 2.0;
        let mut y = cursor.y + 18.0 * scale;
        if let Ok(Some(m)) = app.monitor_from_point(cursor.x, cursor.y) {
            let mp = m.position();
            let ms = m.size();
            let margin = 8.0 * scale;
            x = x.clamp(mp.x as f64 + margin, (mp.x as f64 + ms.width as f64 - w - margin).max(mp.x as f64 + margin));
            y = y.clamp(mp.y as f64 + margin, (mp.y as f64 + ms.height as f64 - h - margin).max(mp.y as f64 + margin));
        }
        let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
        debug_log(&format!(
            "place by cursor cursor=({:.0},{:.0}) pos=({:.0},{:.0}) scale={} monitor={:?}",
            cursor.x, cursor.y, x, y, scale, app.monitor_from_point(cursor.x, cursor.y).ok().flatten().map(|m| (m.position().x, m.position().y, m.size().width, m.size().height))
        ));
        placed = true;
    }
    if !placed {
        if let Some(r) = rect {
            let (rx, ry) = match r.position {
                tauri::Position::Physical(p) => (p.x, p.y),
                tauri::Position::Logical(p) => (p.x as i32, p.y as i32),
            };
            let (rw, rh) = match r.size {
                tauri::Size::Physical(s) => (s.width as i32, s.height as i32),
                tauri::Size::Logical(s) => (s.width as i32, s.height as i32),
            };
            let x = rx + rw / 2 - (TRAY_MENU_W as i32) / 2;
            let y = ry + rh + 6;
            let _ = win.set_position(PhysicalPosition::new(x.max(8), y.max(8)));
            debug_log(&format!("place by rect rect=({rx},{ry},{rw},{rh}) pos=({x},{y})"));
        }
    }

    TRAY_MENU_FOCUSED.store(false, Ordering::SeqCst);
    let _ = win.show();
    #[cfg(target_os = "macos")]
    bring_tray_menu_front(&win);
    let _ = win.set_focus();
    debug_log(&format!(
        "show visible={:?} focused={:?}",
        win.is_visible(),
        win.is_focused()
    ));
    let _ = tauri::Emitter::emit(app, "tray-menu:refresh", ());
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let icon = tauri::image::Image::from_bytes(include_bytes!("../resources/trayTemplate.png"))
        .expect("tray icon bytes");
    TrayIconBuilder::with_id("main-tray")
        .icon_templated(icon)
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left | MouseButton::Right,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle().clone();
                debug_log("tray click");
                let rect = tray.rect().ok().flatten();
                let _ = app.clone().run_on_main_thread(move || {
                    show_or_hide_tray_menu(&app, rect);
                });
            }
        })
        .build(app)?;
    Ok(())
}

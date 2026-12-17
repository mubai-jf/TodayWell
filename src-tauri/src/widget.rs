use crate::commands::AppState;
use crate::settings;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

#[cfg(windows)]
mod desktop_owner {
    use std::ffi::c_void;
    use tauri::WebviewWindow;

    type Hwnd = *mut c_void;
    const GWLP_HWNDPARENT: i32 = -8;

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> Hwnd;
        fn FindWindowExW(
            parent: Hwnd,
            child_after: Hwnd,
            class_name: *const u16,
            window_name: *const u16,
        ) -> Hwnd;
        fn GetDesktopWindow() -> Hwnd;
        fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, new_value: isize) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn find_shell_def_view() -> Hwnd {
        let progman_cls = wide("Progman");
        let def_view_cls = wide("SHELLDLL_DefView");
        let worker_cls = wide("WorkerW");
        unsafe {
            let progman = FindWindowW(progman_cls.as_ptr(), std::ptr::null());
            if !progman.is_null() {
                let view = FindWindowExW(
                    progman,
                    std::ptr::null_mut(),
                    def_view_cls.as_ptr(),
                    std::ptr::null(),
                );
                if !view.is_null() {
                    return view;
                }
            }
            let desktop = GetDesktopWindow();
            let mut worker = std::ptr::null_mut();
            loop {
                worker = FindWindowExW(
                    desktop,
                    worker,
                    worker_cls.as_ptr(),
                    std::ptr::null(),
                );
                if worker.is_null() {
                    break;
                }
                let view = FindWindowExW(
                    worker,
                    std::ptr::null_mut(),
                    def_view_cls.as_ptr(),
                    std::ptr::null(),
                );
                if !view.is_null() {
                    return view;
                }
            }
            std::ptr::null_mut()
        }
    }

    // 把窗口所有者设为桌面窗口，使「显示桌面」不会把它最小化
    pub fn escape_show_desktop(win: &WebviewWindow) {
        let Ok(hwnd) = win.hwnd() else { return };
        let def_view = find_shell_def_view();
        if def_view.is_null() {
            return;
        }
        unsafe {
            SetWindowLongPtrW(hwnd.0, GWLP_HWNDPARENT, def_view as isize);
        }
    }
}

const WIDGET_W: f64 = 300.0;
const WIDGET_H: f64 = 380.0;
const MIN_W: f64 = 220.0;
const MIN_H: f64 = 200.0;
const MAX_W: f64 = 520.0;
const MAX_H: f64 = 640.0;

pub fn current_visible(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let guard = state.db.lock();
    match guard {
        Ok(conn) => settings::get_bool(&conn, "widget_visible", false).unwrap_or(false),
        Err(_) => false,
    }
}

fn saved_position(app: &AppHandle) -> Option<(f64, f64)> {
    let state = app.state::<AppState>();
    let guard = state.db.lock().ok()?;
    let x = settings::i64_opt(&guard, "widget_x");
    let y = settings::i64_opt(&guard, "widget_y");
    match (x, y) {
        (Some(x), Some(y)) => Some((x as f64, y as f64)),
        _ => None,
    }
}

fn saved_size(app: &AppHandle) -> (f64, f64) {
    let state = app.state::<AppState>();
    let guard = state.db.lock();
    let (w, h) = match guard.ok() {
        Some(conn) => (
            settings::i64_opt(&conn, "widget_w").unwrap_or(WIDGET_W as i64) as f64,
            settings::i64_opt(&conn, "widget_h").unwrap_or(WIDGET_H as i64) as f64,
        ),
        None => (WIDGET_W, WIDGET_H),
    };
    (w.clamp(MIN_W, MAX_W), h.clamp(MIN_H, MAX_H))
}

fn default_position(app: &AppHandle) -> (f64, f64) {
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let scale = monitor.scale_factor();
        let width = monitor.size().width as f64 / scale;
        return (width - WIDGET_W - 24.0, 48.0);
    }
    (24.0, 24.0)
}



fn ensure_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(w) = app.get_webview_window("widget") {
        return Ok(w);
    }
    let (x, y) = saved_position(app).unwrap_or_else(|| default_position(app));
    let (w, h) = saved_size(app);
    let builder = WebviewWindowBuilder::new(app, "widget", WebviewUrl::App("index.html".into()))
        .title("今日事")
        .inner_size(w, h)
        .min_inner_size(MIN_W, MIN_H)
        .max_inner_size(MAX_W, MAX_H)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .skip_taskbar(true)
        .shadow(false)
        .position(x, y)
        .visible(false)
        .accept_first_mouse(true);
    #[cfg(windows)]
    let builder = builder.always_on_bottom(true);
    let win = builder.build().map_err(|e| e.to_string())?;

    #[cfg(windows)]
    desktop_owner::escape_show_desktop(&win);

    #[cfg(target_os = "macos")]
    {
        if let Ok(ptr) = win.ns_window() {
            let ns_window: &objc2_app_kit::NSWindow =
                unsafe { &*(ptr as *const objc2_app_kit::NSWindow) };
            unsafe {
                // 固定在桌面图标层之上、普通窗口层之下（kCGDesktopIconWindowLevel + 1），
                // 既永远贴在桌面上不被应用窗口覆盖，又能正常接收鼠标与滚轮事件
                const DESKTOP_WIDGET_LEVEL: isize = -2147483602;
                ns_window.setLevel(DESKTOP_WIDGET_LEVEL);
                // 应用隐藏/最小化时挂件不跟着消失，并固定显示在所有桌面空间
                ns_window.setCanHide(false);
                ns_window.setHidesOnDeactivate(false);
                ns_window.setCollectionBehavior(
                    objc2_app_kit::NSWindowCollectionBehavior::CanJoinAllSpaces
                        | objc2_app_kit::NSWindowCollectionBehavior::Stationary
                        | objc2_app_kit::NSWindowCollectionBehavior::IgnoresCycle,
                );
            }
        }
    }

    let handle = app.clone();
    let window = win.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(pos) => {
            let scale = window.scale_factor().unwrap_or(1.0);
            let lx = (pos.x as f64 / scale).round() as i64;
            let ly = (pos.y as f64 / scale).round() as i64;
            let state = handle.state::<AppState>();
            let guard = state.db.lock();
            if let Ok(conn) = guard {
                let _ = settings::set_i64(&conn, "widget_x", lx);
                let _ = settings::set_i64(&conn, "widget_y", ly);
            }
        }
        WindowEvent::Resized(size) => {
            let scale = window.scale_factor().unwrap_or(1.0);
            let lw = ((size.width as f64 / scale).round() as i64).clamp(MIN_W as i64, MAX_W as i64);
            let lh = ((size.height as f64 / scale).round() as i64).clamp(MIN_H as i64, MAX_H as i64);
            let state = handle.state::<AppState>();
            let guard = state.db.lock();
            if let Ok(conn) = guard {
                let _ = settings::set_i64(&conn, "widget_w", lw);
                let _ = settings::set_i64(&conn, "widget_h", lh);
            }
        }
        _ => {}
    });
    Ok(win)
}

pub fn set_visible(app: &AppHandle, visible: bool) {
    let state = app.state::<AppState>();
    if let Ok(conn) = state.db.lock() {
        let _ = settings::set_bool(&conn, "widget_visible", visible);
    }
    if visible {
        if let Some(win) = app.get_webview_window("widget") {
            let _ = win.show();
            crate::tray::refresh_tray(app);
        } else {
            // 同步命令/菜单事件运行在主线程，直接创建 WebView 窗口会阻塞死锁，放到后台线程创建
            let app = app.clone();
            std::thread::spawn(move || {
                if let Ok(win) = ensure_window(&app) {
                    if current_visible(&app) {
                        let _ = win.show();
                    } else {
                        let _ = win.hide();
                    }
                }
                crate::tray::refresh_tray(&app);
            });
        }
    } else {
        if let Some(win) = app.get_webview_window("widget") {
            let _ = win.hide();
        }
        crate::tray::refresh_tray(app);
    }
}

pub fn toggle(app: &AppHandle) -> bool {
    let next = !current_visible(app);
    set_visible(app, next);
    next
}

pub fn restore(app: &AppHandle) {
    if current_visible(app) {
        if let Ok(win) = ensure_window(app) {
            let _ = win.show();
        }
    }
}

// macOS 上非激活窗口的 WKWebView 收不到 mouseenter/mouseleave，改由前端轮询光标是否在挂件窗口内
#[cfg(target_os = "macos")]
pub fn pointer_inside(app: &AppHandle) -> bool {
    let Some(win) = app.get_webview_window("widget") else {
        return false;
    };
    let Ok(ptr) = win.ns_window() else {
        return false;
    };
    unsafe {
        let ns_win = &*(ptr as *const objc2_app_kit::NSWindow);
        let frame = ns_win.frame();
        let mouse = objc2_app_kit::NSEvent::mouseLocation();
        mouse.x >= frame.origin.x
            && mouse.x <= frame.origin.x + frame.size.width
            && mouse.y >= frame.origin.y
            && mouse.y <= frame.origin.y + frame.size.height
    }
}

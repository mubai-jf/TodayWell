use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

#[cfg(target_os = "macos")]
fn launch_agent_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    let name = &app.package_info().name;
    let home = std::env::var_os("HOME")?;
    Some(
        std::path::PathBuf::from(home)
            .join("Library")
            .join("LaunchAgents")
            .join(format!("{name}.plist")),
    )
}

#[cfg(target_os = "macos")]
fn current_exe_path() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    Some(exe.to_string_lossy().to_string())
}

pub fn is_enabled(app: &AppHandle) -> bool {
    if !app.autolaunch().is_enabled().unwrap_or(false) {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        // plist 存在但指向旧路径（如开发版曾开启自启）时视为未开启，开启时会重写为当前应用路径
        if let (Some(path), Some(exe)) = (launch_agent_path(app), current_exe_path()) {
            if let Ok(content) = std::fs::read_to_string(&path) {
                return content.contains(&exe);
            }
        }
    }
    true
}

pub fn set_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if enabled {
        manager.enable().map_err(|e| e.to_string())
    } else {
        manager.disable().map_err(|e| e.to_string())
    }
}

/// 应用升级/移动后，如果自启已开启，把 LaunchAgent 里的可执行路径刷新为当前应用
pub fn refresh_if_enabled(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let manager = app.autolaunch();
        if manager.is_enabled().unwrap_or(false) {
            let _ = manager.enable();
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

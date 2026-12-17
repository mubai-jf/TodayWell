use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::tray;

pub const TOGGLE_SHORTCUT: &str = "CommandOrControl+Shift+Space";
pub const NEW_TODO_SHORTCUT: &str = "CommandOrControl+Alt+T";
pub const NEW_NOTE_SHORTCUT: &str = "CommandOrControl+Alt+N";

pub fn quick_new(app: &AppHandle, kind: &str) {
    tray::show_main(app);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let _ = app.emit(
        "app:focus-entry",
        serde_json::json!({ "date": today, "kind": kind }),
    );
}

pub fn register_shortcuts(app: &AppHandle) -> Result<(), String> {
    let gs = app.global_shortcut();
    gs.on_shortcut(TOGGLE_SHORTCUT, |app, _shortcut, event| {
        if event.state == ShortcutState::Pressed {
            tray::toggle_main(app);
        }
    })
    .map_err(|e| format!("{TOGGLE_SHORTCUT}: {e}"))?;
    gs.on_shortcut(NEW_TODO_SHORTCUT, |app, _shortcut, event| {
        if event.state == ShortcutState::Pressed {
            quick_new(app, "todo");
        }
    })
    .map_err(|e| format!("{NEW_TODO_SHORTCUT}: {e}"))?;
    gs.on_shortcut(NEW_NOTE_SHORTCUT, |app, _shortcut, event| {
        if event.state == ShortcutState::Pressed {
            quick_new(app, "note");
        }
    })
    .map_err(|e| format!("{NEW_NOTE_SHORTCUT}: {e}"))?;
    Ok(())
}

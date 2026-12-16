use crate::commands::{now_ms, AppState};
use crate::entries;
use crate::model::Entry;
use rusqlite::{params, Connection};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub const SCAN_INTERVAL_MS: u64 = 30_000;
pub const CATCH_UP_WINDOW_MS: i64 = 24 * 60 * 60 * 1000;

pub fn compute_due(entries: Vec<Entry>, now_ms: i64) -> Vec<Entry> {
    entries
        .into_iter()
        .filter(|e| {
            if e.deleted_at.is_some() || e.done_at.is_some() || e.reminder_fired != 0 {
                return false;
            }
            match e.reminder_at {
                Some(t) => t <= now_ms && t >= now_ms - CATCH_UP_WINDOW_MS,
                None => false,
            }
        })
        .collect()
}

pub fn scan_once(conn: &Connection, now_ms: i64) -> Result<Vec<Entry>, String> {
    let all = entries::all_for_reminder(conn)?;
    let due = compute_due(all, now_ms);
    for e in &due {
        conn.execute(
            "UPDATE entries SET reminder_fired = 1 WHERE id = ?1",
            params![e.id],
        )
        .map_err(|err| err.to_string())?;
    }
    Ok(due)
}

pub fn notify_due(app: &AppHandle, due: &[Entry]) {
    if due.is_empty() {
        return;
    }
    let notifier = app.notification();
    if due.len() == 1 {
        let e = &due[0];
        let _ = notifier.builder().title("今日事提醒").body(&e.title).show();
    } else {
        let _ = notifier
            .builder()
            .title("今日事提醒")
            .body(&format!("有 {} 条错过的提醒", due.len()))
            .show();
    }
    let _ = app.emit("entries:changed", ());
}

pub fn start_scanner(app: AppHandle) {
    loop {
        let now = now_ms();
        let due_result = {
            let state = app.state::<AppState>();
            let guard = state.db.lock();
            match guard {
                Ok(conn) => scan_once(&conn, now),
                Err(_) => Ok(Vec::new()),
            }
        };
        if let Ok(due) = due_result {
            notify_due(&app, &due);
        }
        std::thread::sleep(Duration::from_millis(SCAN_INTERVAL_MS));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::entries as repo;
    use crate::model::EntryInput;
    use std::path::Path;

    fn mem() -> Connection {
        open_database(Path::new(":memory:")).unwrap()
    }

    fn add_todo(conn: &Connection, id: &str, reminder_at: Option<i64>) {
        repo::create(
            conn,
            EntryInput {
                kind: "todo".into(),
                date: "2026-12-16".into(),
                time: None,
                title: Some(format!("t-{id}")),
                content: None,
                reminder_at,
            },
            1,
            id.into(),
        )
        .unwrap();
    }

    #[test]
    fn fires_due_once_and_skips_second_scan() {
        let conn = mem();
        add_todo(&conn, "a", Some(1000));
        let first = scan_once(&conn, 2000).unwrap();
        assert_eq!(first.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
        let second = scan_once(&conn, 2000).unwrap();
        assert!(second.is_empty());
        let e = repo::get(&conn, "a").unwrap().unwrap();
        assert_eq!(e.reminder_fired, 1);
    }

    #[test]
    fn not_yet_due_and_done_entries_are_skipped() {
        let conn = mem();
        add_todo(&conn, "future", Some(5000));
        add_todo(&conn, "done", Some(1000));
        repo::set_done(&conn, "done", true, 1500).unwrap();
        add_todo(&conn, "none", None);
        let due = scan_once(&conn, 2000).unwrap();
        assert!(due.is_empty());
    }

    #[test]
    fn catch_up_window_is_24_hours() {
        let conn = mem();
        let now = 100 * CATCH_UP_WINDOW_MS;
        add_todo(&conn, "in-window", Some(now - CATCH_UP_WINDOW_MS + 1));
        add_todo(&conn, "too-old", Some(now - CATCH_UP_WINDOW_MS - 1));
        let due = scan_once(&conn, now).unwrap();
        assert_eq!(
            due.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            vec!["in-window"]
        );
    }

    #[test]
    fn compute_due_boundaries() {
        let base = Entry {
            id: "x".into(),
            kind: "todo".into(),
            date: "2026-12-16".into(),
            time: None,
            title: "t".into(),
            content: String::new(),
            reminder_at: Some(1000),
            reminder_fired: 0,
            done_at: None,
            xp_awarded_at: None,
            deleted_at: None,
            created_at: 0,
            updated_at: 0,
        };
        assert_eq!(compute_due(vec![base.clone()], 1000).len(), 1);
        assert_eq!(compute_due(vec![base.clone()], 999).len(), 0);
        let mut fired = base.clone();
        fired.reminder_fired = 1;
        assert_eq!(compute_due(vec![fired], 2000).len(), 0);
        let mut done = base.clone();
        done.done_at = Some(1);
        assert_eq!(compute_due(vec![done], 2000).len(), 0);
        let mut old = base;
        old.reminder_at = Some(0);
        assert_eq!(compute_due(vec![old], CATCH_UP_WINDOW_MS + 1).len(), 0);
    }
}

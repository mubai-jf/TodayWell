use crate::commands::{now_ms, AppState};
use crate::entries;
use crate::model::Entry;
use rusqlite::{params, Connection};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub const SCAN_INTERVAL_MS: u64 = 30_000;
pub const CATCH_UP_WINDOW_MS: i64 = 24 * 60 * 60 * 1000;

static WAKE_GEN: AtomicU64 = AtomicU64::new(0);

fn waker() -> &'static (Mutex<()>, Condvar) {
    static WAKER: OnceLock<(Mutex<()>, Condvar)> = OnceLock::new();
    WAKER.get_or_init(|| (Mutex::new(()), Condvar::new()))
}

/// 本地数据变更后调用，让提醒巡检立即重新计算下一次触发时间。
pub fn wake() {
    WAKE_GEN.fetch_add(1, Ordering::SeqCst);
    let (lock, cv) = waker();
    let _guard = lock.lock().unwrap();
    cv.notify_all();
}

fn wait_for_wake(duration: Duration, observed_gen: u64) {
    let (lock, cv) = waker();
    let guard = lock.lock().unwrap();
    if WAKE_GEN.load(Ordering::SeqCst) == observed_gen {
        let _ = cv.wait_timeout(guard, duration);
    }
}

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
    let items: Vec<serde_json::Value> = due
        .iter()
        .map(|e| {
            serde_json::json!({
                "id": e.id,
                "title": e.title,
                "date": e.date,
                "time": e.time,
            })
        })
        .collect();
    let _ = app.emit("reminder:fired", serde_json::json!({ "items": items }));
    let _ = app.emit("entries:changed", ());
}

pub fn start_scanner(app: AppHandle) {
    loop {
        let observed_gen = WAKE_GEN.load(Ordering::SeqCst);
        let now = now_ms();
        let (due_result, next_at) = {
            let state = app.state::<AppState>();
            let guard = state.db.lock();
            match guard {
                Ok(conn) => {
                    let due = scan_once(&conn, now);
                    let next = entries::next_reminder_at(&conn, now).ok().flatten();
                    (due, next)
                }
                Err(_) => (Ok(Vec::new()), None),
            }
        };
        if let Ok(due) = due_result {
            notify_due(&app, &due);
        }
        let current = now_ms();
        let wait_ms = match next_at {
            Some(next) => (next - current).clamp(20, SCAN_INTERVAL_MS as i64),
            None => SCAN_INTERVAL_MS as i64,
        };
        wait_for_wake(Duration::from_millis(wait_ms as u64), observed_gen);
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
    fn next_reminder_at_returns_earliest_upcoming_unfired() {
        let conn = mem();
        add_todo(&conn, "past", Some(500));
        add_todo(&conn, "late", Some(5000));
        add_todo(&conn, "early", Some(3000));
        add_todo(&conn, "done", Some(2000));
        repo::set_done(&conn, "done", true, 1500).unwrap();
        assert_eq!(repo::next_reminder_at(&conn, 1000).unwrap(), Some(3000));
        scan_once(&conn, 1000).unwrap();
        assert_eq!(repo::next_reminder_at(&conn, 1000).unwrap(), Some(3000));
        assert_eq!(repo::next_reminder_at(&conn, 4000).unwrap(), Some(5000));
    }

    #[test]
    fn updating_reminder_time_resets_fired_flag_and_refires() {
        let conn = mem();
        add_todo(&conn, "a", Some(1000));
        assert_eq!(scan_once(&conn, 2000).unwrap().len(), 1);
        assert_eq!(repo::get(&conn, "a").unwrap().unwrap().reminder_fired, 1);

        // 仅修改标题，不应重置已触发标记
        repo::update(
            &conn,
            "a",
            crate::model::EntryPatch {
                title: Some("新标题".into()),
                ..Default::default()
            },
            2100,
        )
        .unwrap();
        assert_eq!(repo::get(&conn, "a").unwrap().unwrap().reminder_fired, 1);
        assert!(scan_once(&conn, 2200).unwrap().is_empty());

        // 修改提醒时间后应重置为未触发，到新时间再次提醒
        repo::update(
            &conn,
            "a",
            crate::model::EntryPatch {
                reminder_at: Some(Some(5000)),
                ..Default::default()
            },
            2300,
        )
        .unwrap();
        let updated = repo::get(&conn, "a").unwrap().unwrap();
        assert_eq!(updated.reminder_at, Some(5000));
        assert_eq!(updated.reminder_fired, 0);
        assert!(scan_once(&conn, 4000).unwrap().is_empty());
        let due = scan_once(&conn, 5000).unwrap();
        assert_eq!(due.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["a"]);
        assert_eq!(repo::get(&conn, "a").unwrap().unwrap().reminder_fired, 1);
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

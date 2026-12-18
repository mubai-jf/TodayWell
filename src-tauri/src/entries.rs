use crate::model::{Entry, EntryInput, EntryPatch};
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};

fn is_valid_date(date: &str) -> bool {
    date.len() == 10 && NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
}

fn is_valid_time(time: &str) -> bool {
    let bytes = time.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return false;
    }
    let hh: u32 = match time[0..2].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let mm: u32 = match time[3..5].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    hh < 24 && mm < 60
}

pub(crate) fn row_to_entry(row: &rusqlite::Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        kind: row.get(1)?,
        date: row.get(2)?,
        time: row.get(3)?,
        title: row.get(4)?,
        content: row.get(5)?,
        reminder_at: row.get(6)?,
        reminder_fired: row.get(7)?,
        done_at: row.get(8)?,
        xp_awarded_at: row.get(9)?,
        deleted_at: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

pub(crate) const SELECT_COLS: &str = "id, kind, date, time, title, content, reminder_at, reminder_fired, done_at, xp_awarded_at, deleted_at, created_at, updated_at";

fn get_active(conn: &Connection, id: &str) -> Result<Option<Entry>, String> {
    conn.query_row(
        &format!("SELECT {SELECT_COLS} FROM entries WHERE id = ?1 AND deleted_at IS NULL"),
        params![id],
        row_to_entry,
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn validate_entry(
    kind: &str,
    date: &str,
    time: &Option<String>,
    title: &str,
    content: &str,
) -> Result<(), String> {
    if kind != "todo" && kind != "note" {
        return Err("INVALID_KIND".into());
    }
    if !is_valid_date(date) {
        return Err("INVALID_DATE".into());
    }
    if let Some(t) = time {
        if !is_valid_time(t) {
            return Err("INVALID_TIME".into());
        }
    }
    if kind == "todo" && title.trim().is_empty() {
        return Err("TITLE_REQUIRED".into());
    }
    if kind == "todo" && title.chars().count() > 200 {
        return Err("TITLE_TOO_LONG".into());
    }
    if kind == "note" && content.trim().is_empty() {
        return Err("CONTENT_REQUIRED".into());
    }
    if kind == "note" && content.chars().count() > 2000 {
        return Err("CONTENT_TOO_LONG".into());
    }
    Ok(())
}

pub fn list_month(conn: &Connection, year: i32, month: u32) -> Result<Vec<Entry>, String> {
    if !(1..=12).contains(&month) {
        return Err("INVALID_MONTH".into());
    }
    let start = NaiveDate::from_ymd_opt(year, month, 1).ok_or("INVALID_MONTH")?;
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let end = NaiveDate::from_ymd_opt(ny, nm, 1).ok_or("INVALID_MONTH")?;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SELECT_COLS} FROM entries
             WHERE deleted_at IS NULL AND date >= ?1 AND date < ?2
             ORDER BY date, COALESCE(time, ''), created_at"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(
            params![start.format("%Y-%m-%d").to_string(), end.format("%Y-%m-%d").to_string()],
            row_to_entry,
        )
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn list_by_date(conn: &Connection, date: &str) -> Result<Vec<Entry>, String> {
    if !is_valid_date(date) {
        return Err("INVALID_DATE".into());
    }
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SELECT_COLS} FROM entries
             WHERE deleted_at IS NULL AND date = ?1
             ORDER BY kind, COALESCE(time, ''), created_at"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![date], row_to_entry)
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn list_all_active(conn: &Connection) -> Result<Vec<Entry>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SELECT_COLS} FROM entries WHERE deleted_at IS NULL ORDER BY date, kind, COALESCE(time, ''), created_at"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_entry)
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn list_overdue(conn: &Connection, today: &str, now_time: &str) -> Result<Vec<Entry>, String> {
    if !is_valid_date(today) {
        return Err("INVALID_DATE".into());
    }
    if !is_valid_time(now_time) {
        return Err("INVALID_TIME".into());
    }
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SELECT_COLS} FROM entries
             WHERE deleted_at IS NULL AND kind = 'todo' AND done_at IS NULL
               AND (date < ?1 OR (date = ?1 AND time IS NOT NULL AND time <= ?2))
             ORDER BY date, COALESCE(time, ''), created_at"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![today, now_time], row_to_entry)
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn get(conn: &Connection, id: &str) -> Result<Option<Entry>, String> {
    get_active(conn, id)
}

pub fn find_including_deleted(conn: &Connection, id: &str) -> Result<Option<Entry>, String> {
    conn.query_row(
        &format!("SELECT {SELECT_COLS} FROM entries WHERE id = ?1"),
        params![id],
        row_to_entry,
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub fn create(
    conn: &Connection,
    input: EntryInput,
    now_ms: i64,
    id: String,
) -> Result<Entry, String> {
    let kind = input.kind;
    let date = input.date;
    let time = if kind == "note" { None } else { input.time };
    let title = if kind == "note" {
        String::new()
    } else {
        input.title.unwrap_or_default()
    };
    let content = if kind == "todo" {
        String::new()
    } else {
        input.content.unwrap_or_default()
    };
    validate_entry(&kind, &date, &time, &title, &content)?;
    conn.execute(
        "INSERT INTO entries (id, kind, date, time, title, content, reminder_at, reminder_fired, done_at, xp_awarded_at, deleted_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, NULL, NULL, NULL, ?8, ?8)",
        params![id, kind, date, time, title, content, input.reminder_at, now_ms],
    )
    .map_err(|e| e.to_string())?;
    get_active(conn, &id)?.ok_or_else(|| "ENTRY_NOT_FOUND".into())
}

pub fn update(
    conn: &Connection,
    id: &str,
    patch: EntryPatch,
    now_ms: i64,
) -> Result<Entry, String> {
    let current = get_active(conn, id)?.ok_or_else(|| "ENTRY_NOT_FOUND".to_string())?;
    let kind = current.kind.clone();
    let date = patch.date.unwrap_or(current.date);
    let mut time = match patch.time {
        Some(v) => v,
        None => current.time,
    };
    if kind == "note" {
        time = None;
    }
    let mut title = patch.title.unwrap_or(current.title);
    let mut content = patch.content.unwrap_or(current.content);
    if kind == "note" {
        title = String::new();
    }
    if kind == "todo" {
        content = String::new();
    }
    validate_entry(&kind, &date, &time, &title, &content)?;
    let reminder_given = patch.reminder_at.is_some();
    let reminder_at = match patch.reminder_at {
        Some(v) => v,
        None => current.reminder_at,
    };
    let reminder_fired = if reminder_given { 0 } else { current.reminder_fired };
    let done_at = match patch.done_at {
        Some(v) => v,
        None => current.done_at,
    };
    conn.execute(
        "UPDATE entries SET date = ?2, time = ?3, title = ?4, content = ?5, reminder_at = ?6, reminder_fired = ?7, done_at = ?8, updated_at = ?9, dirty = 1 WHERE id = ?1",
        params![id, date, time, title, content, reminder_at, reminder_fired, done_at, now_ms],
    )
    .map_err(|e| e.to_string())?;
    get_active(conn, id)?.ok_or_else(|| "ENTRY_NOT_FOUND".into())
}

pub fn remove(conn: &Connection, id: &str, now_ms: i64) -> Result<(), String> {
    let changed = conn
        .execute(
            "UPDATE entries SET deleted_at = ?2, updated_at = ?2, dirty = 1 WHERE id = ?1 AND deleted_at IS NULL",
            params![id, now_ms],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("ENTRY_NOT_FOUND".into());
    }
    Ok(())
}

pub fn set_done(conn: &Connection, id: &str, done: bool, now_ms: i64) -> Result<Entry, String> {
    let current = get_active(conn, id)?.ok_or_else(|| "ENTRY_NOT_FOUND".to_string())?;
    if current.kind != "todo" {
        return Err("NOT_A_TODO".into());
    }
    let done_at: Option<i64> = if done { Some(now_ms) } else { None };
    conn.execute(
        "UPDATE entries SET done_at = ?2, updated_at = ?3, dirty = 1 WHERE id = ?1",
        params![id, done_at, now_ms],
    )
    .map_err(|e| e.to_string())?;
    get_active(conn, id)?.ok_or_else(|| "ENTRY_NOT_FOUND".into())
}

pub fn claim_todo_xp(conn: &Connection, id: &str, awarded_at: i64) -> Result<bool, String> {
    let changed = conn
        .execute(
            "UPDATE entries SET xp_awarded_at = ?2, dirty = 1 WHERE id = ?1 AND kind = 'todo' AND xp_awarded_at IS NULL",
            params![id, awarded_at],
        )
        .map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn count_todo_xp_awarded_between(
    conn: &Connection,
    from_ms: i64,
    to_ms: i64,
) -> Result<i64, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM entries WHERE kind = 'todo' AND xp_awarded_at IS NOT NULL AND xp_awarded_at >= ?1 AND xp_awarded_at < ?2",
        params![from_ms, to_ms],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

pub fn all_for_reminder(conn: &Connection) -> Result<Vec<Entry>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {SELECT_COLS} FROM entries
             WHERE deleted_at IS NULL AND kind = 'todo' AND done_at IS NULL AND reminder_at IS NOT NULL AND reminder_fired = 0
             ORDER BY reminder_at"
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_entry)
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// 返回今日 (已完成待办数, 待办总数, 备注总数)
pub fn today_stats(conn: &Connection, today: &str) -> Result<(i64, i64, i64), String> {
    if !is_valid_date(today) {
        return Err("INVALID_DATE".into());
    }
    conn.query_row(
        "SELECT
            COALESCE(SUM(CASE WHEN kind = 'todo' AND done_at IS NOT NULL THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN kind = 'todo' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN kind = 'note' THEN 1 ELSE 0 END), 0)
         FROM entries WHERE deleted_at IS NULL AND date = ?1",
        params![today],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(|e| e.to_string())
}

pub fn next_reminder_at(conn: &Connection, now_ms: i64) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT MIN(reminder_at) FROM entries
         WHERE deleted_at IS NULL AND kind = 'todo' AND done_at IS NULL AND reminder_fired = 0
           AND reminder_at IS NOT NULL AND reminder_at > ?1",
        params![now_ms],
        |r| r.get::<_, Option<i64>>(0),
    )
    .map_err(|e| e.to_string())
}

pub fn upsert_from_backup(conn: &Connection, e: Entry) -> Result<&'static str, String> {
    match find_including_deleted(conn, &e.id)? {
        None => {
            conn.execute(
                "INSERT INTO entries (id, kind, date, time, title, content, reminder_at, reminder_fired, done_at, xp_awarded_at, deleted_at, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    e.id, e.kind, e.date, e.time, e.title, e.content, e.reminder_at,
                    e.reminder_fired, e.done_at, e.xp_awarded_at, e.deleted_at, e.created_at, e.updated_at
                ],
            )
            .map_err(|err| err.to_string())?;
            Ok("created")
        }
        Some(local)
            if (local.deleted_at.is_some() && e.deleted_at.is_none())
                || e.updated_at > local.updated_at =>
        {
            conn.execute(
                "UPDATE entries SET date = ?2, time = ?3, title = ?4, content = ?5, reminder_at = ?6, reminder_fired = ?7, done_at = ?8, xp_awarded_at = ?9, deleted_at = ?10, updated_at = ?11, dirty = 1 WHERE id = ?1",
                params![
                    e.id, e.date, e.time, e.title, e.content, e.reminder_at,
                    e.reminder_fired, e.done_at, e.xp_awarded_at, e.deleted_at, e.updated_at
                ],
            )
            .map_err(|err| err.to_string())?;
            Ok("updated")
        }
        Some(_) => Ok("skipped"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use std::path::Path;

    fn mem() -> Connection {
        open_database(Path::new(":memory:")).unwrap()
    }

    fn todo_input(date: &str, title: &str) -> EntryInput {
        EntryInput {
            kind: "todo".into(),
            date: date.into(),
            time: None,
            title: Some(title.into()),
            content: None,
            reminder_at: None,
        }
    }

    fn note_input(date: &str, content: &str) -> EntryInput {
        EntryInput {
            kind: "note".into(),
            date: date.into(),
            time: Some("09:00".into()),
            title: None,
            content: Some(content.into()),
            reminder_at: None,
        }
    }

    #[test]
    fn create_validates_and_sets_defaults() {
        let conn = mem();
        let e = create(&conn, todo_input("2026-12-16", "写周报"), 1000, "id-1".into()).unwrap();
        assert_eq!(e.id, "id-1");
        assert_eq!(e.title, "写周报");
        assert_eq!(e.content, "");
        assert_eq!(e.xp_awarded_at, None);
        assert_eq!(e.created_at, 1000);
        assert_eq!(e.updated_at, 1000);
        assert_eq!(e.reminder_fired, 0);

        assert_eq!(create(&conn, todo_input("2026-12-16", "  "), 1, "x".into()).unwrap_err(), "TITLE_REQUIRED");
        assert_eq!(create(&conn, note_input("2026-12-16", ""), 1, "x".into()).unwrap_err(), "CONTENT_REQUIRED");
        assert_eq!(create(&conn, todo_input("2026-02-30", "hi"), 1, "x".into()).unwrap_err(), "INVALID_DATE");
        let bad_kind = EntryInput { kind: "event".into(), date: "2026-12-16".into(), ..todo_input("2026-12-16", "hi") };
        assert_eq!(create(&conn, bad_kind, 1, "x".into()).unwrap_err(), "INVALID_KIND");
        assert_eq!(create(&conn, todo_input("2026-12-16", "hi"), 1, "x".into()).unwrap().time, None);
        let note = create(&conn, note_input("2026-12-16", "随想"), 1, "n1".into()).unwrap();
        assert_eq!(note.time, None, "note time forced null");
        assert_eq!(note.title, "");
    }

    #[test]
    fn title_and_content_length_limits() {
        let conn = mem();
        let long_title = "字".repeat(201);
        assert_eq!(
            create(&conn, todo_input("2026-12-16", &long_title), 1, "t".into()).unwrap_err(),
            "TITLE_TOO_LONG"
        );
        assert!(create(&conn, todo_input("2026-12-16", &"字".repeat(200)), 1, "t200".into()).is_ok());
        let long_note = "记".repeat(2001);
        assert_eq!(
            create(&conn, note_input("2026-12-16", &long_note), 1, "n".into()).unwrap_err(),
            "CONTENT_TOO_LONG"
        );
        assert!(create(&conn, note_input("2026-12-16", &"记".repeat(2000)), 1, "n2000".into()).is_ok());
    }

    #[test]
    fn list_month_filters_range_and_soft_delete() {
        let conn = mem();
        create(&conn, todo_input("2026-11-30", "a"), 1, "a".into()).unwrap();
        create(&conn, todo_input("2026-12-01", "b"), 2, "b".into()).unwrap();
        create(&conn, todo_input("2026-12-31", "c"), 3, "c".into()).unwrap();
        create(&conn, todo_input("2027-01-01", "d"), 4, "d".into()).unwrap();
        remove(&conn, "b", 5).unwrap();
        let list = list_month(&conn, 2026, 12).unwrap();
        assert_eq!(list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["c"]);
        assert_eq!(list_month(&conn, 2026, 13).unwrap_err(), "INVALID_MONTH");
    }

    #[test]
    fn list_by_date_sorts_and_excludes_deleted() {
        let conn = mem();
        create(&conn, todo_input("2026-12-16", "t1"), 10, "t1".into()).unwrap();
        create(&conn, note_input("2026-12-16", "n1"), 11, "n1".into()).unwrap();
        create(&conn, todo_input("2026-12-17", "其他"), 12, "o".into()).unwrap();
        let list = list_by_date(&conn, "2026-12-16").unwrap();
        let ids: Vec<_> = list.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["n1", "t1"]); // kind: note < todo
    }

    #[test]
    fn list_overdue_pending_todos_only() {
        let conn = mem();
        create(&conn, todo_input("2026-12-14", "早"), 1, "a".into()).unwrap();
        create(&conn, todo_input("2026-12-15", "晚"), 1, "b".into()).unwrap();
        create(&conn, note_input("2026-12-14", "备注"), 1, "n".into()).unwrap();
        create(&conn, todo_input("2026-12-16", "今天"), 1, "today".into()).unwrap();
        set_done(&conn, "a", true, 200).unwrap();
        let list = list_overdue(&conn, "2026-12-16", "08:00").unwrap();
        assert_eq!(list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["b"]);
    }

    #[test]
    fn list_overdue_includes_today_with_passed_time_only() {
        let conn = mem();
        let mut timed = todo_input("2026-12-16", "带时刻");
        timed.time = Some("09:00".into());
        create(&conn, timed, 1, "timed".into()).unwrap();
        let mut later = todo_input("2026-12-16", "晚一点");
        later.time = Some("15:00".into());
        create(&conn, later, 1, "later".into()).unwrap();
        create(&conn, todo_input("2026-12-16", "无时刻"), 1, "notime".into()).unwrap();
        let list = list_overdue(&conn, "2026-12-16", "12:00").unwrap();
        assert_eq!(list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["timed"]);
        let list2 = list_overdue(&conn, "2026-12-16", "15:00").unwrap();
        assert_eq!(list2.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["timed", "later"]);
    }

    #[test]
    fn update_nonexistent_and_updated_at_and_tri_state() {
        let conn = mem();
        let err = update(&conn, "missing", EntryPatch::default(), 2).unwrap_err();
        assert_eq!(err, "ENTRY_NOT_FOUND");
        create(&conn, todo_input("2026-12-16", "原"), 100, "t".into()).unwrap();
        let updated = update(&conn, "t", EntryPatch { title: Some("新".into()), ..Default::default() }, 200).unwrap();
        assert_eq!(updated.title, "新");
        assert_eq!(updated.updated_at, 200);
        // 显式清空 time/reminder_at：先设置再置空
        let with_rem = update(&conn, "t", EntryPatch { reminder_at: Some(Some(999)), time: Some(Some("08:30".into())), ..Default::default() }, 300).unwrap();
        assert_eq!(with_rem.reminder_at, Some(999));
        assert_eq!(with_rem.time.as_deref(), Some("08:30"));
        let cleared = update(&conn, "t", EntryPatch { reminder_at: Some(None), time: Some(None), ..Default::default() }, 400).unwrap();
        assert_eq!(cleared.reminder_at, None);
        assert_eq!(cleared.time, None);
        assert_eq!(cleared.updated_at, 400);
    }

    #[test]
    fn remove_hides_entry() {
        let conn = mem();
        create(&conn, note_input("2026-12-16", "x"), 1, "n".into()).unwrap();
        remove(&conn, "n", 2).unwrap();
        assert!(get(&conn, "n").unwrap().is_none());
        assert!(list_month(&conn, 2026, 12).unwrap().is_empty());
        assert_eq!(remove(&conn, "n", 3).unwrap_err(), "ENTRY_NOT_FOUND");
    }

    #[test]
    fn set_done_and_claim_xp() {
        let conn = mem();
        create(&conn, todo_input("2026-12-16", "t"), 1, "t".into()).unwrap();
        create(&conn, note_input("2026-12-16", "n"), 1, "n".into()).unwrap();
        assert_eq!(set_done(&conn, "n", true, 2).unwrap_err(), "NOT_A_TODO");
        let done = set_done(&conn, "t", true, 500).unwrap();
        assert_eq!(done.done_at, Some(500));
        let undone = set_done(&conn, "t", false, 600).unwrap();
        assert_eq!(undone.done_at, None);
        assert!(claim_todo_xp(&conn, "t", 700).unwrap());
        assert!(!claim_todo_xp(&conn, "t", 800).unwrap());
        assert!(!claim_todo_xp(&conn, "n", 800).unwrap());
        assert_eq!(count_todo_xp_awarded_between(&conn, 700, 701).unwrap(), 1);
        assert_eq!(count_todo_xp_awarded_between(&conn, 0, 700).unwrap(), 0);
        assert_eq!(count_todo_xp_awarded_between(&conn, 700, 900).unwrap(), 1);
    }

    #[test]
    fn all_for_reminder_filters() {
        let conn = mem();
        let mut a = todo_input("2026-12-16", "a");
        a.reminder_at = Some(1000);
        let mut b = todo_input("2026-12-16", "b");
        b.reminder_at = Some(900);
        create(&conn, a, 1, "a".into()).unwrap();
        create(&conn, b, 1, "b".into()).unwrap();
        set_done(&conn, "a", true, 2).unwrap();
        let list = all_for_reminder(&conn).unwrap();
        assert_eq!(list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["b"]);
    }

    #[test]
    fn today_stats_counts_todos_and_notes() {
        let conn = mem();
        create(&conn, todo_input("2026-12-16", "a"), 1, "a".into()).unwrap();
        create(&conn, todo_input("2026-12-16", "b"), 1, "b".into()).unwrap();
        create(&conn, note_input("2026-12-16", "n1"), 1, "n1".into()).unwrap();
        create(&conn, note_input("2026-12-16", "n2"), 1, "n2".into()).unwrap();
        create(&conn, todo_input("2026-12-17", "other"), 1, "o".into()).unwrap();
        remove(&conn, "n2", 2).unwrap();
        set_done(&conn, "a", true, 3).unwrap();
        assert_eq!(today_stats(&conn, "2026-12-16").unwrap(), (1, 2, 1));
        assert_eq!(today_stats(&conn, "2026-12-17").unwrap(), (0, 1, 0));
    }

    #[test]
    fn upsert_from_backup_three_branches() {
        let conn = mem();
        let base = create(&conn, todo_input("2026-12-16", "原"), 100, "t".into()).unwrap();
        let mut newer = base.clone();
        newer.title = "新".into();
        newer.updated_at = 200;
        assert_eq!(upsert_from_backup(&conn, newer).unwrap(), "updated");
        assert_eq!(get(&conn, "t").unwrap().unwrap().title, "新");

        let mut older = base.clone();
        older.title = "旧".into();
        older.updated_at = 50;
        assert_eq!(upsert_from_backup(&conn, older).unwrap(), "skipped");
        assert_eq!(get(&conn, "t").unwrap().unwrap().title, "新");

        let mut fresh = base.clone();
        fresh.id = "new-id".into();
        fresh.title = "新条目".into();
        assert_eq!(upsert_from_backup(&conn, fresh).unwrap(), "created");
        assert_eq!(get(&conn, "new-id").unwrap().unwrap().title, "新条目");
        assert!(find_including_deleted(&conn, "t").unwrap().is_some());
    }
}

use crate::entries;
use crate::model::{ProfileState, Title};
use crate::settings;
use chrono::{Datelike, Local, NaiveDate, TimeZone};
use rusqlite::Connection;

pub const XP_TODO_DONE: i64 = 10;
pub const XP_DAILY_RECORD: i64 = 5;
pub const WEEKLY_TODO_XP_LIMIT: i64 = 15;
pub const MAX_LEVEL: i32 = 15;

pub struct TitleDef {
    pub id: &'static str,
    pub name: &'static str,
    pub min_level: i32,
}

pub const TITLES: [TitleDef; 10] = [
    TitleDef { id: "sprout", name: "小芽芽", min_level: 1 },
    TitleDef { id: "new-leaf", name: "新芽", min_level: 2 },
    TitleDef { id: "sapling", name: "小树苗", min_level: 3 },
    TitleDef { id: "sunny-seedling", name: "向阳苗", min_level: 5 },
    TitleDef { id: "vine", name: "小青藤", min_level: 7 },
    TitleDef { id: "bloom", name: "会开花", min_level: 9 },
    TitleDef { id: "fruit-tree", name: "小果树", min_level: 11 },
    TitleDef { id: "evergreen", name: "常青树", min_level: 13 },
    TitleDef { id: "little-sun", name: "小太阳", min_level: 14 },
    TitleDef { id: "star-of-today", name: "今日之星", min_level: 15 },
];

pub fn level_start_xp(level: i32) -> i64 {
    let l = level.clamp(1, MAX_LEVEL) as i64;
    (1..l).map(|k| 50 + (k - 1) * 30).sum()
}

pub fn level_for_xp(xp: i64) -> i32 {
    let mut level = 1;
    while level < MAX_LEVEL && xp >= level_start_xp(level + 1) {
        level += 1;
    }
    level
}

pub fn next_level_xp(xp: i64) -> i64 {
    let level = level_for_xp(xp);
    if level >= MAX_LEVEL {
        level_start_xp(MAX_LEVEL)
    } else {
        level_start_xp(level + 1)
    }
}

pub fn titles_for_level(level: i32) -> Vec<Title> {
    TITLES
        .iter()
        .filter(|t| t.min_level <= level)
        .map(|t| Title {
            id: t.id.to_string(),
            name: t.name.to_string(),
            min_level: t.min_level,
        })
        .collect()
}

pub fn all_titles() -> Vec<Title> {
    TITLES
        .iter()
        .map(|t| Title {
            id: t.id.to_string(),
            name: t.name.to_string(),
            min_level: t.min_level,
        })
        .collect()
}

fn local_midnight_ms(d: NaiveDate) -> i64 {
    let naive = d.and_hms_opt(0, 0, 0).unwrap();
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|x| x.timestamp_millis())
        .unwrap_or_else(|| naive.and_utc().timestamp_millis())
}

pub fn week_range(now_ms: i64) -> (i64, i64) {
    let dt = Local
        .timestamp_millis_opt(now_ms)
        .single()
        .unwrap_or_else(Local::now);
    let date = dt.date_naive();
    let offset = date.weekday().num_days_from_monday() as i64;
    let monday = date - chrono::Duration::days(offset);
    let next_monday = monday + chrono::Duration::days(7);
    (local_midnight_ms(monday), local_midnight_ms(next_monday))
}

pub fn get_state(conn: &Connection, now_ms: i64) -> Result<ProfileState, String> {
    let xp = settings::get_i64(conn, "xp", 0)?;
    let level = level_for_xp(xp);
    let unlocked = titles_for_level(level);
    let unlocked_title_ids: Vec<String> = unlocked.iter().map(|t| t.id.clone()).collect();
    let selected = settings::get_string(conn, "selected_title", None)?;
    let current_title_id = match selected {
        Some(id) if unlocked_title_ids.contains(&id) => id,
        _ => unlocked_title_ids
            .last()
            .cloned()
            .unwrap_or_else(|| "sprout".to_string()),
    };
    let (from, to) = week_range(now_ms);
    let weekly_done_count = entries::count_todo_xp_awarded_between(conn, from, to)?;
    Ok(ProfileState {
        xp,
        level,
        level_start_xp: level_start_xp(level),
        next_level_xp: next_level_xp(xp),
        is_max_level: level >= MAX_LEVEL,
        current_title_id,
        unlocked_title_ids,
        titles: all_titles(),
        weekly_done_count,
        weekly_limit: WEEKLY_TODO_XP_LIMIT,
    })
}

/// 标记本地档案（经验 / 称号 / 每日加分日期）有未推送改动，等待下一次同步。
pub fn mark_dirty(conn: &Connection) -> Result<(), String> {
    settings::set_bool(conn, "profile_dirty", true)
}

pub fn select_title(conn: &Connection, title_id: &str, now_ms: i64) -> Result<ProfileState, String> {
    let def = TITLES
        .iter()
        .find(|t| t.id == title_id)
        .ok_or_else(|| "TITLE_LOCKED".to_string())?;
    let xp = settings::get_i64(conn, "xp", 0)?;
    let level = level_for_xp(xp);
    if def.min_level > level {
        return Err("TITLE_LOCKED".into());
    }
    settings::set_string(conn, "selected_title", title_id)?;
    mark_dirty(conn)?;
    get_state(conn, now_ms)
}

pub fn on_record_created(
    conn: &Connection,
    now_ms: i64,
    today: &str,
) -> Result<(ProfileState, bool), String> {
    let last = settings::get_string(conn, "last_record_bonus_date", None)?;
    if last.as_deref() == Some(today) {
        return Ok((get_state(conn, now_ms)?, false));
    }
    let xp_before = settings::get_i64(conn, "xp", 0)?;
    let xp_after = xp_before + XP_DAILY_RECORD;
    settings::set_i64(conn, "xp", xp_after)?;
    settings::set_string(conn, "last_record_bonus_date", today)?;
    mark_dirty(conn)?;
    let state = get_state(conn, now_ms)?;
    let leveled_up = state.level > level_for_xp(xp_before);
    Ok((state, leveled_up))
}

pub fn on_todo_done(
    conn: &Connection,
    id: &str,
    now_ms: i64,
) -> Result<(ProfileState, bool, bool), String> {
    let (from, to) = week_range(now_ms);
    let count = entries::count_todo_xp_awarded_between(conn, from, to)?;
    if count >= WEEKLY_TODO_XP_LIMIT {
        return Ok((get_state(conn, now_ms)?, false, true));
    }
    if entries::claim_todo_xp(conn, id, now_ms)? {
        let xp_before = settings::get_i64(conn, "xp", 0)?;
        let xp_after = xp_before + XP_TODO_DONE;
        settings::set_i64(conn, "xp", xp_after)?;
        mark_dirty(conn)?;
        let state = get_state(conn, now_ms)?;
        let leveled_up = state.level > level_for_xp(xp_before);
        Ok((state, leveled_up, false))
    } else {
        Ok((get_state(conn, now_ms)?, false, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::entries as repo;
    use crate::model::EntryInput;
    use chrono::TimeZone;
    use std::path::Path;

    fn mem() -> Connection {
        open_database(Path::new(":memory:")).unwrap()
    }

    fn todo(conn: &Connection, id: &str) -> String {
        repo::create(
            conn,
            EntryInput {
                kind: "todo".into(),
                date: "2026-12-16".into(),
                time: None,
                title: Some(format!("t-{id}")),
                content: None,
                reminder_at: None,
            },
            1,
            id.to_string(),
        )
        .unwrap();
        id.to_string()
    }

    #[test]
    fn level_curve_boundaries() {
        assert_eq!(level_for_xp(0), 1);
        assert_eq!(level_for_xp(level_start_xp(2) - 1), 1);
        assert_eq!(level_for_xp(level_start_xp(2)), 2);
        assert_eq!(level_for_xp(level_start_xp(3) - 1), 2);
        assert_eq!(level_for_xp(level_start_xp(3)), 3);
        assert_eq!(level_start_xp(15), 3430);
        assert_eq!(level_for_xp(3429), 14);
        assert_eq!(level_for_xp(3430), 15);
        assert_eq!(level_for_xp(99999), 15);
        assert_eq!(next_level_xp(3430), 3430);
        assert_eq!(next_level_xp(0), 50);
        let mut prev = 0;
        for l in 2..=15 {
            let cur = level_start_xp(l);
            assert!(cur > prev);
            prev = cur;
        }
        let mins: Vec<i32> = TITLES.iter().map(|t| t.min_level).collect();
        assert_eq!(mins, vec![1, 2, 3, 5, 7, 9, 11, 13, 14, 15]);
        assert_eq!(titles_for_level(1).len(), 1);
        assert_eq!(titles_for_level(15).len(), 10);
    }

    #[test]
    fn week_range_is_monday_local_bounds() {
        // 2026-12-16 is Wednesday
        let wed = Local.with_ymd_and_hms(2026, 12, 16, 10, 0, 0).unwrap().timestamp_millis();
        let (from, to) = week_range(wed);
        let mon = Local.with_ymd_and_hms(2026, 12, 14, 0, 0, 0).unwrap().timestamp_millis();
        let next_mon = Local.with_ymd_and_hms(2026, 12, 21, 0, 0, 0).unwrap().timestamp_millis();
        assert_eq!(from, mon);
        assert_eq!(to, next_mon);
        let sun_late = Local.with_ymd_and_hms(2026, 12, 20, 23, 59, 59).unwrap().timestamp_millis();
        let (f2, t2) = week_range(sun_late);
        assert_eq!((f2, t2), (mon, next_mon));
    }

    #[test]
    fn todo_done_awards_once_and_respects_weekly_quota() {
        let conn = mem();
        let wed = Local.with_ymd_and_hms(2026, 12, 16, 10, 0, 0).unwrap().timestamp_millis();
        let id = todo(&conn, "t1");
        let (state, leveled, quota) = on_todo_done(&conn, &id, wed).unwrap();
        assert_eq!(state.xp, 10);
        assert!(!leveled && !quota);
        // 二次调用不重复加
        let (state, _, _) = on_todo_done(&conn, &id, wed).unwrap();
        assert_eq!(state.xp, 10);

        // 本周再完成 14 条（达到 15 条上限）
        for i in 2..=15 {
            let id = todo(&conn, &format!("t{i}"));
            let (s, _, _) = on_todo_done(&conn, &id, wed).unwrap();
            assert_eq!(s.xp, 10 * i as i64);
        }
        let count = entries::count_todo_xp_awarded_between(&conn, week_range(wed).0, week_range(wed).1).unwrap();
        assert_eq!(count, 15);

        // 第 16 条超出额度
        let id16 = todo(&conn, "t16");
        let (state, leveled, quota) = on_todo_done(&conn, &id16, wed).unwrap();
        assert!(quota && !leveled);
        assert_eq!(state.xp, 150);
        assert_eq!(state.weekly_done_count, 15);
        assert!(repo::get(&conn, &id16).unwrap().unwrap().xp_awarded_at.is_none());

        // 下周一额度重置
        let next_mon = Local.with_ymd_and_hms(2026, 12, 21, 9, 0, 0).unwrap().timestamp_millis();
        let (state, _, quota) = on_todo_done(&conn, &id16, next_mon).unwrap();
        assert!(!quota);
        assert_eq!(state.xp, 160);
    }

    #[test]
    fn daily_record_bonus_once_per_day_and_level_up() {
        let conn = mem();
        let wed = Local.with_ymd_and_hms(2026, 12, 16, 10, 0, 0).unwrap().timestamp_millis();
        let (s1, l1) = on_record_created(&conn, wed, "2026-12-16").unwrap();
        assert_eq!(s1.xp, 5);
        assert!(!l1);
        let (s2, _) = on_record_created(&conn, wed, "2026-12-16").unwrap();
        assert_eq!(s2.xp, 5);
        let (s3, _) = on_record_created(&conn, wed, "2026-12-17").unwrap();
        assert_eq!(s3.xp, 10);

        // 推到升级阈值：xp 45 → 完成待办 +10 → 55 跨过 Lv2(50)
        settings::set_i64(&conn, "xp", 45).unwrap();
        let id = todo(&conn, "t1");
        let (state, leveled, _) = on_todo_done(&conn, &id, wed).unwrap();
        assert_eq!(state.xp, 55);
        assert_eq!(state.level, 2);
        assert!(leveled);
    }

    #[test]
    fn select_title_locking_and_persistence() {
        let conn = mem();
        let wed = Local.with_ymd_and_hms(2026, 12, 16, 10, 0, 0).unwrap().timestamp_millis();
        settings::set_i64(&conn, "xp", 140).unwrap(); // Lv3
        let state = select_title(&conn, "sapling", wed).unwrap();
        assert_eq!(state.current_title_id, "sapling");
        assert_eq!(state.level, 3);
        assert_eq!(state.unlocked_title_ids, vec!["sprout", "new-leaf", "sapling"]);
        assert_eq!(select_title(&conn, "vine", wed).unwrap_err(), "TITLE_LOCKED");
        assert_eq!(select_title(&conn, "nope", wed).unwrap_err(), "TITLE_LOCKED");
        // 持久化
        let reloaded = get_state(&conn, wed).unwrap();
        assert_eq!(reloaded.current_title_id, "sapling");
    }
}

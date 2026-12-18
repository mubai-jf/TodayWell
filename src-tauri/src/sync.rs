use crate::entries;
use crate::model::Entry;
use crate::settings;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

pub const SYNC_PATH: &str = "/app-api/todaywell/sync";

#[derive(Debug, Clone, Serialize)]
pub struct SyncEntry {
    pub id: String,
    pub kind: String,
    pub date: String,
    pub time: Option<String>,
    pub title: String,
    pub content: String,
    pub reminder_at: Option<i64>,
    pub reminder_fired: i64,
    pub done_at: Option<i64>,
    pub xp_awarded_at: Option<i64>,
    pub deleted_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub base_rev: Option<i64>,
}

impl SyncEntry {
    fn from_entry(e: Entry, base_rev: Option<i64>) -> Self {
        SyncEntry {
            id: e.id,
            kind: e.kind,
            date: e.date,
            time: e.time,
            title: e.title,
            content: e.content,
            reminder_at: e.reminder_at,
            reminder_fired: e.reminder_fired,
            done_at: e.done_at,
            xp_awarded_at: e.xp_awarded_at,
            deleted_at: e.deleted_at,
            created_at: e.created_at,
            updated_at: e.updated_at,
            base_rev,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncProfile {
    pub xp: i64,
    pub selected_title: Option<String>,
    pub last_record_bonus_date: Option<String>,
    pub base_rev: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncRequest {
    pub cursor: i64,
    pub entries: Vec<SyncEntry>,
    pub profile: Option<SyncProfile>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RemoteEntry {
    pub id: String,
    pub kind: String,
    pub date: String,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub reminder_at: Option<i64>,
    #[serde(default)]
    pub reminder_fired: i64,
    #[serde(default)]
    pub done_at: Option<i64>,
    #[serde(default)]
    pub xp_awarded_at: Option<i64>,
    #[serde(default)]
    pub deleted_at: Option<i64>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    pub server_rev: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Accepted {
    pub id: String,
    pub server_rev: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Conflict {
    pub local_id: String,
    pub server_entry: RemoteEntry,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RemoteProfile {
    #[serde(default)]
    pub xp: i64,
    #[serde(default)]
    pub selected_title: Option<String>,
    #[serde(default)]
    pub last_record_bonus_date: Option<String>,
    #[serde(default)]
    pub server_rev: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SyncResponse {
    #[serde(default)]
    pub cursor: i64,
    #[serde(default)]
    pub entries: Vec<RemoteEntry>,
    #[serde(default)]
    pub profile: Option<RemoteProfile>,
    #[serde(default)]
    pub accepted: Vec<Accepted>,
    #[serde(default)]
    pub conflicts: Vec<Conflict>,
    #[serde(default)]
    pub profile_conflict: Option<RemoteProfile>,
}

/// 本地档案值（用于判断推送期间是否又被改动）
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileValues {
    pub xp: i64,
    pub selected_title: Option<String>,
    pub last_record_bonus_date: Option<String>,
}

/// 本次推送出去的快照，响应回来后用于判断推送期间本地是否又被改过
#[derive(Debug, Clone)]
pub struct PushedSnapshot {
    pub entries: Vec<(String, i64)>,
    pub profile: Option<SyncProfile>,
    pub profile_values: ProfileValues,
}

fn local_profile_values(conn: &Connection) -> Result<ProfileValues, String> {
    Ok(ProfileValues {
        xp: settings::get_i64(conn, "xp", 0)?,
        selected_title: settings::get_string(conn, "selected_title", None)?,
        last_record_bonus_date: settings::get_string(conn, "last_record_bonus_date", None)?,
    })
}

fn collect_dirty_entries(conn: &Connection) -> Result<Vec<SyncEntry>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {}, base_rev FROM entries WHERE dirty = 1 ORDER BY updated_at, id",
            entries::SELECT_COLS
        ))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            let base_rev: Option<i64> = row.get(13)?;
            Ok((entries::row_to_entry(row)?, base_rev))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (e, base_rev) = row.map_err(|e| e.to_string())?;
        out.push(SyncEntry::from_entry(e, base_rev));
    }
    Ok(out)
}

/// 组装一次同步请求：所有脏条目（含墓碑）+ 脏档案 + 本地游标。
pub fn prepare_request(conn: &Connection) -> Result<(SyncRequest, PushedSnapshot), String> {
    let cursor = settings::get_i64(conn, "sync_cursor", 0)?;
    let entries = collect_dirty_entries(conn)?;
    let profile_dirty = settings::get_bool(conn, "profile_dirty", false)?;
    let profile_values = local_profile_values(conn)?;
    let profile_base_rev = settings::get_i64(conn, "profile_base_rev", 0)?;
    // 默认空白档案（从未记过任何东西）且从未同步过：不主动推送，避免新设备首次登录把服务端已有档案顶成冲突
    let pristine = profile_values.xp == 0
        && profile_values.selected_title.is_none()
        && profile_values.last_record_bonus_date.is_none();
    let profile = if profile_dirty && !(pristine && profile_base_rev == 0) {
        Some(SyncProfile {
            xp: profile_values.xp,
            selected_title: profile_values.selected_title.clone(),
            last_record_bonus_date: profile_values.last_record_bonus_date.clone(),
            base_rev: profile_base_rev,
        })
    } else {
        None
    };
    let snapshot = PushedSnapshot {
        entries: entries
            .iter()
            .map(|e| (e.id.clone(), e.updated_at))
            .collect(),
        profile: profile.clone(),
        profile_values,
    };
    Ok((
        SyncRequest {
            cursor,
            entries,
            profile,
        },
        snapshot,
    ))
}

fn save_conflict(
    conn: &Connection,
    kind: &str,
    local_json: &str,
    server_json: &str,
    now_ms: i64,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO conflicts (id, kind, local_json, server_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            uuid::Uuid::new_v4().to_string(),
            kind,
            local_json,
            server_json,
            now_ms
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// 用服务端条目覆盖本地（不存在则插入），并记为已同步（dirty=0, base_rev=server_rev）。
fn adopt_remote_entry(conn: &Connection, r: &RemoteEntry) -> Result<(), String> {
    let exists: Option<String> = conn
        .query_row(
            "SELECT id FROM entries WHERE id = ?1",
            params![r.id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if exists.is_some() {
        conn.execute(
            "UPDATE entries SET kind = ?2, date = ?3, time = ?4, title = ?5, content = ?6, reminder_at = ?7, reminder_fired = ?8, done_at = ?9, xp_awarded_at = ?10, deleted_at = ?11, created_at = ?12, updated_at = ?13, base_rev = ?14, dirty = 0 WHERE id = ?1",
            params![
                r.id, r.kind, r.date, r.time, r.title, r.content, r.reminder_at, r.reminder_fired,
                r.done_at, r.xp_awarded_at, r.deleted_at, r.created_at, r.updated_at, r.server_rev
            ],
        )
        .map_err(|e| e.to_string())?;
    } else {
        conn.execute(
            "INSERT INTO entries (id, kind, date, time, title, content, reminder_at, reminder_fired, done_at, xp_awarded_at, deleted_at, created_at, updated_at, base_rev, dirty)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0)",
            params![
                r.id, r.kind, r.date, r.time, r.title, r.content, r.reminder_at, r.reminder_fired,
                r.done_at, r.xp_awarded_at, r.deleted_at, r.created_at, r.updated_at, r.server_rev
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn adopt_remote_profile(conn: &Connection, p: &RemoteProfile) -> Result<(), String> {
    settings::set_i64(conn, "xp", p.xp)?;
    match p.selected_title.as_deref() {
        Some(v) if !v.is_empty() => settings::set_string(conn, "selected_title", v)?,
        _ => settings::set_json(conn, "selected_title", &Value::Null)?,
    }
    match p.last_record_bonus_date.as_deref() {
        Some(v) if !v.is_empty() => settings::set_string(conn, "last_record_bonus_date", v)?,
        _ => settings::set_json(conn, "last_record_bonus_date", &Value::Null)?,
    }
    settings::set_i64(conn, "profile_base_rev", p.server_rev)?;
    settings::set_bool(conn, "profile_dirty", false)?;
    Ok(())
}

/// 应用一次同步响应（全部改动在一个事务里）。
pub fn apply_response(
    conn: &Connection,
    snapshot: &PushedSnapshot,
    resp: &SyncResponse,
    now_ms: i64,
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

    // 1. 推送成功：回写 base_rev；若期间本地又改过（updated_at 变了）则保持 dirty
    for a in &resp.accepted {
        let pushed_updated = snapshot
            .entries
            .iter()
            .find(|(id, _)| id == &a.id)
            .map(|(_, u)| *u);
        if let Some(u) = pushed_updated {
            tx.execute(
                "UPDATE entries SET base_rev = ?2, dirty = CASE WHEN updated_at = ?3 THEN 0 ELSE dirty END WHERE id = ?1",
                params![a.id, a.server_rev, u],
            )
            .map_err(|e| e.to_string())?;
        }
    }

    let mut handled: HashSet<String> = resp.accepted.iter().map(|a| a.id.clone()).collect();

    // 2. 推送冲突：本地副本落入 conflicts 表，本地采用服务端版本
    for c in &resp.conflicts {
        let local_json = match entries::find_including_deleted(&tx, &c.local_id)? {
            Some(e) => serde_json::to_string(&e).map_err(|e| e.to_string())?,
            None => Value::Null.to_string(),
        };
        let server_json = serde_json::to_string(&c.server_entry).map_err(|e| e.to_string())?;
        save_conflict(&tx, "entry", &local_json, &server_json, now_ms)?;
        adopt_remote_entry(&tx, &c.server_entry)?;
        handled.insert(c.local_id.clone());
    }

    // 3. 拉取增量：逐条与本地合并
    for r in &resp.entries {
        if handled.contains(&r.id) {
            continue;
        }
        let local_flag: Option<(i64, Option<i64>)> = tx
            .query_row(
                "SELECT dirty, base_rev FROM entries WHERE id = ?1",
                params![r.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some((dirty, base_rev)) = local_flag {
            if dirty != 0 {
                if base_rev == Some(r.server_rev) {
                    // 服务端这条就是本地改动所基于的版本 → 保留本地，下一轮推送覆盖
                    continue;
                }
                let local_json = match entries::find_including_deleted(&tx, &r.id)? {
                    Some(e) => serde_json::to_string(&e).map_err(|e| e.to_string())?,
                    None => Value::Null.to_string(),
                };
                let server_json = serde_json::to_string(r).map_err(|e| e.to_string())?;
                save_conflict(&tx, "entry", &local_json, &server_json, now_ms)?;
            }
        }
        adopt_remote_entry(&tx, r)?;
        handled.insert(r.id.clone());
    }

    // 4. 档案
    let local_after = local_profile_values(&tx)?;
    if let Some(pc) = &resp.profile_conflict {
        let local_json = serde_json::to_string(&local_after).map_err(|e| e.to_string())?;
        let server_json = serde_json::to_string(pc).map_err(|e| e.to_string())?;
        save_conflict(&tx, "profile", &local_json, &server_json, now_ms)?;
        adopt_remote_profile(&tx, pc)?;
    } else if let Some(p) = &resp.profile {
        if local_after == snapshot.profile_values {
            adopt_remote_profile(&tx, p)?;
        } else if snapshot.profile.is_some() {
            // 本次推送的档案已被接受，但飞行期间本地又改了：保留本地并保持 dirty，下一轮基于新版本推送
            settings::set_i64(&tx, "profile_base_rev", p.server_rev)?;
        } else {
            // 飞行期间本地改了档案，同时服务端也被其它端改了 → 冲突
            let local_json = serde_json::to_string(&local_after).map_err(|e| e.to_string())?;
            let server_json = serde_json::to_string(p).map_err(|e| e.to_string())?;
            save_conflict(&tx, "profile", &local_json, &server_json, now_ms)?;
            adopt_remote_profile(&tx, p)?;
        }
    }

    // 5. 游标与同步时间
    settings::set_i64(&tx, "sync_cursor", resp.cursor)?;
    settings::set_i64(&tx, "last_sync_at", now_ms)?;
    settings::set_string(&tx, "last_sync_error", "")?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::model::{EntryInput, EntryPatch};
    use std::path::Path;

    fn mem() -> Connection {
        open_database(Path::new(":memory:")).unwrap()
    }

    fn todo(conn: &Connection, id: &str, title: &str, now: i64) {
        entries::create(
            conn,
            EntryInput {
                kind: "todo".into(),
                date: "2026-12-17".into(),
                time: None,
                title: Some(title.into()),
                content: None,
                reminder_at: None,
            },
            now,
            id.into(),
        )
        .unwrap();
    }

    fn remote_entry(id: &str, title: &str, server_rev: i64, updated_at: i64) -> RemoteEntry {
        RemoteEntry {
            id: id.into(),
            kind: "todo".into(),
            date: "2026-12-17".into(),
            time: None,
            title: title.into(),
            content: String::new(),
            reminder_at: None,
            reminder_fired: 0,
            done_at: None,
            xp_awarded_at: None,
            deleted_at: None,
            created_at: 1,
            updated_at,
            server_rev,
        }
    }

    fn dirty_of(conn: &Connection, id: &str) -> (i64, Option<i64>) {
        conn.query_row(
            "SELECT dirty, base_rev FROM entries WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    }

    #[test]
    fn push_accepted_updates_base_rev_and_cursor() {
        let conn = mem();
        todo(&conn, "a", "写周报", 100);
        let (req, snap) = prepare_request(&conn).unwrap();
        assert_eq!(req.cursor, 0);
        assert_eq!(req.entries.len(), 1);
        assert_eq!(req.entries[0].base_rev, None);
        assert_eq!(req.entries[0].title, "写周报");
        assert!(req.profile.is_none(), "空白档案且从未同步过时不主动推送");
        let resp = SyncResponse {
            cursor: 5,
            entries: vec![],
            profile: Some(RemoteProfile {
                xp: 0,
                selected_title: None,
                last_record_bonus_date: None,
                server_rev: 2,
            }),
            accepted: vec![Accepted {
                id: "a".into(),
                server_rev: 1,
            }],
            conflicts: vec![],
            profile_conflict: None,
        };
        apply_response(&conn, &snap, &resp, 200).unwrap();
        assert_eq!(dirty_of(&conn, "a"), (0, Some(1)));
        assert_eq!(settings::get_i64(&conn, "sync_cursor", 0).unwrap(), 5);
        assert_eq!(settings::get_i64(&conn, "last_sync_at", 0).unwrap(), 200);
        assert_eq!(settings::get_i64(&conn, "profile_base_rev", 0).unwrap(), 2);
        assert!(!settings::get_bool(&conn, "profile_dirty", true).unwrap());
        // 第二轮没有脏数据
        let (req2, _) = prepare_request(&conn).unwrap();
        assert!(req2.entries.is_empty());
        assert!(req2.profile.is_none());
        assert_eq!(req2.cursor, 5);
    }

    #[test]
    fn pristine_profile_is_not_pushed_but_xp_profile_is() {
        let conn = mem();
        let (req, _) = prepare_request(&conn).unwrap();
        assert!(req.profile.is_none(), "空白档案不主动推送");
        settings::set_i64(&conn, "xp", 30).unwrap();
        let (req2, _) = prepare_request(&conn).unwrap();
        let p = req2.profile.expect("有经验值的档案应推送");
        assert_eq!(p.xp, 30);
        assert_eq!(p.base_rev, 0);
    }

    #[test]
    fn push_conflict_saves_local_copy_and_adopts_server() {
        let conn = mem();
        todo(&conn, "a", "本地标题", 100);
        let (_, snap) = prepare_request(&conn).unwrap();
        let server = remote_entry("a", "服务端标题", 7, 90);
        let resp = SyncResponse {
            cursor: 7,
            entries: vec![server.clone()],
            profile: None,
            accepted: vec![],
            conflicts: vec![Conflict {
                local_id: "a".into(),
                server_entry: server,
            }],
            profile_conflict: None,
        };
        apply_response(&conn, &snap, &resp, 300).unwrap();
        let e = entries::get(&conn, "a").unwrap().unwrap();
        assert_eq!(e.title, "服务端标题");
        assert_eq!(dirty_of(&conn, "a"), (0, Some(7)));
        let (kind, local_json, server_json): (String, String, String) = conn
            .query_row(
                "SELECT kind, local_json, server_json FROM conflicts",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(kind, "entry");
        assert!(local_json.contains("本地标题"));
        assert!(server_json.contains("服务端标题"));
        let cnt: i64 = conn
            .query_row("SELECT COUNT(*) FROM conflicts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cnt, 1, "conflicts 响应里的条目不应在拉取阶段重复落冲突");
    }

    #[test]
    fn pulled_entries_insert_overwrite_and_tombstone() {
        let conn = mem();
        todo(&conn, "a", "旧标题", 100);
        conn.execute("UPDATE entries SET dirty = 0, base_rev = 1 WHERE id = 'a'", [])
            .unwrap();
        let (_, snap) = prepare_request(&conn).unwrap();
        let mut gone = remote_entry("gone", "已删除", 3, 50);
        gone.deleted_at = Some(50);
        let resp = SyncResponse {
            cursor: 3,
            entries: vec![
                remote_entry("a", "远端标题", 2, 60),
                gone,
                remote_entry("new", "新条目", 3, 70),
            ],
            profile: None,
            accepted: vec![],
            conflicts: vec![],
            profile_conflict: None,
        };
        apply_response(&conn, &snap, &resp, 300).unwrap();
        assert_eq!(entries::get(&conn, "a").unwrap().unwrap().title, "远端标题");
        assert_eq!(dirty_of(&conn, "a"), (0, Some(2)));
        assert!(entries::get(&conn, "gone").unwrap().is_none());
        assert!(entries::find_including_deleted(&conn, "gone")
            .unwrap()
            .unwrap()
            .deleted_at
            .is_some());
        assert_eq!(entries::get(&conn, "new").unwrap().unwrap().title, "新条目");
        assert_eq!(dirty_of(&conn, "new"), (0, Some(3)));
    }

    #[test]
    fn pulled_entry_conflicts_with_local_dirty() {
        let conn = mem();
        todo(&conn, "a", "本地改", 100);
        conn.execute("UPDATE entries SET base_rev = 1 WHERE id = 'a'", [])
            .unwrap(); // dirty=1
        let (_, snap) = prepare_request(&conn).unwrap();
        let resp = SyncResponse {
            cursor: 5,
            entries: vec![remote_entry("a", "远端改", 4, 90)],
            profile: None,
            accepted: vec![],
            conflicts: vec![],
            profile_conflict: None,
        };
        apply_response(&conn, &snap, &resp, 300).unwrap();
        assert_eq!(entries::get(&conn, "a").unwrap().unwrap().title, "远端改");
        assert_eq!(dirty_of(&conn, "a"), (0, Some(4)));
        let cnt: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM conflicts WHERE kind = 'entry'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cnt, 1);
    }

    #[test]
    fn profile_conflict_saves_copy_and_adopts_server() {
        let conn = mem();
        settings::set_i64(&conn, "xp", 30).unwrap();
        settings::set_string(&conn, "selected_title", "sprout").unwrap();
        let (req, snap) = prepare_request(&conn).unwrap();
        assert_eq!(req.profile.as_ref().unwrap().xp, 30);
        let server_profile = RemoteProfile {
            xp: 80,
            selected_title: Some("new-leaf".into()),
            last_record_bonus_date: Some("2026-12-16".into()),
            server_rev: 9,
        };
        let resp = SyncResponse {
            cursor: 9,
            entries: vec![],
            profile: Some(server_profile.clone()),
            accepted: vec![],
            conflicts: vec![],
            profile_conflict: Some(server_profile),
        };
        apply_response(&conn, &snap, &resp, 300).unwrap();
        assert_eq!(settings::get_i64(&conn, "xp", 0).unwrap(), 80);
        assert_eq!(
            settings::get_string(&conn, "selected_title", None)
                .unwrap()
                .as_deref(),
            Some("new-leaf")
        );
        assert_eq!(
            settings::get_string(&conn, "last_record_bonus_date", None)
                .unwrap()
                .as_deref(),
            Some("2026-12-16")
        );
        assert_eq!(settings::get_i64(&conn, "profile_base_rev", 0).unwrap(), 9);
        assert!(!settings::get_bool(&conn, "profile_dirty", true).unwrap());
        let cnt: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM conflicts WHERE kind = 'profile'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cnt, 1);
    }

    #[test]
    fn local_edit_during_flight_stays_dirty() {
        let conn = mem();
        todo(&conn, "a", "v1", 100);
        let (_, snap) = prepare_request(&conn).unwrap();
        // HTTP 期间本地又改了
        entries::update(
            &conn,
            "a",
            EntryPatch {
                title: Some("v2".into()),
                ..Default::default()
            },
            150,
        )
        .unwrap();
        let resp = SyncResponse {
            cursor: 2,
            entries: vec![],
            profile: Some(RemoteProfile {
                xp: 0,
                selected_title: None,
                last_record_bonus_date: None,
                server_rev: 2,
            }),
            accepted: vec![Accepted {
                id: "a".into(),
                server_rev: 1,
            }],
            conflicts: vec![],
            profile_conflict: None,
        };
        apply_response(&conn, &snap, &resp, 200).unwrap();
        assert_eq!(dirty_of(&conn, "a"), (1, Some(1)));
        let (req2, _) = prepare_request(&conn).unwrap();
        assert_eq!(req2.entries.len(), 1);
        assert_eq!(req2.entries[0].title, "v2");
        assert_eq!(req2.entries[0].base_rev, Some(1));
    }

    #[test]
    fn remote_profile_is_adopted_when_local_clean() {
        let conn = mem();
        conn.execute("DELETE FROM settings WHERE key = 'profile_dirty'", [])
            .unwrap();
        let (req, snap) = prepare_request(&conn).unwrap();
        assert!(req.profile.is_none());
        let resp: SyncResponse = serde_json::from_value(serde_json::json!({
            "cursor": 12,
            "entries": [],
            "profile": {
                "xp": 140,
                "selected_title": "sapling",
                "last_record_bonus_date": "2026-12-17",
                "server_rev": 12
            },
            "accepted": [],
            "conflicts": [],
            "profile_conflict": null
        }))
        .unwrap();
        apply_response(&conn, &snap, &resp, 500).unwrap();
        assert_eq!(settings::get_i64(&conn, "xp", 0).unwrap(), 140);
        assert_eq!(
            settings::get_string(&conn, "selected_title", None)
                .unwrap()
                .as_deref(),
            Some("sapling")
        );
        assert_eq!(settings::get_i64(&conn, "profile_base_rev", 0).unwrap(), 12);
        assert_eq!(settings::get_i64(&conn, "sync_cursor", 0).unwrap(), 12);
        assert_eq!(settings::get_string(&conn, "last_sync_error", None).unwrap().as_deref(), Some(""));
    }

    #[test]
    fn sync_response_deserializes_snake_case_contract() {
        let resp: SyncResponse = serde_json::from_value(serde_json::json!({
            "cursor": 7,
            "entries": [{
                "id": "e1", "kind": "note", "date": "2026-12-17", "time": null,
                "title": "", "content": "随想", "reminder_at": null, "reminder_fired": 0,
                "done_at": null, "xp_awarded_at": null, "deleted_at": null,
                "created_at": 1, "updated_at": 2, "server_rev": 7
            }],
            "profile": null,
            "accepted": [{"id": "e2", "server_rev": 6}],
            "conflicts": [{"local_id": "e3", "server_entry": {
                "id": "e3", "kind": "todo", "date": "2026-12-17", "time": "09:00",
                "title": "服务端", "content": "", "reminder_at": null, "reminder_fired": 0,
                "done_at": null, "xp_awarded_at": null, "deleted_at": null,
                "created_at": 1, "updated_at": 2, "server_rev": 5
            }}],
            "profile_conflict": {"xp": 10, "selected_title": null, "last_record_bonus_date": null, "server_rev": 3}
        }))
        .unwrap();
        assert_eq!(resp.cursor, 7);
        assert_eq!(resp.entries[0].server_rev, 7);
        assert_eq!(resp.accepted[0].server_rev, 6);
        assert_eq!(resp.conflicts[0].local_id, "e3");
        assert_eq!(resp.conflicts[0].server_entry.title, "服务端");
        assert_eq!(resp.profile_conflict.as_ref().unwrap().xp, 10);
    }
}

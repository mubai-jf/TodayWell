use crate::entries;
use crate::model::{BackupFile, BackupProfile, ImportResult};
use crate::{profile, settings};
use rusqlite::Connection;
use std::path::Path;

pub fn validate_backup(raw: &serde_json::Value) -> Result<BackupFile, String> {
    let file: BackupFile =
        serde_json::from_value(raw.clone()).map_err(|_| "INVALID_BACKUP".to_string())?;
    if file.schema_version != 1 {
        return Err("INVALID_BACKUP".into());
    }
    for e in &file.entries {
        if e.id.trim().is_empty() {
            return Err("INVALID_BACKUP".into());
        }
        if e.kind != "todo" && e.kind != "note" {
            return Err("INVALID_BACKUP".into());
        }
        if e.date.len() != 10 {
            return Err("INVALID_BACKUP".into());
        }
        if e.kind == "todo" && e.title.trim().is_empty() {
            return Err("INVALID_BACKUP".into());
        }
        if e.kind == "note" && e.content.trim().is_empty() {
            return Err("INVALID_BACKUP".into());
        }
    }
    Ok(file)
}

pub fn export_to_file(conn: &Connection, path: &Path, now_ms: i64) -> Result<(), String> {
    let list = entries::list_all_active(conn)?;
    let xp = settings::get_i64(conn, "xp", 0)?;
    let selected_title = settings::get_string(conn, "selected_title", None)?;
    let file = BackupFile {
        schema_version: 1,
        exported_at: now_ms,
        entries: list,
        profile: Some(BackupProfile { xp, selected_title }),
    };
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn restore_profile(conn: &Connection, profile_data: &BackupProfile) -> Result<(), String> {
    settings::set_i64(conn, "xp", profile_data.xp)?;
    let level = profile::level_for_xp(profile_data.xp);
    let unlocked = profile::titles_for_level(level);
    let ids: Vec<String> = unlocked.iter().map(|t| t.id.clone()).collect();
    let chosen = match &profile_data.selected_title {
        Some(id) if ids.contains(id) => id.clone(),
        _ => ids.last().cloned().unwrap_or_else(|| "sprout".into()),
    };
    settings::set_string(conn, "selected_title", &chosen)?;
    Ok(())
}

pub fn import_from_file(conn: &Connection, path: &Path) -> Result<ImportResult, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let raw: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| "INVALID_BACKUP".to_string())?;
    let file = validate_backup(&raw)?;
    let mut result = ImportResult::default();
    for e in file.entries {
        match entries::upsert_from_backup(conn, e)? {
            "created" => result.created += 1,
            "updated" => result.updated += 1,
            _ => result.skipped += 1,
        }
    }
    if let Some(profile_data) = &file.profile {
        restore_profile(conn, profile_data)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::model::EntryInput;
    use crate::settings;
    use std::path::PathBuf;

    fn mem() -> Connection {
        open_database(Path::new(":memory:")).unwrap()
    }

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("todaywell_{}_{}.json", name, uuid::Uuid::new_v4()))
    }

    fn seed(conn: &Connection) {
        let input = EntryInput {
            kind: "todo".into(),
            date: "2026-12-16".into(),
            time: Some("09:30".into()),
            title: Some("写周报".into()),
            content: None,
            reminder_at: None,
        };
        entries::create(conn, input, 100, "a".into()).unwrap();
        let note = EntryInput {
            kind: "note".into(),
            date: "2026-12-16".into(),
            time: None,
            title: None,
            content: Some("随想".into()),
            reminder_at: None,
        };
        entries::create(conn, note, 100, "b".into()).unwrap();
    }

    #[test]
    fn roundtrip_with_profile_and_no_extra_xp() {
        let src = mem();
        seed(&src);
        settings::set_i64(&src, "xp", 140).unwrap();
        settings::set_string(&src, "selected_title", "sapling").unwrap();
        let path = temp_path("roundtrip");
        export_to_file(&src, &path, 999).unwrap();

        let dst = mem();
        let result = import_from_file(&dst, &path).unwrap();
        assert_eq!(result.created, 2);
        assert_eq!(result.updated, 0);
        assert_eq!(result.skipped, 0);
        assert_eq!(entries::get(&dst, "a").unwrap().unwrap().title, "写周报");
        assert_eq!(settings::get_i64(&dst, "xp", 0).unwrap(), 140);
        assert_eq!(
            settings::get_string(&dst, "selected_title", None)
                .unwrap()
                .as_deref(),
            Some("sapling")
        );
        // 导入不发放经验：备份条目均未写过 xp_awarded_at
        assert!(entries::get(&dst, "a").unwrap().unwrap().xp_awarded_at.is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn old_backup_without_profile_is_accepted() {
        let path = temp_path("noprofile");
        let raw = serde_json::json!({
            "schemaVersion": 1,
            "exportedAt": 1,
            "entries": []
        });
        std::fs::write(&path, raw.to_string()).unwrap();
        let dst = mem();
        let result = import_from_file(&dst, &path).unwrap();
        assert_eq!((result.created, result.updated, result.skipped), (0, 0, 0));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn invalid_backup_is_rejected() {
        assert_eq!(
            validate_backup(&serde_json::json!({"schemaVersion": 2, "exportedAt": 1, "entries": []}))
                .unwrap_err(),
            "INVALID_BACKUP"
        );
        assert_eq!(
            validate_backup(&serde_json::json!({"schemaVersion": 1})).unwrap_err(),
            "INVALID_BACKUP"
        );
        let bad = serde_json::json!({
            "schemaVersion": 1, "exportedAt": 1,
            "entries": [{
                "id": "x", "kind": "todo", "date": "2026-12-16", "time": null,
                "title": "", "content": "", "reminder_at": null, "reminder_fired": 0,
                "done_at": null, "xp_awarded_at": null, "deleted_at": null,
                "created_at": 1, "updated_at": 1
            }]
        });
        assert_eq!(validate_backup(&bad).unwrap_err(), "INVALID_BACKUP");
    }

    #[test]
    fn import_merges_by_updated_at() {
        let dst = mem();
        seed(&dst);
        let path = temp_path("merge");
        let newer = serde_json::json!({
            "schemaVersion": 1, "exportedAt": 1,
            "entries": [
                { "id": "a", "kind": "todo", "date": "2026-12-16", "time": null,
                  "title": "新标题", "content": "", "reminder_at": null, "reminder_fired": 0,
                  "done_at": null, "xp_awarded_at": null, "deleted_at": null,
                  "created_at": 100, "updated_at": 500 },
                { "id": "b", "kind": "note", "date": "2026-12-16", "time": null,
                  "title": "", "content": "旧内容", "reminder_at": null, "reminder_fired": 0,
                  "done_at": null, "xp_awarded_at": null, "deleted_at": null,
                  "created_at": 100, "updated_at": 50 },
                { "id": "c", "kind": "todo", "date": "2026-12-17", "time": null,
                  "title": "新条目", "content": "", "reminder_at": null, "reminder_fired": 0,
                  "done_at": null, "xp_awarded_at": null, "deleted_at": null,
                  "created_at": 100, "updated_at": 100 }
            ]
        });
        std::fs::write(&path, newer.to_string()).unwrap();
        let result = import_from_file(&dst, &path).unwrap();
        assert_eq!((result.created, result.updated, result.skipped), (1, 1, 1));
        assert_eq!(entries::get(&dst, "a").unwrap().unwrap().title, "新标题");
        assert_eq!(entries::get(&dst, "b").unwrap().unwrap().content, "随想");
        assert!(entries::get(&dst, "c").unwrap().is_some());
        let _ = std::fs::remove_file(&path);
    }
}

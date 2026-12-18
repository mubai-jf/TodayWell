use rusqlite::Connection;
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    // v1
    "CREATE TABLE entries (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL CHECK(kind IN ('todo','note')),
        date TEXT NOT NULL,
        time TEXT,
        title TEXT NOT NULL,
        content TEXT NOT NULL,
        reminder_at INTEGER,
        reminder_fired INTEGER NOT NULL DEFAULT 0,
        done_at INTEGER,
        xp_awarded_at INTEGER,
        deleted_at INTEGER,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE INDEX idx_entries_date ON entries(date);
    CREATE INDEX idx_entries_reminder ON entries(reminder_at, reminder_fired);
    CREATE INDEX idx_entries_xp ON entries(xp_awarded_at);
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    // v2：本地账号（已由云端账号取代，保留表结构兼容旧库）
    "CREATE TABLE accounts (
        phone TEXT PRIMARY KEY,
        password_hash TEXT NOT NULL,
        salt TEXT NOT NULL,
        created_at INTEGER NOT NULL
    );",
    // v3：云端同步——base_rev 上次对齐的服务端版本号；dirty=1 表示本地有未推送改动；conflicts 为冲突副本
    "ALTER TABLE entries ADD COLUMN base_rev INTEGER;
    ALTER TABLE entries ADD COLUMN dirty INTEGER NOT NULL DEFAULT 1;
    CREATE TABLE conflicts (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL CHECK(kind IN ('entry','profile')),
        local_json TEXT NOT NULL,
        server_json TEXT NOT NULL,
        created_at INTEGER NOT NULL
    );
    INSERT INTO settings(key, value) VALUES ('profile_dirty', 'true')
        ON CONFLICT(key) DO UPDATE SET value = excluded.value;",
];

pub fn open_database(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    if path != Path::new(":memory:") {
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
    }
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (idx, sql) in MIGRATIONS.iter().enumerate() {
        let version = idx as i64 + 1;
        if version > current {
            conn.execute_batch(sql)?;
            conn.pragma_update(None, "user_version", version)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_names(conn: &Connection) -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
        rows.collect::<Result<Vec<_>, _>>().unwrap()
    }

    #[test]
    fn creates_tables_and_user_version() {
        let conn = open_database(Path::new(":memory:")).unwrap();
        let names = table_names(&conn);
        assert!(names.contains(&"entries".to_string()));
        assert!(names.contains(&"settings".to_string()));
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
    }

    #[test]
    fn file_database_is_wal_and_reopen_is_idempotent() {
        let path = std::env::temp_dir().join(format!(
            "todaywell_test_{}.db",
            uuid::Uuid::new_v4()
        ));
        {
            let conn = open_database(&path).unwrap();
            let mode: String = conn
                .query_row("PRAGMA journal_mode", [], |r| r.get(0))
                .unwrap();
            assert_eq!(mode.to_lowercase(), "wal");
        }
        // 再次打开不报错且版本仍为 1
        let conn = open_database(&path).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        drop(conn);
        let _ = std::fs::remove_file(&path);
    }
}

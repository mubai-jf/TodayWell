use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

pub fn get_json(conn: &Connection, key: &str, fallback: Value) -> Result<Value, String> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(raw
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(fallback))
}

pub fn set_json(conn: &Connection, key: &str, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, text],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_i64(conn: &Connection, key: &str, fallback: i64) -> Result<i64, String> {
    Ok(get_json(conn, key, Value::from(fallback))?
        .as_i64()
        .unwrap_or(fallback))
}

pub fn set_i64(conn: &Connection, key: &str, value: i64) -> Result<(), String> {
    set_json(conn, key, &Value::from(value))
}

pub fn get_string(conn: &Connection, key: &str, fallback: Option<String>) -> Result<Option<String>, String> {
    let v = get_json(conn, key, Value::Null)?;
    if v.is_null() {
        return Ok(fallback);
    }
    Ok(v.as_str().map(|s| s.to_string()).or(fallback))
}

pub fn set_string(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    set_json(conn, key, &Value::String(value.to_string()))
}

pub fn get_bool(conn: &Connection, key: &str, fallback: bool) -> Result<bool, String> {
    Ok(get_json(conn, key, Value::from(fallback))?
        .as_bool()
        .unwrap_or(fallback))
}

pub fn set_bool(conn: &Connection, key: &str, value: bool) -> Result<(), String> {
    set_json(conn, key, &Value::from(value))
}

pub fn i64_opt(conn: &Connection, key: &str) -> Option<i64> {
    get_json(conn, key, Value::Null).ok()?.as_i64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use std::path::Path;

    fn mem() -> Connection {
        open_database(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn missing_key_returns_fallback() {
        let conn = mem();
        assert_eq!(get_i64(&conn, "xp", 0).unwrap(), 0);
        assert_eq!(get_bool(&conn, "flag", false).unwrap(), false);
        assert_eq!(get_string(&conn, "sel", None).unwrap(), None);
        assert_eq!(get_json(&conn, "obj", serde_json::json!({"a":1})).unwrap(), serde_json::json!({"a":1}));
    }

    #[test]
    fn roundtrip_and_overwrite() {
        let conn = mem();
        set_i64(&conn, "xp", 50).unwrap();
        assert_eq!(get_i64(&conn, "xp", 0).unwrap(), 50);
        set_i64(&conn, "xp", 120).unwrap();
        assert_eq!(get_i64(&conn, "xp", 0).unwrap(), 120);

        set_string(&conn, "selected_title", "sapling").unwrap();
        assert_eq!(get_string(&conn, "selected_title", None).unwrap().as_deref(), Some("sapling"));

        set_bool(&conn, "widget_visible", true).unwrap();
        assert!(get_bool(&conn, "widget_visible", false).unwrap());

        let obj = serde_json::json!({"x": 10, "y": 20});
        set_json(&conn, "widget_pos", &obj).unwrap();
        assert_eq!(get_json(&conn, "widget_pos", Value::Null).unwrap(), obj);
    }
}

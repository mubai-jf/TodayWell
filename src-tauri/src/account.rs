use crate::model::AccountState;
use crate::settings;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

pub fn is_valid_phone(phone: &str) -> bool {
    phone.len() == 11
        && phone.starts_with('1')
        && phone.chars().all(|c| c.is_ascii_digit())
}

pub fn is_valid_password(password: &str) -> bool {
    password.chars().count() == 6 && !password.chars().any(|c| c.is_whitespace())
}

fn hash_password(salt: &str, password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(password.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn logged_in_phone(conn: &Connection) -> Result<Option<String>, String> {
    let phone = settings::get_string(conn, "logged_in_phone", None)?;
    Ok(phone.filter(|p| !p.is_empty()))
}

pub fn get_state(conn: &Connection) -> Result<AccountState, String> {
    let phone = match logged_in_phone(conn)? {
        Some(p) => {
            let exists: Option<String> = conn
                .query_row(
                    "SELECT phone FROM accounts WHERE phone = ?1",
                    params![p],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            exists
        }
        None => None,
    };
    let logged_in = phone.is_some();
    let sync_enabled = if logged_in {
        settings::get_bool(conn, "sync_enabled", false)?
    } else {
        false
    };
    Ok(AccountState {
        logged_in,
        phone,
        sync_enabled,
    })
}

pub fn register(
    conn: &Connection,
    phone: &str,
    password: &str,
    now_ms: i64,
) -> Result<AccountState, String> {
    let phone = phone.trim();
    if !is_valid_phone(phone) {
        return Err("INVALID_PHONE".into());
    }
    if !is_valid_password(password) {
        return Err("INVALID_PASSWORD".into());
    }
    let exists: Option<String> = conn
        .query_row(
            "SELECT phone FROM accounts WHERE phone = ?1",
            params![phone],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if exists.is_some() {
        return Err("PHONE_EXISTS".into());
    }
    let salt = uuid::Uuid::new_v4().simple().to_string();
    let hash = hash_password(&salt, password);
    conn.execute(
        "INSERT INTO accounts (phone, password_hash, salt, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![phone, hash, salt, now_ms],
    )
    .map_err(|e| e.to_string())?;
    settings::set_string(conn, "logged_in_phone", phone)?;
    Ok(get_state(conn)?)
}

pub fn login(conn: &Connection, phone: &str, password: &str) -> Result<AccountState, String> {
    let phone = phone.trim();
    if !is_valid_phone(phone) {
        return Err("INVALID_PHONE".into());
    }
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT password_hash, salt FROM accounts WHERE phone = ?1",
            params![phone],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (stored_hash, salt) = row.ok_or_else(|| "INVALID_CREDENTIALS".to_string())?;
    if hash_password(&salt, password) != stored_hash {
        return Err("INVALID_CREDENTIALS".into());
    }
    settings::set_string(conn, "logged_in_phone", phone)?;
    get_state(conn)
}

pub fn logout(conn: &Connection) -> Result<AccountState, String> {
    settings::set_string(conn, "logged_in_phone", "")?;
    settings::set_bool(conn, "sync_enabled", false)?;
    get_state(conn)
}

pub fn set_sync_enabled(conn: &Connection, enabled: bool) -> Result<AccountState, String> {
    let state = get_state(conn)?;
    if enabled && !state.logged_in {
        return Err("NOT_LOGGED_IN".into());
    }
    settings::set_bool(conn, "sync_enabled", enabled)?;
    get_state(conn)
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
    fn register_validates_and_logs_in() {
        let conn = mem();
        assert_eq!(
            register(&conn, "123", "123456", 1).unwrap_err(),
            "INVALID_PHONE"
        );
        assert_eq!(
            register(&conn, "13800138000", "12345", 1).unwrap_err(),
            "INVALID_PASSWORD"
        );
        let s = register(&conn, "13800138000", "123456", 1).unwrap();
        assert!(s.logged_in);
        assert_eq!(s.phone.as_deref(), Some("13800138000"));
        assert!(!s.sync_enabled);
        assert_eq!(
            register(&conn, "13800138000", "654321", 2).unwrap_err(),
            "PHONE_EXISTS"
        );
    }

    #[test]
    fn login_logout_auto_login_and_sync_flag() {
        let conn = mem();
        register(&conn, "13800138000", "123456", 1).unwrap();
        logout(&conn).unwrap();
        let s = get_state(&conn).unwrap();
        assert!(!s.logged_in);
        assert!(s.phone.is_none());

        assert_eq!(
            login(&conn, "13800138000", "000000").unwrap_err(),
            "INVALID_CREDENTIALS"
        );
        let s = login(&conn, "13800138000", "123456").unwrap();
        assert!(s.logged_in);

        // 持久化登录态：重新打开数据库仍是已登录（自动登录）
        let again = get_state(&conn).unwrap();
        assert!(again.logged_in);

        assert_eq!(
            set_sync_enabled(&conn, true).unwrap().sync_enabled,
            true
        );
        logout(&conn).unwrap();
        let s = get_state(&conn).unwrap();
        assert!(!s.logged_in && !s.sync_enabled);
        assert_eq!(set_sync_enabled(&conn, true).unwrap_err(), "NOT_LOGGED_IN");
    }
}

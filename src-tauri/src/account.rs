use crate::http;
use crate::model::AccountState;
use crate::settings;
use rusqlite::Connection;
use serde_json::json;

pub const AUTH_REGISTER_PATH: &str = "/app-api/todaywell/auth/register";
pub const AUTH_LOGIN_PATH: &str = "/app-api/todaywell/auth/login";
pub const AUTH_CHANGE_PASSWORD_PATH: &str = "/app-api/todaywell/auth/change-password";
pub const AUTH_LOGOUT_PATH: &str = "/app-api/todaywell/auth/logout";

pub fn is_valid_phone(phone: &str) -> bool {
    let bytes = phone.as_bytes();
    bytes.len() == 11
        && bytes[0] == b'1'
        && (b'3'..=b'9').contains(&bytes[1])
        && bytes.iter().all(|c| c.is_ascii_digit())
}

pub fn is_valid_password(password: &str) -> bool {
    let len = password.chars().count();
    (6..=32).contains(&len) && !password.chars().any(|c| c.is_whitespace())
}

fn logged_in_phone(conn: &Connection) -> Result<Option<String>, String> {
    let phone = settings::get_string(conn, "logged_in_phone", None)?;
    Ok(phone.filter(|p| !p.is_empty()))
}

/// 当前访问令牌（未登录为空）。
pub fn token(conn: &Connection) -> Result<Option<String>, String> {
    let t = settings::get_string(conn, "auth_token", None)?;
    Ok(t.filter(|s| !s.is_empty()))
}

pub fn get_state(conn: &Connection) -> Result<AccountState, String> {
    let phone = logged_in_phone(conn)?;
    let logged_in = phone.is_some() && token(conn)?.is_some();
    let sync_enabled = if logged_in {
        settings::get_bool(conn, "sync_enabled", false)?
    } else {
        false
    };
    Ok(AccountState {
        logged_in,
        phone: if logged_in { phone } else { None },
        sync_enabled,
    })
}

/// 账号切换时把同步进度清零：本地全部条目与档案标记为待上传、游标归零、清空冲突记录。
pub fn reset_sync_state(conn: &Connection) -> Result<(), String> {
    conn.execute("UPDATE entries SET base_rev = NULL, dirty = 1", [])
        .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM conflicts", [])
        .map_err(|e| e.to_string())?;
    settings::set_i64(conn, "sync_cursor", 0)?;
    settings::set_i64(conn, "profile_base_rev", 0)?;
    settings::set_bool(conn, "profile_dirty", true)?;
    settings::set_i64(conn, "last_sync_at", 0)?;
    settings::set_string(conn, "last_sync_error", "")?;
    Ok(())
}

fn auth_request(
    base_url: &str,
    tenant_id: &str,
    path: &str,
    phone: &str,
    password: &str,
) -> Result<String, String> {
    let data = http::post_json(
        base_url,
        path,
        None,
        tenant_id,
        &json!({ "mobile": phone, "password": password }),
    )?;
    let token = data
        .get("accessToken")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if token.is_empty() {
        return Err("服务器未返回登录令牌".into());
    }
    Ok(token)
}

/// 校验输入并调用服务端注册接口，返回访问令牌（不落库）。
pub fn register_request(
    base_url: &str,
    tenant_id: &str,
    phone: &str,
    password: &str,
) -> Result<String, String> {
    let phone = phone.trim();
    if !is_valid_phone(phone) {
        return Err("INVALID_PHONE".into());
    }
    if !is_valid_password(password) {
        return Err("INVALID_PASSWORD".into());
    }
    auth_request(base_url, tenant_id, AUTH_REGISTER_PATH, phone, password)
}

/// 校验输入并调用服务端登录接口，返回访问令牌（不落库）。
pub fn login_request(
    base_url: &str,
    tenant_id: &str,
    phone: &str,
    password: &str,
) -> Result<String, String> {
    let phone = phone.trim();
    if !is_valid_phone(phone) {
        return Err("INVALID_PHONE".into());
    }
    if !is_valid_password(password) {
        return Err("INVALID_PASSWORD".into());
    }
    auth_request(base_url, tenant_id, AUTH_LOGIN_PATH, phone, password)
}

/// 保存登录态。切换到另一个手机号时重置同步进度，同一账号再次登录则沿用原游标继续同步。
/// 同时在本地记下密码，供设置页「密码」行查看。
pub fn store_session(
    conn: &Connection,
    phone: &str,
    token: &str,
    password: &str,
) -> Result<AccountState, String> {
    let previous = settings::get_string(conn, "last_sync_phone", None)?;
    if previous.as_deref() != Some(phone) {
        reset_sync_state(conn)?;
        settings::set_string(conn, "last_sync_phone", phone)?;
    }
    settings::set_string(conn, "auth_token", token)?;
    settings::set_string(conn, "auth_phone", phone)?;
    settings::set_string(conn, "logged_in_phone", phone)?;
    settings::set_string(conn, "saved_password", password)?;
    get_state(conn)
}

/// 本地记下的密码（未登录或未保存时为空字符串）。
pub fn saved_password(conn: &Connection) -> Result<String, String> {
    Ok(settings::get_string(conn, "saved_password", None)?.unwrap_or_default())
}

/// 修改密码成功后同步更新本地记下的密码。
pub fn set_saved_password(conn: &Connection, password: &str) -> Result<(), String> {
    settings::set_string(conn, "saved_password", password)
}

/// 已登录状态下修改密码（无需旧密码）：校验本地格式后携带当前令牌调用服务端。
pub fn change_password_request(
    base_url: &str,
    tenant_id: &str,
    token: Option<&str>,
    password: &str,
) -> Result<(), String> {
    if !is_valid_password(password) {
        return Err("INVALID_PASSWORD".into());
    }
    let token = token.ok_or_else(|| "NOT_LOGGED_IN".to_string())?;
    http::post_json(
        base_url,
        AUTH_CHANGE_PASSWORD_PATH,
        Some(token),
        tenant_id,
        &json!({ "password": password }),
    )?;
    Ok(())
}

/// 通知服务端吊销令牌（尽力而为，失败不影响本地退出）。
pub fn logout_request(base_url: &str, tenant_id: &str, token: Option<&str>) {
    if let Some(t) = token {
        let _ = http::post_json(
            base_url,
            AUTH_LOGOUT_PATH,
            Some(t),
            tenant_id,
            &json!({}),
        );
    }
}

/// 仅清除本地登录态：本地条目、同步游标与冲突记录都保留，同账号再登录可续传。
pub fn clear_session(conn: &Connection) -> Result<AccountState, String> {
    settings::set_string(conn, "auth_token", "")?;
    settings::set_string(conn, "auth_phone", "")?;
    settings::set_string(conn, "logged_in_phone", "")?;
    settings::set_string(conn, "saved_password", "")?;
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
    fn validates_phone_and_password() {
        assert!(is_valid_phone("13800138000"));
        assert!(!is_valid_phone("123"));
        assert!(!is_valid_phone("12800138000"));
        assert!(!is_valid_phone("1380013800a"));
        assert!(is_valid_password("123456"));
        assert!(is_valid_password("12345678"));
        assert!(is_valid_password(&"a".repeat(32)));
        assert!(!is_valid_password("12345"));
        assert!(!is_valid_password("123 45"));
        assert!(!is_valid_password(&"a".repeat(33)));
    }

    #[test]
    fn register_request_rejects_bad_input_before_network() {
        // 不触网：非法输入在本地直接返回错误码
        assert_eq!(
            register_request("http://127.0.0.1:1", "1", "123", "123456").unwrap_err(),
            "INVALID_PHONE"
        );
        assert_eq!(
            register_request("http://127.0.0.1:1", "1", "13800138000", "12345").unwrap_err(),
            "INVALID_PASSWORD"
        );
    }

    #[test]
    fn change_password_request_checks_input_and_login_before_network() {
        // 不触网：未登录、非法密码在本地直接返回错误码
        assert_eq!(
            change_password_request("http://127.0.0.1:1", "1", None, "abcd1234").unwrap_err(),
            "NOT_LOGGED_IN"
        );
        assert_eq!(
            change_password_request("http://127.0.0.1:1", "1", Some("tk"), "12345").unwrap_err(),
            "INVALID_PASSWORD"
        );
    }

    #[test]
    fn session_lifecycle_and_account_switch() {
        let conn = mem();
        let s = store_session(&conn, "13800138000", "tk-1", "secret1").unwrap();
        assert!(s.logged_in);
        assert_eq!(s.phone.as_deref(), Some("13800138000"));
        assert!(!s.sync_enabled);
        assert_eq!(saved_password(&conn).unwrap(), "secret1");

        // 模拟已同步数据
        settings::set_i64(&conn, "sync_cursor", 42).unwrap();
        settings::set_i64(&conn, "profile_base_rev", 7).unwrap();
        settings::set_bool(&conn, "profile_dirty", false).unwrap();

        // 持久化登录态：重新读取仍是已登录
        let again = get_state(&conn).unwrap();
        assert!(again.logged_in);
        assert_eq!(token(&conn).unwrap().as_deref(), Some("tk-1"));

        assert!(set_sync_enabled(&conn, true).unwrap().sync_enabled);
        let s = clear_session(&conn).unwrap();
        assert!(!s.logged_in && !s.sync_enabled);
        assert!(s.phone.is_none());
        assert_eq!(saved_password(&conn).unwrap(), "", "退出登录后不再保留密码");
        assert_eq!(set_sync_enabled(&conn, true).unwrap_err(), "NOT_LOGGED_IN");
        // 退出不丢同步进度
        assert_eq!(settings::get_i64(&conn, "sync_cursor", 0).unwrap(), 42);

        // 同一账号再次登录：沿用原游标
        store_session(&conn, "13800138000", "tk-2", "secret2").unwrap();
        assert_eq!(settings::get_i64(&conn, "sync_cursor", 0).unwrap(), 42);
        assert_eq!(settings::get_i64(&conn, "profile_base_rev", 0).unwrap(), 7);

        // 换账号登录：同步进度清零
        store_session(&conn, "13900139000", "tk-3", "secret3").unwrap();
        assert_eq!(settings::get_i64(&conn, "sync_cursor", 0).unwrap(), 0);
        assert_eq!(settings::get_i64(&conn, "profile_base_rev", 0).unwrap(), 0);
        assert!(settings::get_bool(&conn, "profile_dirty", false).unwrap());
        assert_eq!(saved_password(&conn).unwrap(), "secret3");

        // 修改密码后更新本地记下的密码
        set_saved_password(&conn, "secret4").unwrap();
        assert_eq!(saved_password(&conn).unwrap(), "secret4");
    }
}

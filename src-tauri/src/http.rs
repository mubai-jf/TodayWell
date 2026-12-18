use crate::settings;
use rusqlite::Connection;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

pub const DEFAULT_SERVER_URL: &str = "https://demo.tanovo.com/etproxy/yudao";
pub const DEFAULT_TENANT_ID: &str = "1";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

pub fn normalize_base_url(base: &str) -> String {
    base.trim().trim_end_matches('/').to_string()
}

/// 当前配置的服务器地址（settings.server_url，未配置时默认公网地址）。
pub fn server_url(conn: &Connection) -> Result<String, String> {
    let configured = settings::get_string(conn, "server_url", None)?;
    Ok(match configured {
        Some(s) if !s.trim().is_empty() => normalize_base_url(&s),
        _ => DEFAULT_SERVER_URL.to_string(),
    })
}

/// 多租户请求头 tenant-id，默认 1。
pub fn tenant_id(conn: &Connection) -> Result<String, String> {
    let raw = settings::get_json(conn, "tenant_id", Value::Null)?;
    Ok(match raw {
        Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => DEFAULT_TENANT_ID.to_string(),
    })
}

fn describe_transport_error(err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, _) => format!("服务器返回异常状态 HTTP {code}"),
        ureq::Error::Transport(t) => format!("无法连接服务器：{t}"),
    }
}

fn preview(text: &str) -> String {
    let s: String = text.chars().take(80).collect();
    if s.is_empty() {
        "（空响应）".to_string()
    } else {
        s
    }
}

/// POST JSON 到 `{base_url}{path}`，解析 yudao 统一响应 `{code, msg, data}`：
/// code == 0 返回 data；code == 401 返回 "UNAUTHORIZED"；其它返回服务端 msg。
pub fn post_json(
    base_url: &str,
    path: &str,
    token: Option<&str>,
    tenant_id: &str,
    body: &Value,
) -> Result<Value, String> {
    let url = format!("{}{}", normalize_base_url(base_url), path);
    let mut req = ureq::post(&url)
        .timeout(REQUEST_TIMEOUT)
        .set("Content-Type", "application/json")
        .set("tenant-id", tenant_id);
    if let Some(t) = token.filter(|t| !t.is_empty()) {
        req = req.set("Authorization", &format!("Bearer {t}"));
    }
    let resp = req
        .send_string(&body.to_string())
        .map_err(describe_transport_error)?;
    let mut text = String::new();
    resp.into_reader()
        .read_to_string(&mut text)
        .map_err(|e| format!("读取服务器响应失败：{e}"))?;
    let envelope: Value = serde_json::from_str(&text)
        .map_err(|_| format!("服务器响应不是合法 JSON：{}", preview(&text)))?;
    let code = envelope.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if code == 0 {
        return Ok(envelope.get("data").cloned().unwrap_or(Value::Null));
    }
    if code == 401 {
        return Err("UNAUTHORIZED".into());
    }
    let msg = envelope
        .get("msg")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if msg.is_empty() {
        Err(format!("请求失败（code={code}）"))
    } else {
        Err(msg)
    }
}

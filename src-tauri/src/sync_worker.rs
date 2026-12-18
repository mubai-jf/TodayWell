use crate::commands::{now_ms, AppState};
use crate::http;
use crate::model::SyncState;
use crate::sync::{self, SyncResponse};
use crate::{account, settings};
use rusqlite::Connection;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const PERIODIC_INTERVAL: Duration = Duration::from_secs(300);
pub const DEBOUNCE: Duration = Duration::from_secs(3);
const BACKOFF_STEPS_SECS: [u64; 4] = [3, 10, 30, 60];

static SYNCING: AtomicBool = AtomicBool::new(false);

fn sync_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn waker() -> &'static (Mutex<u64>, Condvar) {
    static WAKER: OnceLock<(Mutex<u64>, Condvar)> = OnceLock::new();
    WAKER.get_or_init(|| (Mutex::new(0), Condvar::new()))
}

/// 本地数据变更 / 登录成功 / 开启同步后调用：安排一次同步（防抖 3 秒后执行）。
pub fn notify() {
    let (lock, cv) = waker();
    let mut gen = lock.lock().unwrap();
    *gen = gen.wrapping_add(1);
    cv.notify_all();
}

fn wait_for_notify(timeout: Duration, seen: &mut u64) -> bool {
    let (lock, cv) = waker();
    let guard = lock.lock().unwrap();
    if *guard != *seen {
        *seen = *guard;
        return true;
    }
    let (guard, _) = cv.wait_timeout(guard, timeout).unwrap();
    let changed = *guard != *seen;
    if changed {
        *seen = *guard;
    }
    changed
}

fn eligible(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let Ok(conn) = state.db.lock() else {
        return false;
    };
    match account::get_state(&conn) {
        Ok(acc) => {
            acc.logged_in
                && acc.sync_enabled
                && account::token(&conn).ok().flatten().is_some()
        }
        Err(_) => false,
    }
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || worker_loop(app));
}

fn worker_loop(app: AppHandle) {
    // seen 从 0 开始：即使 notify 发生在工作线程启动之前也不会漏掉
    let mut seen: u64 = 0;
    let mut pending_since: Option<Instant> = None;
    let mut failed_streak: usize = 0;
    let mut last_attempt: Option<Instant> = None;

    loop {
        let woke = wait_for_notify(Duration::from_secs(1), &mut seen);
        if woke && pending_since.is_none() {
            pending_since = Some(Instant::now());
        }
        let now = Instant::now();
        let backoff = if failed_streak == 0 {
            Duration::ZERO
        } else {
            Duration::from_secs(
                BACKOFF_STEPS_SECS[(failed_streak - 1).min(BACKOFF_STEPS_SECS.len() - 1)],
            )
        };
        let retry_ready = last_attempt
            .map(|t| now.duration_since(t) >= backoff)
            .unwrap_or(true);
        let debounce_due = pending_since
            .map(|t| now.duration_since(t) >= DEBOUNCE)
            .unwrap_or(false);
        let periodic_due = last_attempt
            .map(|t| now.duration_since(t) >= PERIODIC_INTERVAL)
            .unwrap_or(false);
        let should_try = retry_ready && (debounce_due || periodic_due || failed_streak > 0);
        if !should_try {
            continue;
        }
        if !eligible(&app) {
            pending_since = None;
            failed_streak = 0;
            continue;
        }
        pending_since = None;
        last_attempt = Some(Instant::now());
        match run_sync(&app) {
            Ok(()) => failed_streak = 0,
            Err(_) => failed_streak += 1,
        }
    }
}

/// 执行一轮同步（自动与手动共用），同一时刻只允许一轮。
pub fn run_sync(app: &AppHandle) -> Result<(), String> {
    let _guard = sync_lock().lock().unwrap_or_else(|e| e.into_inner());
    SYNCING.store(true, Ordering::SeqCst);
    let result = do_sync(app);
    SYNCING.store(false, Ordering::SeqCst);
    let _ = app.emit("sync:changed", ());
    result
}

fn record_error(conn: &Connection, msg: &str) {
    let _ = settings::set_string(conn, "last_sync_error", msg);
}

fn fail(state: &AppState, msg: String) -> Result<(), String> {
    if let Ok(conn) = state.db.lock() {
        record_error(&conn, &msg);
    }
    Err(msg)
}

fn do_sync(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    // 1. 组请求（持锁读库后立即释放，HTTP 期间不占锁）
    let (base_url, tenant, token, request, snapshot) = {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        let token = account::token(&conn)?.ok_or_else(|| "NOT_LOGGED_IN".to_string())?;
        let base_url = http::server_url(&conn)?;
        let tenant = http::tenant_id(&conn)?;
        let (request, snapshot) = sync::prepare_request(&conn)?;
        (base_url, tenant, token, request, snapshot)
    };

    // 2. 调服务端
    let body = match serde_json::to_value(&request) {
        Ok(v) => v,
        Err(e) => return fail(&state, format!("同步请求序列化失败：{e}")),
    };
    let data = match http::post_json(&base_url, sync::SYNC_PATH, Some(&token), &tenant, &body) {
        Ok(v) => v,
        Err(e) => {
            let msg = if e == "UNAUTHORIZED" {
                "登录已过期，请重新登录".to_string()
            } else {
                e
            };
            return fail(&state, msg);
        }
    };
    let resp: SyncResponse = match serde_json::from_value(data) {
        Ok(r) => r,
        Err(e) => return fail(&state, format!("同步响应解析失败：{e}")),
    };

    // 3. 落库（单事务）
    let remote_changed = !resp.entries.is_empty()
        || resp.profile.is_some()
        || !resp.conflicts.is_empty()
        || resp.profile_conflict.is_some();
    {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        if let Err(e) = sync::apply_response(&conn, &snapshot, &resp, now_ms()) {
            record_error(&conn, &e);
            return Err(e);
        }
    }

    // 4. 服务端有变化时通知界面刷新
    if remote_changed {
        let _ = app.emit("entries:changed", ());
        let profile_state = {
            let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
            crate::profile::get_state(&conn, now_ms()).ok()
        };
        if let Some(ps) = profile_state {
            let _ = app.emit("profile:changed", ps);
        }
        crate::tray::refresh_tray(app);
        crate::reminders::wake();
    }
    Ok(())
}

pub fn get_state(conn: &Connection) -> Result<SyncState, String> {
    let acc = account::get_state(conn)?;
    let last_sync_at = settings::get_i64(conn, "last_sync_at", 0)?;
    let conflicts: i64 = conn
        .query_row("SELECT COUNT(*) FROM conflicts", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    Ok(SyncState {
        enabled: acc.logged_in && acc.sync_enabled,
        syncing: SYNCING.load(Ordering::SeqCst),
        last_sync_at: if last_sync_at > 0 {
            Some(last_sync_at)
        } else {
            None
        },
        last_error: settings::get_string(conn, "last_sync_error", None)?.unwrap_or_default(),
        conflicts,
        server_url: http::server_url(conn)?,
    })
}

/// 手动“立即同步”：未登录报错；已登录则立刻执行一轮（不等防抖/退避）。
pub fn sync_now_impl(app: &AppHandle) -> Result<SyncState, String> {
    let state = app.state::<AppState>();
    {
        let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
        let acc = account::get_state(&conn)?;
        if !acc.logged_in {
            return Err("NOT_LOGGED_IN".into());
        }
    }
    run_sync(app)?;
    let conn = state.db.lock().map_err(|_| "DB_LOCKED".to_string())?;
    get_state(&conn)
}

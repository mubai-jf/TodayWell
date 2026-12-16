# 今日事 TodayWell V1 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付 Mac + Windows 纯本地桌面版“今日事”（Tauri 2）：打开即月历，按天记录待办与备注，支持一次性到点提醒、逾期顺延、每日暖心话语、等级经验与称号、托盘驻留、开机自启、桌面挂件、JSON 导出导入与未签名安装包；后台常驻低内存低 CPU。

**Architecture:** Tauri 2 = Rust 后端（唯一数据所有者：SQLite 经 rusqlite、Tauri commands、提醒扫描、托盘、自启、挂件窗口、导出导入、等级服务）+ Vue 3/TS 前端（主窗口与挂件共用前端产物，经 `api.ts` 调 `invoke` 与事件监听，不直接访问数据库）。后端变更后 `emit` 事件驱动前端刷新。

**Tech Stack:** Tauri 2 + Rust（rusqlite bundled、serde、uuid、chrono、tauri-plugin-notification/autostart/dialog/single-instance、objc2 仅 macOS）+ Vue 3 + Pinia + TypeScript + Vite + FullCalendar（core/daygrid/interaction）+ 前端 Vitest + Rust cargo test

**Spec:** `docs/todaywell-v1-design.md`

## Global Constraints

- Rust 后端是唯一数据所有者；前端只能经 `api.ts` 调 Tauri commands / 监听事件，直接访问数据库或系统 API 一律不允许。
- Tauri capabilities 采用最小权限白名单。
- `date` 存本地日历日 `YYYY-MM-DD`；`time` 存 `HH:MM` 或 NULL；`reminder_at`/`done_at`/`xp_awarded_at`/`created_at`/`updated_at` 存 UTC 毫秒。
- 条目一律本地生成 UUID；所有业务查询过滤 `deleted_at IS NULL`。
- 条目字段最小集：`id, kind, date, time, title, content, reminder_at, reminder_fired, done_at, xp_awarded_at, deleted_at, created_at, updated_at`。
- 提醒常量：`SCAN_INTERVAL_MS = 30_000`；`CATCH_UP_WINDOW_MS = 24 * 60 * 60 * 1000`。
- 经验常量：`XP_TODO_DONE = 10`、`XP_DAILY_RECORD = 5`、`WEEKLY_TODO_XP_LIMIT = 15`、`MAX_LEVEL = 15`；升级成本 `50 + (level - 1) * 30`；满级累计 3430；经验只加不扣；每条待办完成经验只发一次，每日记录经验每天只发一次；完成经验按本地时间自然周（周一起始）最多 15 条计经验，超出只完成不加经验。
- 称号 10 个：Lv.1 小芽芽、Lv.2 新芽、Lv.3 小树苗、Lv.5 向阳苗、Lv.7 小青藤、Lv.9 会开花、Lv.11 小果树、Lv.13 常青树、Lv.14 小太阳、Lv.15 今日之星。
- 等级/经验/额度规则只在 Rust 端实现；前端不重复公式，依赖后端返回的 `ProfileState` 字段展示。
- 低功耗：仅提醒后台任务每 30 秒一次索引轻查询；无网络轮询；隐藏窗口无动画无高频定时器（仅挂件每分钟一次跨天检查）；处理 macOS App Nap 节流。
- V1 不含：同步/账号/网络请求/手机端/日程时间段/重复规则/签名公证/搜索/标签/多主题/连续打卡或扣分。
- 仓库已初始化，远程 `origin = git@github.com:mubai-jf/TodayWell.git`，分支 `main`；命令默认在项目根 `TodayWell/` 执行；包管理器 npm；需本机已装 Rust 工具链（rustup）与 Node。
- 每个任务结束 `npm test`、`npm run typecheck`（前端）与 `cd src-tauri && cargo test`（Rust）通过后再提交；新增文件显式 `git add`。

---

### Task 1: Tauri 2 + Vue3 工程骨架

**Files:**
- Create: `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `.gitignore`
- Create: `src/main.ts`, `src/App.vue`, `src/vite-env.d.ts`
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/icons/*`

**Interfaces:**
- Produces：脚本 `dev: tauri dev`、`build: tauri build`、`vite:dev: vite`、`vite:build: vite build`、`typecheck: vue-tsc --noEmit`、`test: vitest run`；Tauri 主窗口加载 Vite 页面。
- 前置检查：`rustc --version`、`node -v`、`xcode-select -p`（macOS）可用。

- [ ] **Step 1: 初始化前端与 Tauri**

```bash
npm init -y
npm i vue pinia @fullcalendar/vue3 @fullcalendar/core @fullcalendar/daygrid @fullcalendar/interaction @tauri-apps/api
npm i -D @tauri-apps/cli vite @vitejs/plugin-vue typescript vue-tsc vitest
```

`src-tauri/Cargo.toml` 依赖：`tauri = { version = "2", features = ["tray-icon"] }`、`tauri-plugin-notification = "2"`、`tauri-plugin-autostart = "2"`、`tauri-plugin-dialog = "2"`、`tauri-plugin-single-instance = "2"`、`serde = { version = "1", features = ["derive"] }`、`serde_json = "1"`、`rusqlite = { version = "0.32", features = ["bundled"] }`、`uuid = { version = "1", features = ["v4"] }`、`chrono = "0.4"`；`[target.'cfg(target_os = "macos")'.dependencies]` 加 `objc2` / `objc2-app-kit`（设挂件窗口层级用）。

`tauri.conf.json`：`productName: TodayWell`、`identifier: com.todaywell.app`、`build: { devUrl: "http://localhost:5173", frontendDist: "../dist", beforeDevCommand: "npm run vite:dev", beforeBuildCommand: "npm run vite:build" }`、app.windows 一个主窗口（`width: 1120, height: 760, minWidth: 900, minHeight: 620, resizable: true, decorations: true`——macOS 保留系统原生红绿灯按钮，Windows 保留系统原生窗口控制按钮；挂件窗口为另一独立无边框窗口，在 Task 17 创建）。
`capabilities/default.json`：`permissions: ["core:default", "notification:default", "dialog:default", "autostart:default"]`；`.gitignore`：`node_modules/ dist/ out/ src-tauri/target/ *.db`。

- [ ] **Step 2: 最小前后端跑通**

`src-tauri/src/main.rs` 调 `todaywell_lib::run()`；`lib.rs` 注册空 `invoke_handler` 与插件，启动主窗口；`App.vue` 显示“今日事 TodayWell”。

- [ ] **Step 3: 验证** `npm run dev` 弹出窗口；`npm run typecheck` 0 错误；`cd src-tauri && cargo test` 通过（空测试）
- [ ] **Step 4: Commit** `git add package.json package-lock.json vite.config.ts tsconfig.json index.html .gitignore src src-tauri && git commit -m "chore: 初始化 Tauri 2 + Vue3 工程骨架"`

---

### Task 2: 前后端契约（类型、命令名、事件名）

**Files:**
- Create: `src/types.ts`, `src/api.ts`（骨架）, `src-tauri/src/model.rs`

**Interfaces:**
- Produces `src/types.ts`（字段与 Rust serde JSON 的 snake_case 一一对应）：

```ts
export type EntryKind = 'todo' | 'note'
export interface Entry {
  id: string; kind: EntryKind; date: string; time: string | null
  title: string; content: string
  reminder_at: number | null; reminder_fired: number
  done_at: number | null; xp_awarded_at: number | null
  deleted_at: number | null; created_at: number; updated_at: number
}
export interface EntryInput {
  kind: EntryKind; date: string; time?: string | null
  title?: string; content?: string; reminder_at?: number | null
}
export type EntryPatch = Partial<Pick<Entry,
  'date' | 'time' | 'title' | 'content' | 'reminder_at' | 'done_at'>>
export interface Title { id: string; name: string; min_level: number }
export interface ProfileState {
  xp: number; level: number; level_start_xp: number; next_level_xp: number
  is_max_level: boolean
  current_title_id: string; unlocked_title_ids: string[]; titles: Title[]
  weekly_done_count: number; weekly_limit: number
}
export interface BackupFile { schemaVersion: 1; exportedAt: number; entries: Entry[]; profile?: { xp: number; selected_title: string | null } }
export interface ImportResult { created: number; updated: number; skipped: number }
```

- Produces 命令名（`invoke` 第一参数）与事件名常量：

```ts
// src/api.ts 中的命令字符串
// entries_list_month {year, month} -> Entry[]
// entries_list_by_date {date} -> Entry[]
// entries_list_overdue {today} -> Entry[]
// entries_create {input} -> Entry
// entries_update {id, patch} -> Entry
// entries_remove {id} -> null
// entries_set_done {id, done} -> Entry
// settings_get {key, fallback} -> unknown
// settings_set {key, value} -> null
// autostart_get {} -> boolean
// autostart_set {enabled} -> null
// backup_export {} -> { canceled: boolean; filePath?: string }
// backup_import {} -> { canceled: boolean; created?: number; updated?: number; skipped?: number }
// profile_get {} -> ProfileState
// profile_set_title {titleId} -> ProfileState
// widget_open_main {entryId?: string} -> null
// 事件：entries:changed、profile:changed（payload ProfileState）、
//       profile:level-up（payload { level: number; new_titles: Title[] }）、
//       app:focus-entry（payload { entryId?: string; date?: string }）
```

- Produces `src-tauri/src/model.rs`：与上面 TS 结构逐字段对应的 `Entry`、`EntryInput`、`EntryPatch`、`Title`、`ProfileState`、`BackupFile`、`ImportResult`（`#[derive(Serialize, Deserialize, Clone, Debug)]`，字段名保持 snake_case）。

- [ ] **Step 1: 写两文件，`npm run typecheck` 与 `cargo check` 通过**
- [ ] **Step 2: Commit** `git add src/types.ts src/api.ts src-tauri/src/model.rs && git commit -m "feat: 定义前后端数据契约与命令/事件名"`

---

### Task 3: Rust SQLite 连接与迁移

**Files:**
- Create: `src-tauri/src/db.rs`（`mod tests`）

**Interfaces:**
- Produces: `pub fn open_database(path: &Path) -> rusqlite::Result<Connection>`（WAL、外键、按 `user_version` 执行迁移）；迁移 v1 建表：

```sql
CREATE TABLE entries (
  id TEXT PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('todo','note')),
  date TEXT NOT NULL, time TEXT, title TEXT NOT NULL, content TEXT NOT NULL,
  reminder_at INTEGER, reminder_fired INTEGER NOT NULL DEFAULT 0,
  done_at INTEGER, xp_awarded_at INTEGER, deleted_at INTEGER,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE INDEX idx_entries_date ON entries(date);
CREATE INDEX idx_entries_reminder ON entries(reminder_at, reminder_fired);
CREATE INDEX idx_entries_xp ON entries(xp_awarded_at);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
```

- [ ] **Step 1: 写 `#[cfg(test)]` 失败测试**：内存库建表存在、`user_version == 1`、重复打开同一文件幂等（用 `tempfile` 临时目录）
- [ ] **Step 2: 运行确认失败** `cd src-tauri && cargo test db::` Expected: FAIL
- [ ] **Step 3: 实现 db.rs**
- [ ] **Step 4: 运行确认通过** Expected: PASS
- [ ] **Step 5: Commit** `git add src-tauri && git commit -m "feat: Rust 侧 SQLite 连接与迁移"`

---

### Task 4: Rust entries 仓储

**Files:**
- Create: `src-tauri/src/entries.rs`（`mod tests`）

**Interfaces:**
- Produces（`EntriesRepo<'a>(&'a Connection)` 或一组自由函数，统一用 `pub struct EntriesRepo` 持有 `&Connection`）：

```rust
pub fn list_month(year: i32, month: u32) -> Result<Vec<Entry>, String>   // month 1-12；未删除、date 在当月；ORDER BY date, time
pub fn list_by_date(date: &str) -> Result<Vec<Entry>, String>            // 未删除且 date = 参数；ORDER BY kind, time, created_at
pub fn list_overdue(today: &str) -> Result<Vec<Entry>, String>           // 未删除、kind='todo'、done_at IS NULL、date < today；ORDER BY date
pub fn get(id: &str) -> Result<Option<Entry>, String>                    // 软删除视为 None
pub fn create(input: EntryInput, now_ms: i64, id: String) -> Result<Entry, String>  // 写 UUID/created_at/updated_at/deleted_at=null/done_at=null/reminder_fired=0/xp_awarded_at=null
pub fn update(id: &str, patch: EntryPatch, now_ms: i64) -> Result<Entry, String>    // 不存在 Err("ENTRY_NOT_FOUND")；校验同 create；更新 updated_at
pub fn remove(id: &str, now_ms: i64) -> Result<(), String>               // 写 deleted_at + updated_at
pub fn set_done(id: &str, done: bool, now_ms: i64) -> Result<Entry, String>         // true 写 done_at=now，false 置 NULL；仅 todo 允许，否则 Err("NOT_A_TODO")
pub fn claim_todo_xp(id: &str, awarded_at: i64) -> Result<bool, String>             // UPDATE ... SET xp_awarded_at=? WHERE id=? AND kind='todo' AND xp_awarded_at IS NULL；changes>0 为 true
pub fn count_todo_xp_awarded_between(from_ms: i64, to_ms: i64) -> Result<i64, String> // kind='todo' 且 xp_awarded_at ∈ [from, to) 条数（含已软删除）
pub fn all_for_reminder() -> Result<Vec<Entry>, String>                 // 未删除、kind='todo'、done_at IS NULL、reminder_at 非空、reminder_fired=0
pub fn find_including_deleted(id: &str) -> Result<Option<Entry>, String>
pub fn upsert_from_backup(e: Entry) -> Result<&'static str, String>     // "created" / "updated" / "skipped"（按 e.updated_at 比较）
```

校验规则：`todo` 必须 `title.trim()` 非空；`note` 必须 `content.trim()` 非空；`date` 必须合法 `YYYY-MM-DD`；`time` 为 None 或合法 `HH:MM`；`note` 的 `time` 强制 None。全部 SQL 用 `?` 参数化；时间与 UUID 由调用方传入（可测）。

- [ ] **Step 1: 写失败测试**（todo 缺 title / note 缺 content / 非法 date 均 Err；create 写默认字段；list_month 月份边界与软删除过滤；list_by_date 排序；list_overdue 只取未完成 todo 且 date < today；set_done 切换与 note 报 NOT_A_TODO；claim_todo_xp 首次 true 二次 false；count_todo_xp_awarded_between 左闭右开；update 不存在报错并递增 updated_at；upsert_from_backup 三分支）
- [ ] **Step 2: 运行确认失败** → **Step 3: 实现** → **Step 4: 运行确认通过**
- [ ] **Step 5: Commit** `git add src-tauri && git commit -m "feat: Rust 侧 entries 仓储"`

---

### Task 5: Rust settings 仓储

**Files:**
- Create: `src-tauri/src/settings.rs`（`mod tests`）

**Interfaces:**
- Produces: `get_json(conn, key, fallback) -> serde_json::Value`、`set_json(conn, key, &Value)`、便捷 `get_i64/set_i64/get_string/set_string/get_bool/set_bool`（UPSERT）。

- [ ] **Step 1: 失败测试**（缺失回退 fallback；数值/字符串/布尔/对象往返；覆盖生效） → **Step 2: 实现** → **Step 3: 通过**
- [ ] **Step 4: Commit** `git add src-tauri && git commit -m "feat: Rust 侧 settings 键值仓储"`

---

### Task 6: Tauri commands 与事件接线

**Files:**
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`, `src/api.ts`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`

**Interfaces:**
- Produces `AppState { db: Mutex<Connection> }`（`lib.rs` 开启 db 后 `manage`）；`commands.rs` 实现 Task 2 列出的全部 entries/settings 命令（levels/profile/backup/autostart/widget 相关的先用桩返回，后续任务替换）。
- 变更类命令成功后 `app.emit("entries:changed", ())`。
- `src/api.ts` 完整封装（`import { invoke } from '@tauri-apps/api/core'`、`listen` 来自 `@tauri-apps/api/event`）：

```ts
export const api = {
  entries: {
    listMonth: (year: number, month: number) => invoke<Entry[]>('entries_list_month', { year, month }),
    listByDate: (date: string) => invoke<Entry[]>('entries_list_by_date', { date }),
    listOverdue: (today: string) => invoke<Entry[]>('entries_list_overdue', { today }),
    create: (input: EntryInput) => invoke<Entry>('entries_create', { input }),
    update: (id: string, patch: EntryPatch) => invoke<Entry>('entries_update', { id, patch }),
    remove: (id: string) => invoke<null>('entries_remove', { id }),
    setDone: (id: string, done: boolean) => invoke<Entry>('entries_set_done', { id, done }),
    onChanged: (cb: () => void) => listen('entries:changed', cb),
  },
  settings: { get: <T>(key: string, fallback: T) => invoke<T>('settings_get', { key, fallback }), set: (key: string, value: unknown) => invoke<null>('settings_set', { key, value }) },
  autostart: { get: () => invoke<boolean>('autostart_get'), set: (enabled: boolean) => invoke<null>('autostart_set', { enabled }) },
  backup: {
    export: () => invoke<{ canceled: boolean; filePath?: string }>('backup_export'),
    import: () => invoke<{ canceled: boolean; created?: number; updated?: number; skipped?: number }>('backup_import'),
  },
  profile: {
    get: () => invoke<ProfileState>('profile_get'),
    setTitle: (titleId: string) => invoke<ProfileState>('profile_set_title', { titleId }),
    onChanged: (cb: (s: ProfileState) => void) => listen<ProfileState>('profile:changed', e => cb(e.payload)),
    onLevelUp: (cb: (p: { level: number; new_titles: Title[] }) => void) => listen('profile:level-up', e => cb(e.payload as never)),
  },
  widget: { openMain: (entryId?: string) => invoke<null>('widget_open_main', { entryId }) },
}
```

- [ ] **Step 1: 实现 AppState、commands 壳与 api.ts，注册 `generate_handler![...]`**
- [ ] **Step 2: 验证** `cargo check`、`npm run typecheck` 通过；`npm run dev` 中前端执行 `api.entries.listMonth(2026, 12)` 返回 `[]` 无报错
- [ ] **Step 3: Commit** `git add src src-tauri && git commit -m "feat: Tauri commands 与前端 api 接线"`

---

### Task 7: 前端外壳、主题样式与 entries store

**Files:**
- Create: `src/styles/theme.css`, `src/stores/entries.ts`, `src/lib/date.ts`
- Modify: `src/main.ts`, `src/App.vue`

**Interfaces:**
- Produces `date.ts`：`todayStr(): string`（本地 `YYYY-MM-DD`）、`formatMonthTitle(y, m)`。
- Produces `useEntriesStore()` state `viewYear, viewMonth, selectedDate, monthEntries, dayEntries, overdueTodos`；actions `selectDate(date)`（加载该日 + 若为今天加载逾期）、`prevMonth()` / `nextMonth()` / `goToday()`、`reload()`、`create` / `update` / `remove` / `setDone`（变更后 `reload()`）；`init()` 订阅 `api.entries.onChanged` 并以今天初始化。
- `theme.css`：奶油浅底、柔光点缀色、圆角卡片 CSS 变量与基础类。
- 窗口与滚动骨架：`html, body, #app` 占满视口高度，根容器 `display:flex; flex-direction:column; overflow:hidden`；主内容区 `overflow-y:auto`；顶栏在 macOS 下左侧预留约 78px 安全区给系统红绿灯（用 `navigator.userAgent.includes('Mac')` 给 body 加 `is-mac` 类控制 padding-left）；挂件窗口（`is-widget` 类）不预留。
- App.vue 四区布局：顶栏 + 可滚动主内容（月历区 + 当日详情区，窄窗口时上下堆叠或详情面板内部滚动）+ 底部语句区。

- [ ] **Step 1: 安装 Pinia 到 main.ts，实现 store / date.ts / 基础样式 / App.vue 四区骨架（含窗口滚动骨架与 macOS 红绿灯安全区）**
- [ ] **Step 2: 验证** `npm run dev`：拉伸窗口宽高到最小 900×620 时内容可滚动不被裁切、月历与详情不重叠；`npm run typecheck` 通过
- [ ] **Step 3: Commit** `git add src && git commit -m "feat: 应用外壳、清新主题与条目 store"`

---

### Task 8: 月历视图（年月切换、日期格提示、点选日期）

**Files:**
- Create: `src/views/CalendarView.vue`, `src/lib/calendar.ts`, `src/lib/calendar.test.ts`, `src/lib/holidays.ts`, `src/lib/holidays.test.ts`, `src/data/holidays/2026.json`

**Interfaces:**
- Produces `calendar.ts` 纯函数：`monthGrid(year, month): string[][]`（周一起始矩阵，补齐前后月）；`countByDate(entries: Entry[]): Record<string, number>`；`toFcEvents(entries: Entry[], selectedDate: string, today: string): EventInput[]`（无时间日期事件，`allDay: true`，按日期聚合）。
- Produces `holidays.ts` 纯函数：`dayMark(dateStr: string): DayMark`，其中 `DayMark = { type: 'holiday'; name: string } | { type: 'workday' } | { type: 'weekend' } | { type: 'normal' }`；判定优先级：内置年度数据中的 `holidays` → `workdays`（覆盖周末）→ 周六/周日 `weekend` → `normal`；未收录年份只回退周末判断。
- 数据文件 `src/data/holidays/2026.json` 结构：`{ "year": 2026, "holidays": { "2026-01-01": "元旦", ... }, "workdays": ["2026-01-04", ...] }`；录入 2026 官方安排：元旦 1/1–1/3、补班 1/4；春节 2/15–2/23、补班 2/14 与 2/28；清明节 4/4–4/6；劳动节 5/1–5/5、补班 5/9；端午节 6/19–6/21；中秋节 9/25–9/27；国庆节 10/1–10/7、补班 9/20 与 10/10。
- CalendarView：FullCalendar `dayGridPlugin`（仅月视图、隐藏自带 header），`height: 'auto'` 自适应容器高度，`dayCellContent` 渲染日期数字 + 节假日/补班/周末样式与文字（holiday 浅粉底 + 节日名/“休”，workday 浅黄底 + “班”标记，weekend 日期数字暖色）+（有记录时）圆点或数字；`dateClick` → `store.selectDate(dateStr)`；今天与选中日高亮；顶栏 `‹ / 年月标题 / › / 回到今天`；月历下方一行小图例（法定假日 / 调休补班 / 周末）；窗口较窄时详情面板下移，可滚动查看。

- [ ] **Step 1: 写 calendar.test.ts 与 holidays.test.ts 失败测试**（周一起始矩阵、跨月补齐、闰年 2 月；countByDate 聚合；toFcEvents 映射；dayMark：2026-10-01 → holiday 国庆节、2026-10-10 → workday、2026-10-11 → weekend、2026-10-08 → normal、2027-01-02 → weekend）
- [ ] **Step 2: 实现 holidays.ts / 2026.json / calendar.ts 与 CalendarView.vue（含节假日样式与图例）**
- [ ] **Step 3: 验证** `npm test -- src/lib/calendar.test.ts src/lib/holidays.test.ts` PASS；`npm run dev` 年月切换、回到今天、点选正常，2026 年国庆/补班/周末显示正确
- [ ] **Step 4: Commit** `git add src && git commit -m "feat: 月历视图、节假日显示与年月切换"`

---

### Task 9: 当日详情面板与待办/备注表单

**Files:**
- Create: `src/views/DayPanel.vue`, `src/components/TodoForm.vue`, `src/components/NoteForm.vue`

**Interfaces:**
- `DayPanel`：展示选中日期标题、备注列表、待办列表、逾期分组（仅今天）、“＋ 待办”“＋ 备注”；内容超出时面板内部滚动（`overflow-y:auto`）。
- `TodoForm` props `{ entry?: Entry | null; date: string }`：标题（必填）、完成日期 `<input type="date">`（默认 `date`）、完成时刻 `<input type="time">`（可空）、到点提醒开关 + 日期时刻输入（默认预填完成日期当天 09:00，转 UTC 毫秒存 `reminder_at`）。
- `NoteForm` props `{ entry?: Entry | null; date: string }`：多行 `<textarea>`（必填，保留换行）。保存/删除走 store，成功后关闭。

- [ ] **Step 1: 实现三个组件并接入 DayPanel（点条目编辑、删除带确认）**
- [ ] **Step 2: 验证** 手动建待办（含时刻与提醒）、多行备注、编辑、删除；`npm run typecheck` 通过
- [ ] **Step 3: Commit** `git add src && git commit -m "feat: 当日详情面板与待办/备注表单"`

---

### Task 10: 待办顺延、置灰与取消

**Files:**
- Create: `src/lib/todos.ts`, `src/lib/todos.test.ts`
- Modify: `src/views/DayPanel.vue`

**Interfaces:**
- Produces `todos.ts`：`overdueSourceLabel(dueDate, today): string`（同一自然周显示“周X到期”，跨周显示“M月D日到期”）；`pendingOverdue(overdue: Entry[], today: string): Entry[]`；`isDone(e: Entry): boolean`。
- DayPanel：已完成待办置灰并可点击取消（`setDone(id,false)`）；今天面板逾期分组展示 `overdueTodos` 带来源标签、可直接勾选；完成/取消后跨日期一致（重拉后原日期同样置灰/恢复）。

- [ ] **Step 1: 写 todos.test.ts 失败测试**（同周/跨周标签；isDone；pendingOverdue 过滤）
- [ ] **Step 2: 实现并接入 DayPanel；测试通过**
- [ ] **Step 3: 验证** 手动把待办改到过去日期 → 今天逾期区出现带标签 → 勾选 → 原日期也置灰、取消恢复
- [ ] **Step 4: Commit** `git add src && git commit -m "feat: 逾期待办顺延与完成态联动"`

---

### Task 11: 每日一句与完成反馈

**Files:**
- Create: `src/lib/quotes.ts`, `src/lib/quotes.test.ts`
- Modify: `src/App.vue`, `src/views/DayPanel.vue`

**Interfaces:**
- Produces：`DAILY_QUOTES: string[]`（≥30 条）、`ENCOURAGE_QUOTES: string[]`（≥20 条）、`dailyQuote(dateStr): string`（按日期确定性选取）、`randomEncourage(rand?): string`。
- App.vue 底部固定显示 `dailyQuote(todayStr())`，每分钟检查跨天刷新；勾选完成待办时在操作位置飘出 `randomEncourage()`，约 2.5 秒淡出（纯 CSS 动效，结束后不再占 CPU）。

- [ ] **Step 1: 写 quotes.test.ts 失败测试**（同日稳定、邻日变化、池非空、randomEncourage 在池内）
- [ ] **Step 2: 实现并接入，测试通过**
- [ ] **Step 3: Commit** `git add src && git commit -m "feat: 每日暖心句与完成鼓励反馈"`

---

### Task 12: Rust 等级经验规则与 profile 服务

**Files:**
- Create: `src-tauri/src/profile.rs`（含 `levels` 子模块与 `mod tests`）
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/entries.rs`（若需导出常量/辅助）

**Interfaces:**
- `levels` 模块常量与函数：

```rust
pub const XP_TODO_DONE: i64 = 10;
pub const XP_DAILY_RECORD: i64 = 5;
pub const WEEKLY_TODO_XP_LIMIT: i64 = 15;
pub const MAX_LEVEL: i32 = 15;
pub struct TitleDef { pub id: &'static str, pub name: &'static str, pub min_level: i32 }
pub const TITLES: [TitleDef; 10] = [ /* Lv.1 小芽芽 sprout、2 新芽 new-leaf、3 小树苗 sapling、5 向阳苗 sunny-seedling、7 小青藤 vine、9 会开花 bloom、11 小果树 fruit-tree、13 常青树 evergreen、14 小太阳 little-sun、15 今日之星 star-of-today */ ];
pub fn level_start_xp(level: i32) -> i64   // 0..=15：Σ_{k=1}^{L-1}(50+(k-1)*30)；level_start_xp(15) == 3430
pub fn level_for_xp(xp: i64) -> i32        // 1..=15，封顶 15
pub fn next_level_xp(xp: i64) -> i64       // 未满级 level_start_xp(level+1)；满级 level_start_xp(MAX_LEVEL)
pub fn titles_for_level(level: i32) -> Vec<TitleDef>   // 或返回索引切片
pub fn week_range(now_ms: i64) -> (i64, i64)           // 本地时间本周一 00:00 ~ 下周一 00:00（chrono Local）
```

- `profile` 服务函数（以 `&Connection` + `now_ms: i64` + `today: &str` 为入参，便于单测）：

```rust
pub fn get_state(conn: &Connection, now_ms: i64) -> Result<ProfileState, String>
// xp 读 settings.xp（默认0）；level_level_start_xp/next_level_xp/is_max_level 按 levels 计算；
// unlocked_title_ids = titles_for_level(level) 的 id；current_title_id = settings.selected_title 若已解锁否则最高已解锁；
// weekly_done_count = entries::count_todo_xp_awarded_between(week_range(now_ms))；weekly_limit = WEEKLY_TODO_XP_LIMIT；titles 全量
pub fn select_title(conn: &Connection, title_id: &str, now_ms: i64) -> Result<ProfileState, String>
// 不存在或未解锁 -> Err("TITLE_LOCKED")；写 settings.selected_title
pub fn on_record_created(conn: &Connection, now_ms: i64, today: &str) -> Result<(ProfileState, bool), String>
// today == settings.last_record_bonus_date 则不变；否则 xp += 5 并写 last_record_bonus_date=today；leveled_up = level 是否升高
pub fn on_todo_done(conn: &Connection, id: &str, now_ms: i64, today: &str) -> Result<(ProfileState, bool, bool), String>
// (state, leveled_up, quota_exceeded)：先查 count_todo_xp_awarded_between(week_range(now_ms)) >= 15 则直接返回 quota_exceeded=true（不写 xp_awarded_at、不加经验）；
// 否则 entries::claim_todo_xp(id, now_ms) 为 true 才 xp += 10
```

- 命令接线：`entries_create` 成功后调 `on_record_created`；`entries_set_done` 且 `done==true` 成功后调 `on_todo_done`；XP 变化 `emit("profile:changed", state)`，`leveled_up` 时再 `emit("profile:level-up", { level, new_titles })`；新增 `profile_get` / `profile_set_title`（后者成功后广播 `profile:changed`）。

- **Tests**（内存库 + 传入固定 `now_ms` / `today`）：
  - levels：`level_for_xp(0)==1`；`level_start_xp(2)-1`→1、`level_start_xp(2)`→2；`level_start_xp(15)==3430`；`level_for_xp(3429)==14`、`level_for_xp(3430)==15`、`level_for_xp(99999)==15`；`next_level_xp(3430)==3430`；`TITLES.len()==10` 且 min_level 恰为 `[1,2,3,5,7,9,11,13,14,15]`；`week_range` 用本地时间构造周三 `2026-12-16 10:00` 断言起止为当周一周一 00:00 与下周一 00:00、周日 23:59 仍属当周。
  - profile：完成待办 +10 且二次调用不再加；取消后再勾不重复加；同一天建两条记录只 +5 一次、次日再建再 +5；本周第 15 条仍 +10，第 16 条 `quota_exceeded==true`、xp 不变且 `xp_awarded_at` 仍 NULL；时钟推到下周一后额度重置；跨阈值 `leveled_up==true`；`select_title` 未解锁/不存在报 `TITLE_LOCKED`、已解锁成功并持久化。

- [ ] **Step 1: 写失败测试 → 运行确认失败**
- [ ] **Step 2: 实现 levels / profile → 测试通过**
- [ ] **Step 3: 接入 commands 与事件，`cargo test` + `npm run typecheck` 通过**
- [ ] **Step 4: Commit** `git add src-tauri && git commit -m "feat: Rust 侧等级经验规则与称号服务"`

---

### Task 13: 等级徽章、称号面板与升级祝贺

**Files:**
- Create: `src/stores/profile.ts`, `src/components/LevelBadge.vue`, `src/components/TitlePanel.vue`
- Modify: `src/App.vue`, `src/styles/theme.css`

**Interfaces:**
- Produces：`useProfileStore()` state `profile: ProfileState | null`、`levelUpToast: { level: number; new_titles: Title[] } | null`；actions `init()`（`api.profile.get()` + 订阅 `onChanged` / `onLevelUp`）、`selectTitle(id)`、`dismissLevelUp()`。
- `LevelBadge.vue`：顶栏显示 `Lv.{level}` + 当前称号名 + 细进度条（`is_max_level ? 1 : (xp - level_start_xp) / (next_level_xp - level_start_xp)`，满级显示“已满级”）；点击 emit `open-panel`。
- `TitlePanel.vue`：列出 `titles`（已解锁可点击切换、未解锁置灰显示解锁等级），当前称号有标记；顶部显示“本周完成经验 {weekly_done_count}/{weekly_limit}”，满额提示“本周经验额度已用完，下周继续”；关闭按钮。
- 升级祝贺：收到 `onLevelUp` 在屏幕中上方弹圆角提示卡（“升到 Lv.{level} 啦！” + 新解锁称号名 + 暖心一句），约 3 秒自动消失。

- [ ] **Step 1: 实现 profile store 与 LevelBadge / TitlePanel，接入 App.vue 顶栏**
- [ ] **Step 2: 实现升级祝贺弹层，`npm run typecheck` 通过**
- [ ] **Step 3: 验证** 手动：完成待办经验与进度条变化、额度计数 x/15；跨阈值弹祝贺与新称号；切换已解锁称呼重启保持；超 15 条后完成不加经验但正常置灰
- [ ] **Step 4: Commit** `git add src && git commit -m "feat: 等级徽章、称号面板与升级祝贺"`

---

### Task 14: Rust 提醒扫描器（到点弹系统通知）

**Files:**
- Create: `src-tauri/src/reminders.rs`（`mod tests`）
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs`

**Interfaces:**
- Produces：

```rust
pub fn compute_due(entries: Vec<Entry>, now_ms: i64) -> Vec<Entry>
// done_at 非空、reminder_at 空、reminder_fired==1 跳过；reminder_at <= now 且 reminder_at >= now - CATCH_UP_WINDOW_MS 产出
pub fn scan_once(conn: &Connection, now_ms: i64) -> Result<Vec<Entry>, String>
// all_for_reminder -> compute_due -> 逐条 update reminder_fired=1（写 updated_at? 不改 updated_at，仅置 reminder_fired） -> 返回到期条目
pub fn start_scanner(app: AppHandle)
// 启动时先 scan_once 并通知；随后 loop { thread::sleep(SCAN_INTERVAL_MS); scan_once; 通知 }
pub fn notify_due(app: &AppHandle, due: &[Entry])
// 1 条：title="今日事提醒"，body=待办标题；多条：合并为“有 N 条错过的提醒”；
// 通知通过 tauri_plugin_notification；点击通知唤起主窗口并 emit "app:focus-entry" { entryId, date }
// 提醒命中时还需 emit "entries:changed" 刷新界面
```

- 在 `lib.rs setup` 中 `std::thread::spawn` 启动 `start_scanner`；数据库访问通过 `AppState.db` 的 Mutex。
- 低功耗保证：单后台线程 + 30 秒一次索引查询；无网络、无界面唤醒。

- [ ] **Step 1: 写失败测试**（固定 now：到点触发一次并置 fired；二次扫描不重复；未到点不触发；已完成不触发；24h 内补发、超过不补）
- [ ] **Step 2: 实现 reminders.rs，`cargo test reminders::` 通过**
- [ ] **Step 3: 接入 lib.rs setup 与通知点击聚焦，`npm run dev` 手动验证：建 1 分钟后提醒待办 → 到点系统通知 → 点击唤起主窗口**
- [ ] **Step 4: Commit** `git add src-tauri && git commit -m "feat: 后台提醒扫描与系统通知"`

---

### Task 15: 托盘驻留、单实例锁、关闭即隐藏

**Files:**
- Create: `src-tauri/src/tray.rs`, `src-tauri/resources/trayTemplate.png`, `src-tauri/resources/trayTemplate@2x.png`（16/32px 单色图标）
- Modify: `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`

**Interfaces:**
- Produces `setup_tray(app: &AppHandle)`：TrayIconBuilder（macOS `icon_as_template(true)`）菜单项：快速新建、显示/隐藏主窗口、显示/隐藏桌面挂件（CheckMenuItem）、开机自启（CheckMenuItem）、退出；左键点击切换主窗口显隐；提供 `refresh_tray_menu(app)` 在状态变化后刷新勾选。
- 生命周期：`tauri-plugin-single-instance` 回调中显示并聚焦主窗口；主窗口 `on_window_event` 的 `CloseRequested`：手动退出标志未置位则 `api.prevent_close()` + `window.hide()`；托盘“退出”先置退出标志再 `app.exit(0)`；macOS `RunEvent::Reopen` 显示主窗口。
- 快速新建：显示主窗口并 `emit("app:focus-entry", { date: 今天 })`（前端打开今天并聚焦新建待办）。

- [ ] **Step 1: 实现 tray.rs 与 lib.rs 生命周期改造，注册 single-instance 插件**
- [ ] **Step 2: 验证** `npm run dev`：关主窗隐藏、托盘仍在；菜单各项正常；二次启动唤起已有窗口
- [ ] **Step 3: Commit** `git add src-tauri && git commit -m "feat: 托盘驻留与单实例"`

---

### Task 16: 开机自启开关

**Files:**
- Create: `src-tauri/src/autostart.rs`
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src/App.vue`（设置弹层）

**Interfaces:**
- Produces `autostart_get() -> Result<bool>`、`autostart_set(enabled) -> Result<()>`：封装 `tauri-plugin-autostart` 的 `AutostartManager`（MacLinux 用 LaunchAgent 默认，Windows 用注册表）；`set` 成功后 `refresh_tray_menu(app)`。
- 设置弹层（顶栏齿轮打开）：开机自启开关、桌面挂件显示开关、导出 JSON、导入 JSON。

- [ ] **Step 1: 接入插件并实现命令（dev 环境验证读写不报错）**
- [ ] **Step 2: 实现设置弹层，接入自启开关与托盘勾选同步**
- [ ] **Step 3: 验证** `npm run dev` 切换开关无报错，托盘菜单勾选态同步
- [ ] **Step 4: Commit** `git add src src-tauri && git commit -m "feat: 开机自启开关与设置弹层"`

---

### Task 17: 桌面挂件窗口

**Files:**
- Create: `src-tauri/src/widget.rs`, `src/widget/Widget.vue`, `src/widget/main.ts`
- Modify: `src/main.ts`（按窗口 label 分流）, `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs`, `src-tauri/tauri.conf.json`

**Interfaces:**
- Produces `widget.rs`：
  - `show_widget(app)` / `hide_widget(app)` / `toggle_widget(app)`：用 `WebviewWindowBuilder`（或预定义 label `widget` 窗口）创建/显隐；参数：`inner_size(300, 380)`、`decorations(false)`、`transparent(true)`、`skip_taskbar(true)`、`shadow(false)`、`resizable(false)`；macOS 额外用 objc2 将 NSWindow level 设为桌面层；位置读 `settings.widget_x/widget_y`，缺失则主屏右上角留边距；`on_window_event` 的 `Moved` 防抖写回坐标（300ms 可在前端或 Rust 侧定时落盘）。
  - 启动时按 `settings.widget_visible` 恢复显隐（默认隐藏）。
  - 窗口 label 固定 `"widget"`，加载同一前端入口；`main.ts` 用 `getCurrentWebviewWindow().label === 'widget'` 决定挂载 `Widget.vue` 或 `App.vue`。
- `Widget.vue`：加载今日待办（今日到期未完成 + 逾期带来源标注），最多展示若干条 + “打开今日事”；空态显示暖心提示；点击调用 `api.widget.openMain()`；监听 `api.entries.onChanged` 刷新；每分钟检查跨天则重载；窗口隐藏时不渲染动画。
- `widget_open_main` 命令：显示并聚焦主窗口，向主窗口 emit `app:focus-entry`。
- 托盘菜单 `显示/隐藏桌面挂件` 与设置弹层开关均调 `toggle_widget`/`set_widget_visible` 并持久化 `widget_visible`。

- [ ] **Step 1: 实现 widget.rs 窗口管理与命令**
- [ ] **Step 2: 实现 Widget.vue 与前端 label 分流，接入托盘与设置开关**
- [ ] **Step 3: 验证** `npm run dev`：挂件显示今日待办与逾期标注；拖动重启位置保持；显隐正常；点击唤起主窗
- [ ] **Step 4: Commit** `git add src src-tauri && git commit -m "feat: 桌面挂件窗口"`

---

### Task 18: 导出 / 导入 JSON

**Files:**
- Create: `src-tauri/src/backup.rs`（`mod tests`）
- Modify: `src-tauri/src/commands.rs`, `src/App.vue`（设置弹层按钮）

**Interfaces:**
- Produces：

```rust
pub fn validate_backup(raw: &serde_json::Value) -> Result<BackupFile, String>  // 失败 Err("INVALID_BACKUP")；profile 可缺省
pub fn export_to_file(conn: &Connection, path: &Path, now_ms: i64) -> Result<(), String>
// 未删除全量条目 + profile{xp, selected_title} -> { schemaVersion: 1, exportedAt: now_ms, entries, profile }
pub fn import_from_file(conn: &Connection, path: &Path) -> Result<ImportResult, String>
// 校验 -> 逐条 upsert_from_backup（走专用入口，不触发任何经验发放）-> profile 存在时恢复 settings.xp 与 selected_title（未解锁则回退最高已解锁）-> 统计 created/updated/skipped
```

- 命令 `backup_export`：用 tauri-plugin-dialog 保存对话框（默认文件名 `todaywell-backup-YYYYMMDD.json`），取消返回 `{canceled:true}`；`backup_import`：打开对话框 → 导入成功 `emit("entries:changed")` 与 `emit("profile:changed")` 并返回 `ImportResult`；前端导入前 `confirm('导入将覆盖同 id 且更新时间更新的条目，并恢复备份中的等级经验与称号，继续？')`。
- 测试：round-trip 导出后清库导入计数正确、数据与 profile 一致；旧备份缺 `profile` 仍可导入；非法 schemaVersion / 缺必填字段报 INVALID_BACKUP；旧 updated_at skipped、新 updated_at updated；导入不会改变 xp 之外的任何经验发放记录（条目的 `xp_awarded_at` 保持备份原样，不新增任何经验奖励）。

- [ ] **Step 1: 写失败测试 → 实现 backup.rs → `cargo test backup::` 通过**
- [ ] **Step 2: 接入 commands 与设置弹层按钮，手动验证导出 → 删条目 → 导入恢复**
- [ ] **Step 3: Commit** `git add src src-tauri && git commit -m "feat: 导出导入 JSON 备份"`

---

### Task 19: 双平台打包、安装说明与真机验收

**Files:**
- Create: `README.md`
- Modify: `src-tauri/tauri.conf.json`（bundle 配置、图标）、`package.json`

**Interfaces:**
- `tauri.conf.json` bundle：`active: true`、`targets: ["dmg", "nsis"]`、`icon` 列表、`macOS.signingIdentity: null`（不签名）、`macOS.minimumSystemVersion` 按 Tauri 默认；`identifier: com.todaywell.app`。构建命令 `npm run build`（在 macOS 出 dmg arm64；Windows 在 Windows 机器出 nsis x64）。
- README：功能简介、Mac 首次打开步骤（系统设置 → 隐私与安全性 → 仍要打开）、Windows 首次运行步骤（SmartScreen → 更多信息 → 仍要运行）、数据文件位置（`app_data_dir/todaywell.db`）、验收记录小节、后台常驻性能观察记录。

- [ ] **Step 1: 配置 bundle 与图标，`npm run build` 成功**
- [ ] **Step 2: 打 Mac 安装包并真机安装验证**：启动正常、增删改查、重启数据在、提醒/挂件可用；后台常驻空载观察活动监视器内存/CPU
- [ ] **Step 3: 打 Windows 安装包并在 Windows 上安装验证** 同上；按 README 首次信任运行成功
- [ ] **Step 4: 对照设计文档第 7 节手动验收清单逐项打勾写入 README**
- [ ] **Step 5: Commit** `git add README.md src-tauri/tauri.conf.json package.json && git commit -m "build: 双平台未签名安装包与安装说明"`

---

## Self-Review 记录

- **Spec coverage**：界面/月历→Task 7–8；节假日与周末/补班显示→Task 8；详情与表单→Task 9；逾期顺延/置灰/取消→Task 10；每日一句与完成反馈→Task 11；等级规则与经验服务→Task 12；等级界面/称号切换/额度展示→Task 13；到点提醒→Task 14；托盘/单实例→Task 15；自启→Task 16；挂件→Task 17；导出导入→Task 18；打包验收与低功耗观察→Task 19；数据模型与契约→Task 2–4。无缺口。
- **Placeholder scan**：无 TBD/TODO；提醒默认预填规则（完成日期当天 09:00）、逾期展示范围（仅今天面板与挂件）、汇总阈值（>1 条合并）、每周完成经验额度 15 次（周一起始自然周）、15 级封顶与称号解锁等级表（1,2,3,5,7,9,11,13,14,15）均已写死。
- **Type consistency**：`Entry`/`EntryInput`/`EntryPatch`/`ProfileState`/`Title` 在 Task 2/4/6/12/13/14/17/18 中字段名一致（snake_case）；Rust 仓储函数名（`list_month`、`list_by_date`、`list_overdue`、`claim_todo_xp`、`count_todo_xp_awarded_between`、`all_for_reminder`、`find_including_deleted`、`upsert_from_backup`）与使用处一致。

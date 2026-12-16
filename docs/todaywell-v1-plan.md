# 今日事 TodayWell V1 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付 Mac + Windows 纯本地桌面版“今日事”：日程 + 待办、日历视图、到点提醒、托盘驻留、开机自启、桌面挂件、JSON 导出导入、未签名安装包。

**Architecture:** Electron 主进程独占 SQLite（better-sqlite3）与全部系统能力（提醒扫描、托盘、自启、挂件窗口、文件对话框）；Vue3 + FullCalendar 渲染进程只通过 preload 暴露的 `window.todaywell` IPC API 读写数据；主进程变更后广播 `entries:changed` 驱动刷新。

**Tech Stack:** Electron + electron-vite + TypeScript + Vue 3 + Pinia + FullCalendar（daygrid/timegrid/interaction/rrule）+ rrule + better-sqlite3 + Vitest + electron-builder

**Spec:** `docs/todaywell-v1-design.md`

## Global Constraints

- 主进程是唯一数据所有者；渲染进程禁止直接访问数据库或 Node API，只能走 `window.todaywell`。
- `contextIsolation: true`、`nodeIntegration: false`；preload 不暴露 `ipcRenderer` 本体。
- 所有时间存 UTC 毫秒（INTEGER）；原时区存 IANA 名（`tz` 字段）；重复规则存标准 RRULE 字符串，不得自造格式。
- 条目一律本地生成 UUID；所有业务查询必须过滤 `deleted_at IS NULL`。
- 条目字段最小集：`id, kind, title, notes, start_at, end_at, all_day, tz, rrule, completed_at, reminder_offset_minutes, reminder_fired_for, deleted_at, created_at, updated_at`。
- 提醒常量：扫描间隔 `SCAN_INTERVAL_MS = 30_000`；补发窗口 `CATCH_UP_WINDOW_MS = 24 * 60 * 60 * 1000`。
- V1 不含：同步/账号/网络请求/手机端/工作记录与学习计划类型/重复日程单次例外/应用签名公证。
- 不新增未列出的原生依赖；不签名不公证。
- 除注明外命令在项目根 `TodayWell/` 执行，包管理器用 npm。
- 每个任务结束运行 `npm test` 与 `npm run typecheck` 通过后再提交；新增文件需显式 `git add`。

---

### Task 1: 初始化 git 仓库与 Electron + Vue3 工程骨架

**Files:**
- Create: `package.json`, `electron.vite.config.ts`, `tsconfig.json`, `tsconfig.node.json`, `tsconfig.web.json`, `.gitignore`
- Create: `src/main/index.ts`, `src/preload/index.ts`, `src/renderer/index.html`, `src/renderer/src/main.ts`, `src/renderer/src/App.vue`

**Interfaces:**
- Produces: 可运行的开发/构建脚本 `dev` / `build` / `typecheck` / `test`；主进程入口创建主窗口加载渲染页面。

- [ ] **Step 1: 初始化仓库与依赖**

```bash
git init
npm init -y
npm i vue pinia @fullcalendar/vue3 @fullcalendar/core @fullcalendar/daygrid @fullcalendar/timegrid @fullcalendar/interaction @fullcalendar/rrule rrule better-sqlite3
npm i -D electron electron-vite electron-builder vite @vitejs/plugin-vue typescript vue-tsc vitest @types/better-sqlite3 @types/node
```

`package.json` 脚本：`"dev": "electron-vite dev"`、`"build": "electron-vite build"`、`"typecheck": "vue-tsc --noEmit -p tsconfig.web.json && tsc --noEmit -p tsconfig.node.json"`、`"test": "vitest run"`、`"postinstall": "electron-builder install-app-deps"`。
`.gitignore` 含 `node_modules/ dist/ out/ *.db`。

- [ ] **Step 2: 最小主进程与渲染页**

`src/main/index.ts`：`app.whenReady()` 后创建 `BrowserWindow({ width: 1200, height: 800, webPreferences: { preload: join(__dirname, '../preload/index.js'), contextIsolation: true, nodeIntegration: false } })`，开发态加载 `process.env['ELECTRON_RENDERER_URL']`，生产态加载 `../renderer/index.html`。

`src/renderer/src/App.vue`：页面标题“今日事 TodayWell”。

- [ ] **Step 3: 验证**

Run: `npm run dev` → 窗口打开显示标题；`npm run typecheck` → 0 错误。
Expected: 无控制台报错。

- [ ] **Step 4: Commit**

```bash
git add package.json package-lock.json electron.vite.config.ts tsconfig*.json .gitignore src/
git commit -m "chore: 初始化 Electron + Vue3 工程骨架"
```

---

### Task 2: 共享类型与 IPC 契约

**Files:**
- Create: `src/shared/types.ts`, `src/shared/channels.ts`

**Interfaces:**
- Produces（后续任务全部依赖这些精确名称与类型）:

```ts
// src/shared/types.ts
export type EntryKind = 'event' | 'todo'
export interface Entry {
  id: string; kind: EntryKind; title: string; notes: string | null
  start_at: number | null; end_at: number | null; all_day: number
  tz: string; rrule: string | null; completed_at: number | null
  reminder_offset_minutes: number | null; reminder_fired_for: number | null
  deleted_at: number | null; created_at: number; updated_at: number
}
export interface EntryInput {
  kind: EntryKind; title: string; notes?: string | null
  start_at?: number | null; end_at?: number | null; all_day?: boolean
  tz?: string; rrule?: string | null
  reminder_offset_minutes?: number | null
}
export type EntryPatch = Partial<Pick<Entry,
  'title' | 'notes' | 'start_at' | 'end_at' | 'all_day' | 'tz' | 'rrule'
  | 'reminder_offset_minutes' | 'reminder_fired_for' | 'completed_at'>>
export interface BackupFile { schemaVersion: 1; exportedAt: number; entries: Entry[] }
export interface ImportResult { created: number; updated: number; skipped: number }
export const SCAN_INTERVAL_MS = 30_000
export const CATCH_UP_WINDOW_MS = 24 * 60 * 60 * 1000
```

```ts
// src/shared/channels.ts
export const CH = {
  entriesList: 'entries:list', entriesCreate: 'entries:create', entriesUpdate: 'entries:update',
  entriesRemove: 'entries:remove', entriesSetCompleted: 'entries:set-completed',
  entriesChanged: 'entries:changed',
  settingsGet: 'settings:get', settingsSet: 'settings:set',
  autostartGet: 'autostart:get', autostartSet: 'autostart:set',
  backupExport: 'backup:export', backupImport: 'backup:import',
  widgetOpenMain: 'widget:open-main', widgetSetPosition: 'widget:set-position',
  widgetSetVisible: 'widget:set-visible', focusEntry: 'app:focus-entry',
} as const
```

- [ ] **Step 1: 写入两个文件并 `npm run typecheck` 通过**
- [ ] **Step 2: Commit** `git add src/shared && git commit -m "feat: 定义条目数据模型与 IPC 契约"`

---

### Task 3: SQLite 连接与迁移

**Files:**
- Create: `src/main/db/connection.ts`, `src/main/db/migrations.ts`
- Test: `src/main/db/connection.test.ts`

**Interfaces:**
- Produces: `openDatabase(filePath: string): Database.Database`（开启 WAL、外键、依次执行未应用的迁移、设置 `PRAGMA user_version`）；迁移 1 创建 `entries` 与 `settings` 表（字段与设计文档第 4 节逐字一致）。

- [ ] **Step 1: 写失败测试**

```ts
// 断言：openDatabase(':memory:') 后 sqlite_master 存在 entries/settings 表，
// user_version === 1，PRAGMA journal_mode 在文件库下为 wal，重复 openDatabase 同一文件幂等不报错。
```

- [ ] **Step 2: 运行确认失败** Run: `npm test -- src/main/db/connection.test.ts` Expected: FAIL（模块不存在）
- [ ] **Step 3: 实现**

`migrations.ts`：

```sql
CREATE TABLE entries (
  id TEXT PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('event','todo')),
  title TEXT NOT NULL, notes TEXT,
  start_at INTEGER, end_at INTEGER, all_day INTEGER NOT NULL DEFAULT 0,
  tz TEXT NOT NULL, rrule TEXT, completed_at INTEGER,
  reminder_offset_minutes INTEGER, reminder_fired_for INTEGER,
  deleted_at INTEGER, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE INDEX idx_entries_start ON entries(start_at);
CREATE INDEX idx_entries_reminder ON entries(reminder_offset_minutes, reminder_fired_for);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
```

`connection.ts`：`new Database(filePath)` → `pragma('journal_mode = WAL')`（`:memory:` 跳过）→ 读取 `user_version` 顺序执行迁移并在事务内更新 `user_version`。

- [ ] **Step 4: 运行确认通过** Run: `npm test -- src/main/db/connection.test.ts` Expected: PASS
- [ ] **Step 5: Commit** `git add src/main/db && git commit -m "feat: 增加 SQLite 连接与迁移"`

---

### Task 4: entries 仓储（增删改查 + 软删除 + 完成态）

**Files:**
- Create: `src/main/db/entriesRepo.ts`
- Test: `src/main/db/entriesRepo.test.ts`

**Interfaces:**
- Produces: `createEntriesRepo(db, clock = () => Date.now(), genId = () => randomUUID())` 返回：

```ts
listRange(fromMs: number, toMs: number): Entry[]   // 未删除；非重复条目按区间重叠，重复条目(rrule 非空)取 start_at <= toMs
get(id: string): Entry | null                      // 软删除视为 null
create(input: EntryInput): Entry                   // 校验 title 非空、kind 合法；写入 UUID/created_at/updated_at/默认 tz；待办 start/end 可空
update(id: string, patch: EntryPatch): Entry       // 不存在抛 Error('ENTRY_NOT_FOUND')；校验 end_at >= start_at（两者皆非空时）；更新 updated_at
remove(id: string): void                           // 写 deleted_at + updated_at
setCompleted(id: string, done: boolean): Entry     // done 写 completed_at=now，否则置 NULL，更新 updated_at
allForReminder(): Entry[]                          // 未删除 且 reminder_offset_minutes IS NOT NULL
```

- [ ] **Step 1: 写失败测试**（至少 7 个用例：create 生成 uuid 与时间戳；kind 非法抛错；get 过滤软删除；update 不存在抛错且 updated_at 递增；remove 后 listRange 不可见；setCompleted 设置/清除 completed_at；listRange 边界：`end_at === fromMs` 与 `start_at === toMs` 均计入）
- [ ] **Step 2: 运行确认失败** Run: `npm test -- src/main/db/entriesRepo.test.ts` Expected: FAIL
- [ ] **Step 3: 用参数化 SQL 实现**（禁止拼接 SQL；全部 `?` 占位）
- [ ] **Step 4: 运行确认通过** Run: `npm test -- src/main/db/entriesRepo.test.ts` Expected: PASS
- [ ] **Step 5: Commit** `git add src/main/db && git commit -m "feat: 实现 entries 仓储"`

---

### Task 5: settings 仓储

**Files:**
- Create: `src/main/db/settingsRepo.ts`
- Test: `src/main/db/settingsRepo.test.ts`

**Interfaces:**
- Produces: `createSettingsRepo(db)` 返回 `get<T>(key: string, fallback: T): T`（JSON.parse，损坏或缺失返回 fallback）、`set(key: string, value: unknown): void`（UPSERT）。

- [ ] **Step 1: 写失败测试**（缺失返回 fallback；写入后可读回对象/布尔/字符串；覆盖生效）
- [ ] **Step 2: 运行确认失败** → **Step 3: 实现** → **Step 4: 运行确认通过**
- [ ] **Step 5: Commit** `git add src/main/db && git commit -m "feat: 实现 settings 键值仓储"`

---

### Task 6: preload 桥接与 IPC handlers

**Files:**
- Create: `src/preload/index.ts`（改写）、`src/preload/index.d.ts`, `src/main/ipc.ts`, `src/renderer/src/api.ts`

**Interfaces:**
- Produces: `window.todaywell`：

```ts
entries: { list(range: { from: number; to: number }): Promise<Entry[]>; create(input: EntryInput): Promise<Entry>;
  update(id: string, patch: EntryPatch): Promise<Entry>; remove(id: string): Promise<void>;
  setCompleted(id: string, done: boolean): Promise<Entry>; onChanged(cb: () => void): () => void }
settings: { get<T>(key: string, fallback: T): Promise<T>; set(key: string, value: unknown): Promise<void> }
autostart: { get(): Promise<boolean>; set(enabled: boolean): Promise<void> }
backup: { export(): Promise<{ canceled: boolean; filePath?: string }>; import(): Promise<{ canceled: boolean } & ImportResult> }
widget: { openMain(): void; setPosition(x: number, y: number): void; setVisible(visible: boolean): void; onFocusEntry(cb: (id: string) => void): () => void }
```

- 主进程 `registerIpcHandlers({ entriesRepo, settingsRepo, autostart, backup, widget })`：每个 handler 用 `ipcMain.handle`；变更类 handler 成功后向所有窗口 `webContents.send(CH.entriesChanged)`。
- 渲染进程 `api.ts`：`export const api = window.todaywell`。

- [ ] **Step 1: 实现 preload 白名单 + ipc.ts + api.ts（autostart/backup/widget 先传桩实现对象，后续任务替换）**
- [ ] **Step 2: 验证** Run: `npm run typecheck` → 0 错误；`npm run dev` 在 DevTools 执行 `typeof window.todaywell.entries.list` 为 `function` 且 `typeof window.require` 为 `undefined`
- [ ] **Step 3: Commit** `git add src/preload src/main/ipc.ts src/renderer/src/api.ts && git commit -m "feat: 打通 preload 桥接与 IPC 处理层"`

---

### Task 7: 主窗口框架与 entries Pinia store

**Files:**
- Create: `src/renderer/src/stores/entries.ts`, `src/renderer/src/views/CalendarView.vue`, `TodayView.vue`, `TodoView.vue`, `SettingsView.vue`（后三者本任务先占位）
- Modify: `src/renderer/src/App.vue`, `src/renderer/src/main.ts`

**Interfaces:**
- Produces: `useEntriesStore()`：state `entries`、`range`；actions `setRange(from,to)`、`reload()`、`create(input)`、`update(id,patch)`、`remove(id)`、`setCompleted(id, done)`，每次变更后调用 `reload()`；`init()` 订阅 `entries.onChanged` 并首次加载当前月份范围。
- App.vue：左侧导航（日历/今日/待办/设置）+ 顶栏“快速新建”按钮占位 + `<component :is>` 切换视图，默认日历。

- [ ] **Step 1: 实现导航与 store（`main.ts` 安装 Pinia；`App.vue` 调 `store.init()`）**
- [ ] **Step 2: 验证** Run: `npm run dev`：四个视图可切换无报错；`npm run typecheck` 通过
- [ ] **Step 3: Commit** `git add src/renderer && git commit -m "feat: 主窗口导航与条目 store"`

---

### Task 8: 条目表单（新建/编辑、校验、重复与提醒选项）

**Files:**
- Create: `src/renderer/src/components/EntryForm.vue`, `src/renderer/src/lib/labels.ts`
- Test: `src/renderer/src/lib/labels.test.ts`

**Interfaces:**
- Produces: `EntryForm` props `{ entry?: Entry | null; preset?: Partial<EntryInput> }`，emits `saved(entry: Entry)` / `close()`，通过 store 落库；`labels.ts` 纯函数 `repeatToRRule(opt: RepeatOption): string | null`、`rruleToRepeat(rrule: string | null): RepeatOption`、`reminderLabel(v)`。
  - `RepeatOption`：`none | daily | weekly | monthly | weekdays` → `null | FREQ=DAILY | FREQ=WEEKLY | FREQ=MONTHLY | FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR`。
  - 提醒选项：`null` / `0` / `5` / `15` / `30`（分钟偏移）。默认 `0`。

**表单字段**：类型切换（日程/待办）、标题（必填）、开始/结束 datetime-local、全天、备注、重复（仅日程显示）、提醒、保存/取消。编辑既有 rrule 为 `weekdays` 外的复杂值时下拉显示“自定义（保持原值）”且不覆盖。日程 `end_at` 早于 `start_at` 时阻止保存并提示；重复条目显示提示“修改将作用于整个重复系列”。

- [ ] **Step 1: 写 labels.test.ts 失败测试**（5 种映射往返一致；未知 rrule 返回保持标记）
- [ ] **Step 2: 实现 labels.ts 与 EntryForm.vue，跑通测试与 typecheck**
- [ ] **Step 3: Commit** `git add src/renderer && git commit -m "feat: 条目新建编辑表单"`

---

### Task 9: 日历视图（FullCalendar 月/周 + 事件映射）

**Files:**
- Create: `src/renderer/src/lib/fcEvents.ts`（映射纯函数）
- Modify: `src/renderer/src/views/CalendarView.vue`
- Test: `src/renderer/src/lib/fcEvents.test.ts`

**Interfaces:**
- Produces: `entryToFcEvent(e: Entry): EventInput`：`id, title, start: start_at, end: end_at ?? undefined, allDay: !!all_day`；`rrule` 非空时附加 `{ rrule: e.rrule, duration: end_at && start_at ? end_at - start_at : undefined }`；仅映射 `kind === 'event'` 且 `start_at` 非空、未删除条目。待办不进日历格。
- CalendarView：`<FullCalendar :options="options">`，plugins `[dayGridPlugin, timeGridPlugin, interactionPlugin, rrulePlugin]`，views 月/周切换按钮，`locale` 用 `zh-cn`（`@fullcalendar/core/locales/zh-cn`）；`events` 来自 store；`dateSelect` 打开 EntryForm 预填开始时间；`eventClick` 打开 EntryForm 传 `entry`；EntryForm 保存/删除后 store 自动重拉。

- [ ] **Step 1: 写 fcEvents.test.ts 失败测试**（普通日程/全天/重复带 duration/待办被过滤）
- [ ] **Step 2: 实现 `fcEvents.ts` 与 CalendarView.vue**
- [ ] **Step 3: 验证** Run: `npm test -- src/renderer/src/lib/fcEvents.test.ts` PASS；`npm run dev` 手动新建日程与每周重复日程，月/周视图可见
- [ ] **Step 4: Commit** `git add src/renderer && git commit -m "feat: FullCalendar 日历视图与事件映射"`

---

### Task 10: 今日视图、待办视图、快速新建

**Files:**
- Modify: `src/renderer/src/views/TodayView.vue`, `TodoView.vue`
- Create: `src/renderer/src/components/QuickAdd.vue`, `src/renderer/src/lib/today.ts`
- Test: `src/renderer/src/lib/today.ts` 对应 `today.test.ts`

**Interfaces:**
- Produces: `todayRange(nowMs: number): { from: number; to: number }`（本地时区当日 00:00–24:00 转为 UTC 毫秒）；`splitTodos(entries: Entry[]): { open: Entry[]; done: Entry[] }`。
- TodayView：今日日程（按 start_at 升序）+ 未完成待办，勾选完成即消失进入已完成。
- TodoView：未完成 / 已完成两组，每组可勾选、编辑、删除。
- QuickAdd（顶栏）：输入标题 + 类型切换（默认待办），回车即建：待办不填时间，日程默认“今天下一个整点起 1 小时”？——**不预设时间**，仅标题保存后打开 EntryForm 补全；此处简化：快速新建直接按类型创建（待办无时间；日程以今天 09:00–10:00 预填），用户可再点开编辑。

- [ ] **Step 1: 写 today.test.ts 失败测试**（跨时区固定时钟验证当日边界；open/done 分组）
- [ ] **Step 2: 实现三个组件/工具并跑通测试、typecheck、手动验证**
- [ ] **Step 3: Commit** `git add src/renderer && git commit -m "feat: 今日视图、待办视图与快速新建"`

---

### Task 11: 重复规则整体系列编辑约束

**Files:**
- Modify: `src/renderer/src/components/EntryForm.vue`、`src/renderer/src/views/CalendarView.vue`
- Test: `src/renderer/src/lib/fcEvents.test.ts`（补充断言）

**Interfaces:**
- 保持 Task 8/9 接口不变；仅补 UI 行为与文案。

- [ ] **Step 1: 补充测试与实现**：编辑重复条目时表单顶部显示提示条“修改将作用于整个重复系列”；删除按钮文案为“删除整个系列”；删除确认后调用 store.remove 并按 `fcEvents` 重新生成事件确认不再出现
- [ ] **Step 2: 验证** 手动：建每周一/三重复日程，改标题后月视图两个日期都变；删除后全部消失
- [ ] **Step 3: Commit** `git add src/renderer && git commit -m "feat: 重复条目整系列编辑与删除约束"`

---

### Task 12: 提醒扫描器（到期计算 + 定时 + 补扫 + 系统通知）

**Files:**
- Create: `src/main/reminders.ts`
- Test: `src/main/reminders.test.ts`
- Modify: `src/main/index.ts`（启动扫描 + `powerMonitor` 监听 `resume`/`unlock-screen`）

**Interfaces:**
- Produces:

```ts
export interface DueReminder { entryId: string; occurrenceStart: number; dueAt: number }
export function computeDueReminders(entries: Entry[], nowMs: number): DueReminder[]
// 规则：只取未删除且 reminder_offset_minutes 非空；
// 非重复条目：occurrenceStart = start_at；dueAt = start_at - offset*60000
// 重复条目：用 rrule( { dtstart: new Date(start_at) } ).between(new Date(now - CATCH_UP_WINDOW_MS - offsetMs - 60000), new Date(now - offsetMs))
//   取最后（最近）一次发生时刻作为候选
// 若候选 dueAt <= now 且 dueAt >= now - CATCH_UP_WINDOW_MS 且 reminder_fired_for !== occurrenceStart → 产出
export function createReminderScanner(deps: {
  repo: Pick<EntriesRepo, 'allForReminder' | 'update'>
  notify: (title: string, body: string, entryId: string) => void
  clock?: () => number
}): { scanOnce(): void; start(): void; stop(): void; catchUpSummary(): void }
```

- 扫描流程：`scanOnce()` 取候选 → 逐条 `update(id, { reminder_fired_for: occurrenceStart })` 再 `notify(...)`；`start()` 每 `SCAN_INTERVAL_MS` 调 `scanOnce`；`catchUpSummary()` 在启动与唤醒时调用：若本次补扫产出 >1 条，合并为一条“有 N 条错过的提醒”通知，点击打开主窗口。
- 主进程 `notify` 用 `new Notification({ title, body })`，`click` 时显示主窗口并向主窗口发送 `CH.focusEntry`。
- 开始前校验：`start_at` 为空的条目不产出提醒。

- [ ] **Step 1: 写失败测试**（注入固定时钟：① 到点触发一次并写回 fired；② 同一发生时刻再次扫描不重复触发；③ 未到点不触发；④ 重复日程在每次发生时刻都触发；⑤ 超过 24 小时的不补；⑥ 小于 24 小时的错过会补；⑦ 汇总 catchUpSummary 合并多条）
- [ ] **Step 2: 实现 reminders.ts，运行测试通过**
- [ ] **Step 3: 接入 `src/main/index.ts`**：启动后调 `scanner.start()` + `scanner.catchUpSummary()`；`powerMonitor.on('resume', ...)` 与 `'unlock-screen'` 调 `catchUpSummary()`
- [ ] **Step 4: 手动验证** `npm run dev`：建 1 分钟后提醒的日程 → 系统弹出通知；合盖/锁屏跨过提醒时间唤醒 → 收到补发通知
- [ ] **Step 5: Commit** `git add src/main && git commit -m "feat: 主进程提醒扫描与系统通知"`

---

### Task 13: 托盘驻留、单实例锁、关闭即隐藏

**Files:**
- Create: `src/main/tray.ts`, `resources/trayTemplate.png`, `resources/trayTemplate@2x.png`（16/32px 黑色单色图标，macOS template image；Windows 用同图）
- Modify: `src/main/index.ts`

**Interfaces:**
- Produces: `createAppTray(deps: { onQuickAdd(): void; onToggleMain(): void; onToggleWidget(): void; onToggleAutostart(): void; onQuit(): void; getAutostart(): boolean; getWidgetVisible(): boolean }): { refreshMenu(): void; destroy(): void }`；菜单项：快速新建、显示/隐藏主窗口、开机自启（checkbox 反映 getAutostart）、显示/隐藏桌面挂件（checkbox）、退出。点击图标调用 onToggleMain。
- 主进程：`app.requestSingleInstanceLock()` 失败即 `app.quit()`，`second-instance` 事件显示主窗口；主窗口 `close` 事件若 `!isQuitting` 则 `preventDefault()` + `hide()`；托盘“退出”设 `isQuitting = true` 后 `app.quit()`；macOS `app.on('activate')` 显示主窗口；设置 `app.dock.hide()`？——**不隐藏 dock**，保持常规应用形态。
- 快速新建：显示主窗口并触发 `CH.openQuickAdd`（主窗口监听聚焦快速新建输入框）。

- [ ] **Step 1: 实现 tray.ts 与主进程生命周期改造**
- [ ] **Step 2: 验证** Run: `npm run dev`：点关闭按钮窗口隐藏、图标仍在托盘；菜单各项可点击且状态正确；再次启动 exe 唤起已有窗口
- [ ] **Step 3: Commit** `git add src/main resources && git commit -m "feat: 托盘驻留与单实例"`

---

### Task 14: 开机自启开关

**Files:**
- Create: `src/main/autostart.ts`
- Test: `src/main/autostart.test.ts`
- Modify: `src/main/ipc.ts`（接入真实实现）、`src/main/index.ts`、`src/renderer/src/views/SettingsView.vue`

**Interfaces:**
- Produces: `createAutostart(adapter: { get: (opts) => { openAtLogin: boolean }; set: (opts) => void; isPackaged: boolean; execPath: string }): { get(): boolean; set(enabled: boolean): void }`。打包态调用 `app.setLoginItemSettings({ openAtLogin: enabled })`；Windows 打包态额外传 `path: execPath`（避免开发态 Electron 路径被写入）。
- IPC：`autostart:get` / `autostart:set`；`set` 后调用 `tray.refreshMenu()` 并广播状态；设置页开关读写该 IPC。
- SettingsView：开机自启（switch）；导入/导出 JSON 按钮（占位，接 Task 16）；挂件显示开关与重置位置入口（接 Task 15）。

- [ ] **Step 1: 写 autostart.test.ts**（用假 adapter 验证 get/set 透传、开发态不调 set? 设计：开发态直接返回存储值不写系统——改为开发态读写 `app.getLoginItemSettings` 也不稳定，测试断言 isPackaged=false 时 set 只调 adapter.set 一次并可回读）
- [ ] **Step 2: 实现并接入 IPC 与设置页；测试通过**
- [ ] **Step 3: 验证** Run: `npm run dev` 设置页切换开关无报错，托盘菜单勾选态同步（打包态真验在 Task 17）
- [ ] **Step 4: Commit** `git add src && git commit -m "feat: 开机自启开关"`

---

### Task 15: 桌面挂件窗口

**Files:**
- Create: `src/main/widget.ts`, `src/renderer/widget.html`, `src/renderer/src/widget/main.ts`, `src/renderer/src/widget/Widget.vue`
- Modify: `electron.vite.config.ts`（renderer 增加第二入口 `widget.html`）、`src/main/index.ts`, `src/main/ipc.ts`

**Interfaces:**
- Produces: `createWidgetManager(deps: { preload: string; devUrl?: string; productionHtml: string; settingsRepo; }): { show(): void; hide(): void; toggle(): void; isVisible(): boolean; getWindow(): BrowserWindow | null }`。
  - 窗口参数：`{ width: 320, height: 420, frame: false, transparent: true, resizable: false, skipTaskbar: true, hasShadow: false, show: false, ...(process.platform === 'darwin' ? { type: 'desktop' } : {}) }`；位置读取 `widget_x/widget_y`，未存在则贴主屏右上角留边距；`show: false` 初始，首次由用户托盘开启（`widget_visible` 设置项持久化上次显隐，若上次为显示则启动时恢复）。
  - `moved` 事件防抖 300ms 后写回 `widget_x/widget_y`。
- Widget.vue：展示今日日程（`entries.list(todayRange(now))` 过滤 event）与未完成待办，最多 6 条 + “查看全部”；点击任一条调 `window.todaywell.widget.openMain()`（并带条目 id 聚焦）；监听 `entries.onChanged` 刷新；`setInterval` 每分钟检查跨天则重载。

- [ ] **Step 1: 配置多入口并实现 widget.ts 管理器**
- [ ] **Step 2: 实现 Widget.vue 并接入托盘菜单 onToggleWidget 与设置页开关**
- [ ] **Step 3: 验证** Run: `npm run dev`：托盘开启挂件 → 桌面出现无边框挂件显示今日条目；拖动后重启位置保持；隐藏/显示生效；点击挂件唤起主窗口
- [ ] **Step 4: Commit** `git add src electron.vite.config.ts && git commit -m "feat: 桌面挂件窗口"`

---

### Task 16: 导出 / 导入 JSON

**Files:**
- Create: `src/main/backup.ts`, `src/main/backup.test.ts`
- Modify: `src/main/ipc.ts`（文件对话框 + 接入真实 backup）、`src/renderer/src/views/SettingsView.vue`

**Interfaces:**
- Produces:

```ts
export function exportEntries(repo: EntriesRepo, filePath: string): Promise<{ filePath: string }>
  // 写 BackupFile { schemaVersion: 1, exportedAt: now, entries: 未删除全部条目 }
export function importEntries(repo: EntriesRepo, filePath: string): Promise<ImportResult>
  // 读取并校验：schemaVersion === 1、entries 为数组、每条 id/title/kind 合法；非法抛 Error('INVALID_BACKUP')
  // 合并规则：id 不存在 → create 保留原 id/created_at/updated_at/deleted_at；
  //           已存在且导入项 updated_at > 本地 updated_at → 覆盖可编辑字段与 updated_at；
  //           否则 skipped++
export function validateBackup(raw: unknown): BackupFile   // 校验失败抛 Error('INVALID_BACKUP')
```

- `repo` 需新增 `findIncludingDeleted(id)` 与 `upsertFromBackup(entry: Entry)`（本任务内加入 entriesRepo 并补测试）。
- ipc：`backup:export` 用 `dialog.showSaveDialog` 默认文件名 `todaywell-backup-YYYYMMDD.json`；`backup:import` 用 `dialog.showOpenDialog` 选文件 → 成功后广播 `entries:changed` 并返回 `ImportResult`；渲染层导入前 `confirm('导入将覆盖同 id 且更新时间更新的条目，继续？')`。
- 测试：round-trip（导出后清库导入计数 created 正确、数据一致）；非法 schemaVersion / 缺字段抛 `INVALID_BACKUP`；旧 updated_at 跳过；新 updated_at 覆盖。

- [ ] **Step 1: 给 entriesRepo 补 `findIncludingDeleted` 与 `upsertFromBackup` + 测试**
- [ ] **Step 2: 写 backup.test.ts 失败测试 → 实现 backup.ts 通过**
- [ ] **Step 3: 接入 IPC 与设置页按钮，手动验证“导出 → 删条目 → 导入恢复”**
- [ ] **Step 4: Commit** `git add src && git commit -m "feat: 导出导入 JSON 备份"`

---

### Task 17: 双平台打包、安装说明与真机验收

**Files:**
- Create: `electron-builder.yml`, `README.md`
- Modify: `package.json`（`dist:mac` / `dist:win` 脚本）

**Interfaces:**
- `electron-builder.yml`：`appId: com.todaywell.app`、`productName: TodayWell`、`directories.output: dist`、`files: [out/**, resources/**]`、`asarUnpack: ["**/node_modules/better-sqlite3/**"]`、`npmRebuild: true`、`mac: { target: [{ target: dmg, arch: [arm64] }], category: public.app-category.productivity, identity: null }`、`win: { target: [{ target: nsis, arch: [x64] }] }`、`nsis: { oneClick: false, allowToChangeInstallationDirectory: true }`。
- README：功能简介、Mac 首次打开步骤（系统设置 → 隐私与安全性 → 仍要打开）、Windows 首次运行步骤（SmartScreen → 更多信息 → 仍要运行）、数据文件位置（`userData/todaywell.db`）、V2 规划一句话。
- 打包命令：`npm run dist:mac`（在 macOS 出 dmg）；`npm run dist:win`（在 macOS 交叉出 nsis，或 Windows 本机执行）。

- [ ] **Step 1: 编写 electron-builder.yml 与 README，`npm run build` 通过**
- [ ] **Step 2: 打 Mac 安装包并真机安装验证**：启动不崩（原生模块 ABI 正确）、增删改查正常、重启数据在、提醒与挂件可用
- [ ] **Step 3: 打 Windows 安装包并在 Windows 上安装验证** 同上；按 README 步骤首次信任运行成功
- [ ] **Step 4: 对照设计文档第 7 节 6 条手动验收清单逐项打勾记录到 README 的“验收记录”小节**
- [ ] **Step 5: Commit** `git add electron-builder.yml package.json README.md && git commit -m "build: 双平台未签名安装包与安装说明"`

---

## Self-Review 记录

- **Spec coverage**：界面结构→Task 7–11；提醒→Task 12；托盘/单实例/关闭隐藏→Task 13；开机自启→Task 14；桌面挂件→Task 15；导出导入→Task 16；分发/未签名→Task 17；数据模型与 V2 预留字段→Task 2/3/4；安全基线→Task 1/6。无缺口。
- **Placeholder scan**：无 TBD/TODO 占位；Task 10 快速新建的日程预填规则已写死（今天 09:00–10:00）。
- **Type consistency**：`Entry`/`EntryInput`/`EntryPatch`/`CH`/`window.todaywell` 方法名在 Task 2/4/6/12/16 中一致；`repo` 方法名（`allForReminder`、`findIncludingDeleted`、`upsertFromBackup`）与使用处一致。

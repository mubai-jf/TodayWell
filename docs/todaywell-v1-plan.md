# 今日事 TodayWell V1 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付 Mac + Windows 纯本地桌面版“今日事”：打开即月历，按天记录待办与备注，支持一次性到点提醒、逾期顺延、每日暖心话语、等级经验与称号、托盘驻留、开机自启、桌面挂件、JSON 导出导入与未签名安装包。

**Architecture:** Electron 主进程独占 SQLite（better-sqlite3）与全部系统能力（提醒扫描、托盘、自启、挂件窗口、文件对话框）；Vue3 + FullCalendar 月视图渲染进程只通过 preload 暴露的 `window.todaywell` IPC API 读写数据；主进程变更后广播 `entries:changed` 驱动主窗口与挂件刷新。

**Tech Stack:** Electron + electron-vite + TypeScript + Vue 3 + Pinia + FullCalendar（core/daygrid/interaction）+ better-sqlite3 + Vitest + electron-builder

**Spec:** `docs/todaywell-v1-design.md`

## Global Constraints

- 主进程是唯一数据所有者；渲染进程禁止直接访问数据库或 Node API，只能走 `window.todaywell`。
- `contextIsolation: true`、`nodeIntegration: false`；preload 不暴露 `ipcRenderer` 本体。
- `date` 存本地日历日字符串 `YYYY-MM-DD`；`time` 存 `HH:MM` 或 NULL；`reminder_at`/`done_at`/`created_at`/`updated_at` 存 UTC 毫秒。
- 条目一律本地生成 UUID；所有业务查询过滤 `deleted_at IS NULL`。
- 条目字段最小集：`id, kind, date, time, title, content, reminder_at, reminder_fired, done_at, deleted_at, created_at, updated_at`。
- 提醒常量：`SCAN_INTERVAL_MS = 30_000`；`CATCH_UP_WINDOW_MS = 24 * 60 * 60 * 1000`。
- 经验常量：`XP_TODO_DONE = 10`、`XP_DAILY_RECORD = 5`、`WEEKLY_TODO_XP_LIMIT = 15`；升级成本 `50 + (level - 1) * 30`；经验只加不扣；每条待办完成经验只发一次，每日记录经验每天只发一次；完成经验按本地时间自然周（周一起始）最多 15 条计经验，超出只完成不加经验。
- 等级与称号：封顶 15 级（`MAX_LEVEL = 15`），满级累计 3430 经验；称号 10 个：Lv.1 小芽芽、Lv.2 新芽、Lv.3 小树苗、Lv.5 向阳苗、Lv.7 小青藤、Lv.9 会开花、Lv.11 小果树、Lv.13 常青树、Lv.14 小太阳、Lv.15 今日之星。
- V1 不含：同步/账号/网络请求/手机端/日程时间段/重复规则/签名公证/搜索/标签/多主题。
- 不新增未列出的原生依赖；不签名不公证。
- 除注明外命令在项目根 `TodayWell/` 执行，包管理器 npm。仓库已初始化，远程 `origin = git@github.com:mubai-jf/TodayWell.git`，分支 `main`。
- 每个任务结束 `npm test` 与 `npm run typecheck` 通过后提交；新增文件显式 `git add`。

---

### Task 1: Electron + Vue3 工程骨架

**Files:**
- Create: `package.json`, `electron.vite.config.ts`, `tsconfig.json`, `tsconfig.node.json`, `tsconfig.web.json`, `.gitignore`
- Create: `src/main/index.ts`, `src/preload/index.ts`, `src/renderer/index.html`, `src/renderer/src/main.ts`, `src/renderer/src/App.vue`

**Interfaces:**
- Produces: `dev` / `build` / `typecheck` / `test` 脚本；主进程创建主窗口加载渲染页。

- [ ] **Step 1: 安装依赖**

```bash
npm init -y
npm i vue pinia @fullcalendar/vue3 @fullcalendar/core @fullcalendar/daygrid @fullcalendar/interaction better-sqlite3
npm i -D electron electron-vite electron-builder vite @vitejs/plugin-vue typescript vue-tsc vitest @types/better-sqlite3 @types/node
```

`package.json` 脚本：`dev: electron-vite dev`、`build: electron-vite build`、`typecheck: vue-tsc --noEmit -p tsconfig.web.json && tsc --noEmit -p tsconfig.node.json`、`test: vitest run`、`postinstall: electron-builder install-app-deps`。`.gitignore`：`node_modules/ dist/ out/ *.db`。

- [ ] **Step 2: 最小主进程与渲染页**：`src/main/index.ts` 在 `app.whenReady()` 创建 `BrowserWindow({ width: 1200, height: 800, webPreferences: { preload: join(__dirname, '../preload/index.js'), contextIsolation: true, nodeIntegration: false } })`，开发态加载 `process.env['ELECTRON_RENDERER_URL']`，生产态加载 `../renderer/index.html`；`App.vue` 显示“今日事 TodayWell”。
- [ ] **Step 3: 验证** `npm run dev` 窗口打开无报错；`npm run build` 成功
- [ ] **Step 4: Commit** `git add package.json package-lock.json electron.vite.config.ts tsconfig*.json .gitignore src && git commit -m "chore: 初始化 Electron + Vue3 工程骨架"`

---

### Task 2: 共享类型与 IPC 契约

**Files:**
- Create: `src/shared/types.ts`, `src/shared/channels.ts`

**Interfaces:**
- Produces:

```ts
// src/shared/types.ts
export type EntryKind = 'todo' | 'note'
export interface Entry {
  id: string; kind: EntryKind; date: string; time: string | null
  title: string; content: string
  reminder_at: number | null; reminder_fired: number
  done_at: number | null; deleted_at: number | null
  created_at: number; updated_at: number
}
export interface EntryInput {
  kind: EntryKind; date: string; time?: string | null
  title?: string; content?: string; reminder_at?: number | null
}
export type EntryPatch = Partial<Pick<Entry,
  'date' | 'time' | 'title' | 'content' | 'reminder_at' | 'done_at'>>
export interface BackupFile { schemaVersion: 1; exportedAt: number; entries: Entry[] }
export interface ImportResult { created: number; updated: number; skipped: number }
export const SCAN_INTERVAL_MS = 30_000
export const CATCH_UP_WINDOW_MS = 24 * 60 * 60 * 1000
export interface Title { id: string; name: string; minLevel: number }
export interface ProfileState {
  xp: number; level: number; nextLevelXp: number
  currentTitleId: string; unlockedTitleIds: string[]
  weeklyDoneCount: number; weeklyLimit: number
}
```

```ts
// src/shared/channels.ts
export const CH = {
  entriesMonth: 'entries:month', entriesDate: 'entries:date', entriesOverdue: 'entries:overdue',
  entriesCreate: 'entries:create', entriesUpdate: 'entries:update', entriesRemove: 'entries:remove',
  entriesSetDone: 'entries:set-done', entriesChanged: 'entries:changed',
  settingsGet: 'settings:get', settingsSet: 'settings:set',
  autostartGet: 'autostart:get', autostartSet: 'autostart:set',
  backupExport: 'backup:export', backupImport: 'backup:import',
  profileGet: 'profile:get', profileSetTitle: 'profile:set-title',
  profileChanged: 'profile:changed', profileLevelUp: 'profile:level-up',
  widgetOpenMain: 'widget:open-main', focusEntry: 'app:focus-entry',
} as const
```

- [ ] **Step 1: 写入两文件，`npm run typecheck` 通过**
- [ ] **Step 2: Commit** `git add src/shared && git commit -m "feat: 定义待办/备注数据模型与 IPC 契约"`

---

### Task 3: SQLite 连接与迁移

**Files:**
- Create: `src/main/db/connection.ts`, `src/main/db/migrations.ts`
- Test: `src/main/db/connection.test.ts`

**Interfaces:**
- Produces: `openDatabase(filePath: string): Database.Database`（WAL、依次执行未应用迁移、`PRAGMA user_version = 1`）；迁移 1 建表：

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
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
```

- [ ] **Step 1: 写失败测试**：`:memory:` 打开后 entries/settings 表存在、`user_version === 1`；同一文件重复打开幂等
- [ ] **Step 2: 运行确认失败** `npm test -- src/main/db/connection.test.ts` Expected: FAIL
- [ ] **Step 3: 实现 connection.ts / migrations.ts**
- [ ] **Step 4: 运行确认通过** Expected: PASS
- [ ] **Step 5: Commit** `git add src/main/db && git commit -m "feat: 增加 SQLite 连接与迁移"`

---

### Task 4: entries 仓储

**Files:**
- Create: `src/main/db/entriesRepo.ts`
- Test: `src/main/db/entriesRepo.test.ts`

**Interfaces:**
- Produces: `createEntriesRepo(db, clock = () => Date.now(), genId = () => randomUUID())` 返回：

```ts
listMonth(year: number, month: number): Entry[]          // month 1-12；未删除、date 在当月；ORDER BY date, time
listByDate(date: string): Entry[]                        // 未删除且 date = 参数；ORDER BY kind, time, created_at
listOverdue(today: string): Entry[]                      // 未删除、kind='todo'、done_at IS NULL、date < today；ORDER BY date
get(id: string): Entry | null                            // 软删除视为 null
create(input: EntryInput): Entry                         // 校验见下；写 UUID/created_at/updated_at/deleted_at=null/done_at=null/reminder_fired=0/xp_awarded_at=null
update(id: string, patch: EntryPatch): Entry             // 不存在抛 Error('ENTRY_NOT_FOUND')；校验规则同 create；更新 updated_at
remove(id: string): void                                 // 写 deleted_at + updated_at
setDone(id: string, done: boolean): Entry                // true 写 done_at=now，false 置 NULL；仅 kind='todo' 允许，否则抛 Error('NOT_A_TODO')
claimTodoXp(id: string, awardedAt: number): boolean       // 原子发放：UPDATE entries SET xp_awarded_at=? WHERE id=? AND kind='todo' AND xp_awarded_at IS NULL；changes>0 返回 true（不校验周额度，额度由 profile 服务判）
countTodoXpAwardedBetween(fromMs: number, toMs: number): number  // kind='todo' 且 xp_awarded_at ∈ [fromMs, toMs) 的条数（含已软删除条目）
allForReminder(): Entry[]                                // 未删除、kind='todo'、done_at IS NULL、reminder_at 非空、reminder_fired=0
findIncludingDeleted(id: string): Entry | null
upsertFromBackup(e: Entry): 'created' | 'updated' | 'skipped'  // 不存在则按原样写入；存在且 e.updated_at > 本地 updated_at 则覆盖可编辑字段与 updated_at；否则 skipped
```

校验规则：`todo` 必须 `title.trim()` 非空；`note` 必须 `content.trim()` 非空；`date` 必须匹配 `/^\d{4}-\d{2}-\d{2}$/` 且合法日期；`time` 为 NULL 或 `/^\d{2}:\d{2}$/`；`note` 的 `time` 强制 NULL。

- [ ] **Step 1: 写失败测试**（todo 缺 title 抛错/note 缺 content 抛错/非法 date 抛错；create 生成 uuid 与时间戳且 xp_awarded_at=null；listMonth 按月份边界过滤且含软删除过滤；listByDate 排序；listOverdue 只取未完成待办且 date < today；setDone true/false 与 note 抛 NOT_A_TODO；claimTodoXp 首次 true 二次 false；countTodoXpAwardedBetween 含左不含右边界；update 不存在抛错且 updated_at 递增；remove 后不可见；upsertFromBackup 三分支）
- [ ] **Step 2: 运行确认失败** → **Step 3: 参数化 SQL 实现**（禁止拼接 SQL） → **Step 4: 运行确认通过**
- [ ] **Step 5: Commit** `git add src/main/db && git commit -m "feat: 实现 entries 仓储"`

---

### Task 5: settings 仓储

**Files:**
- Create: `src/main/db/settingsRepo.ts`
- Test: `src/main/db/settingsRepo.test.ts`

**Interfaces:**
- Produces: `createSettingsRepo(db)` → `get<T>(key: string, fallback: T): T`、`set(key: string, value: unknown): void`（UPSERT + JSON）。

- [ ] **Step 1: 失败测试**（缺失返回 fallback；对象/布尔可往返；覆盖生效） → **Step 2: 实现** → **Step 3: 通过**
- [ ] **Step 4: Commit** `git add src/main/db && git commit -m "feat: 实现 settings 键值仓储"`

---

### Task 6: preload 桥接与 IPC handlers

**Files:**
- Create: `src/preload/index.ts`（改写）、`src/preload/index.d.ts`、`src/main/ipc.ts`、`src/renderer/src/api.ts`

**Interfaces:**
- Produces `window.todaywell`：

```ts
entries: {
  listMonth(year: number, month: number): Promise<Entry[]>
  listByDate(date: string): Promise<Entry[]>
  listOverdue(today: string): Promise<Entry[]>
  create(input: EntryInput): Promise<Entry>
  update(id: string, patch: EntryPatch): Promise<Entry>
  remove(id: string): Promise<void>
  setDone(id: string, done: boolean): Promise<Entry>
  onChanged(cb: () => void): () => void
}
settings: { get<T>(key: string, fallback: T): Promise<T>; set(key: string, value: unknown): Promise<void> }
autostart: { get(): Promise<boolean>; set(enabled: boolean): Promise<void> }
backup: { export(): Promise<{ canceled: boolean; filePath?: string }>; import(): Promise<{ canceled: boolean } & ImportResult> }
widget: { openMain(entryId?: string): void }
```

- `registerIpcHandlers({ entriesRepo, settingsRepo, autostart, backup, widget })`：变更类 handler 成功后向所有窗口发送 `CH.entriesChanged`。
- `api.ts`：`export const api = window.todaywell`。

- [ ] **Step 1: 实现 preload 白名单 + ipc.ts + api.ts（autostart/backup/widget 先传桩）**
- [ ] **Step 2: 验证** `npm run typecheck`；`npm run dev` 在 DevTools 验证 `typeof window.todaywell.entries.listMonth === 'function'` 且 `typeof window.require === 'undefined'`
- [ ] **Step 3: Commit** `git add src/preload src/main/ipc.ts src/renderer/src/api.ts && git commit -m "feat: 打通 preload 桥接与 IPC 处理层"`

---

### Task 7: 应用外壳、主题样式与 entries store

**Files:**
- Create: `src/renderer/src/styles/theme.css`, `src/renderer/src/stores/entries.ts`
- Modify: `src/renderer/src/main.ts`, `src/renderer/src/App.vue`

**Interfaces:**
- Produces: `useEntriesStore()` state `viewYear, viewMonth, selectedDate, monthEntries, dayEntries, overdueTodos`；actions `selectDate(date)`（加载当天 + 若为今天加载逾期）、`prevMonth()` / `nextMonth()` / `goToday()`、`reload()`、`create(input)` / `update(id,patch)` / `remove(id)` / `setDone(id, done)`（变更后 `reload()`）；`init()` 订阅 `entries.onChanged` 并以今天初始化。日期工具 `todayStr(): string`（本地 `YYYY-MM-DD`）。
- `theme.css`：奶油浅底、柔光点缀色、圆角卡片的 CSS 变量与基础类。

- [ ] **Step 1: 安装 Pinia、实现 store 与基础样式、App.vue 占位结构（顶栏 + 月历区 + 详情区 + 底部语句区）**
- [ ] **Step 2: 验证** `npm run dev` 无报错；`npm run typecheck` 通过
- [ ] **Step 3: Commit** `git add src/renderer && git commit -m "feat: 应用外壳、清新主题与条目 store"`

---

### Task 8: 月历视图（年月切换、日期格提示、点选日期）

**Files:**
- Create: `src/renderer/src/views/CalendarView.vue`, `src/renderer/src/lib/calendar.ts`
- Test: `src/renderer/src/lib/calendar.test.ts`

**Interfaces:**
- Produces `calendar.ts` 纯函数：`monthGrid(year, month): string[][]`（按周一起始的日期字符串矩阵，补齐前后月）；`countByDate(entries: Entry[]): Record<string, number>`；`toFcEvents(entries, selectedDate, today): EventInput[]`（无时间的日期事件，`allDay: true`，按日期聚合）。
- CalendarView：FullCalendar `dayGridPlugin`（仅月视图，隐藏其默认 header），`dayCellContent` 渲染日期数字 +（有待办/备注时）小圆点或数字（数量 > 0 显示圆点，其中未完成待办数优先显示为数字）；`dateClick` → `store.selectDate(dateStr)`；今天与选中日样式高亮；顶栏「‹ / 年月标题 / › / 回到今天」。

- [ ] **Step 1: 写 calendar.test.ts 失败测试**（月矩阵首周一、跨月补齐、2 月闰年；countByDate 聚合；toFcEvents 映射）
- [ ] **Step 2: 实现 calendar.ts 与 CalendarView.vue**
- [ ] **Step 3: 验证** `npm test -- src/renderer/src/lib/calendar.test.ts` PASS；`npm run dev` 年月切换、回到今天、点选日期正常
- [ ] **Step 4: Commit** `git add src/renderer && git commit -m "feat: 月历视图与年月切换"`

---

### Task 9: 当日详情面板与待办/备注表单

**Files:**
- Create: `src/renderer/src/views/DayPanel.vue`, `src/renderer/src/components/TodoForm.vue`, `src/renderer/src/components/NoteForm.vue`

**Interfaces:**
- Produces：`DayPanel` 展示选中日期标题、备注列表、待办列表、逾期分组（仅今天）、“＋ 待办”“＋ 备注”按钮；`TodoForm` props `{ entry?: Entry | null; date: string }` 字段：标题（必填）、完成日期（`<input type="date">`，默认 `date`）、完成时刻（`<input type="time">` 可空）、到点提醒开关 + 日期时刻输入（默认预填完成日期当天 09:00，转 UTC 毫秒存 `reminder_at`）；`NoteForm` props `{ entry?: Entry | null; date: string }` 字段：多行 `<textarea>`（必填，保留换行）。保存/删除走 store，成功后关闭表单。

- [ ] **Step 1: 实现三个组件并接入 DayPanel（点击条目进入编辑、删除带确认）**
- [ ] **Step 2: 验证** 手动：建待办（含时刻与提醒）、建多行备注、编辑、删除；`npm run typecheck` 通过
- [ ] **Step 3: Commit** `git add src/renderer && git commit -m "feat: 当日详情面板与待办/备注表单"`

---

### Task 10: 待办顺延、置灰与取消

**Files:**
- Create: `src/renderer/src/lib/todos.ts`
- Modify: `src/renderer/src/views/DayPanel.vue`
- Test: `src/renderer/src/lib/todos.ts` 对应 `todos.test.ts`

**Interfaces:**
- Produces `todos.ts` 纯函数：`overdueSourceLabel(dueDate: string, today: string): string`（同一自然周内显示“周X到期”，跨周显示“M月D日到期”）；`pendingOverdue(overdue: Entry[], today: string): Entry[]`；`isDone(e: Entry): boolean`。
- DayPanel 行为：`dayEntries` 中已完成的待办加置灰样式并可点击取消勾选（`setDone(id,false)`）；今天的详情面板在逾期分组展示 `overdueTodos`，每条带来源标签并能直接勾选完成；完成/取消后跨日期状态一致（列表重拉后原日期同样置灰或恢复）。

- [ ] **Step 1: 写 todos.test.ts 失败测试**（同周/跨周标签；isDone；pendingOverdue 过滤）
- [ ] **Step 2: 实现并接入 DayPanel；测试通过**
- [ ] **Step 3: 验证** 手动：把一天待办改到过去日期 → 今天的逾期区出现且带标签 → 勾选 → 原日期也置灰、取消勾选恢复
- [ ] **Step 4: Commit** `git add src/renderer && git commit -m "feat: 逾期待办顺延与完成态联动"`

---

### Task 11: 每日一句与完成反馈

**Files:**
- Create: `src/renderer/src/lib/quotes.ts`, `src/renderer/src/lib/quotes.test.ts`
- Modify: `src/renderer/src/App.vue`（底部每日一句区）、`src/renderer/src/views/DayPanel.vue`（完成勾选触发飘字）

**Interfaces:**
- Produces：`DAILY_QUOTES: string[]`（≥30 条温暖短句）、`ENCOURAGE_QUOTES: string[]`（≥20 条完成鼓励）、`dailyQuote(dateStr: string): string`（按日期字符串确定性选取，同日不变、跨日变化）、`randomEncourage(rand?: () => number): string`。
- App.vue 底部固定显示 `dailyQuote(todayStr())`，跨天定时（每分钟检查日期变化）刷新；勾选完成待办时在操作位置附近浮出 `randomEncourage()`，约 2.5 秒后淡出。

- [ ] **Step 1: 写 quotes.test.ts 失败测试**（同日稳定、相邻日不总相同、池子非空、randomEncourage 在池内）
- [ ] **Step 2: 实现并接入，测试通过**
- [ ] **Step 3: Commit** `git add src/renderer && git commit -m "feat: 每日暖心句与完成鼓励反馈"`

---

### Task 12: 等级与经验规则（纯函数 + 主进程服务）

**Files:**
- Create: `src/shared/levels.ts`, `src/shared/levels.test.ts`, `src/main/profile.ts`, `src/main/profile.test.ts`
- Modify: `src/main/ipc.ts`, `src/main/index.ts`, `src/preload/index.ts`, `src/preload/index.d.ts`, `src/renderer/src/api.ts`

**Interfaces:**
- Produces `src/shared/levels.ts`:

```ts
export const XP_TODO_DONE = 10
export const XP_DAILY_RECORD = 5
export const WEEKLY_TODO_XP_LIMIT = 15
export const MAX_LEVEL = 15                            // 满级累计 3430 经验
export interface Title { id: string; name: string; minLevel: number }
export const TITLES: Title[]   // 10 个：Lv.1 小芽芽、2 新芽、3 小树苗、5 向阳苗、7 小青藤、9 会开花、11 小果树、13 常青树、14 小太阳、15 今日之星
                               // id 用英文 slug：sprout / new-leaf / sapling / sunny-seedling / vine / bloom / fruit-tree / evergreen / little-sun / star-of-today
export function levelStartXp(level: number): number    // Lv.1 = 0；升到 L+1 成本 50 + (L-1)*30；levelStartXp(L) = Σ_{k=1}^{L-1}(50+(k-1)*30)；levelStartXp(15) = 3430
export function levelForXp(xp: number): number         // 满足 levelStartXp(L) <= xp 的最大 L，范围 1..MAX_LEVEL（满级后封顶 15）
export function nextLevelXp(xp: number): number        // 未满级：levelStartXp(level + 1)；满级：levelStartXp(MAX_LEVEL)
export function titlesForLevel(level: number): Title[] // TITLES.filter(t => t.minLevel <= level)
export function weekRange(nowMs: number): { from: number; to: number }  // 本地时间本周一 00:00 ~ 下周一 00:00 的 UTC 毫秒
```

- Produces `src/main/profile.ts`:

```ts
export function createProfileService(deps: {
  settingsRepo: SettingsRepo
  entriesRepo: Pick<EntriesRepo, 'claimTodoXp' | 'countTodoXpAwardedBetween'>
  clock?: () => number
  todayStr?: () => string     // 本地 YYYY-MM-DD，默认用 new Date() 计算
}): {
  getState(): ProfileState    // 读 settings.xp(默认0) + selected_title（缺失或未解锁时取最高已解锁标题 id）；weeklyDoneCount = countTodoXpAwardedBetween(weekRange(clock()))
  selectTitle(titleId: string): ProfileState           // 未解锁或不存在抛 Error('TITLE_LOCKED')；写 settings.selected_title
  onRecordCreated(): { state: ProfileState; leveledUp: boolean }   // today 已被记录过(last_record_bonus_date===today) 则不加；否则 xp += XP_DAILY_RECORD 并写 last_record_bonus_date
  onTodoDone(id: string): { state: ProfileState; leveledUp: boolean; quotaExceeded: boolean }
}
```

- `onTodoDone` 流程：取 `now = clock()` 与 `weekRange(now)` → 若 `countTodoXpAwardedBetween(from, to) >= WEEKLY_TODO_XP_LIMIT` 直接返回 `quotaExceeded: true`（不写 `xp_awarded_at`、不加经验）→ 否则 `claimTodoXp(id, now)` 为 true 才 `xp += XP_TODO_DONE`；`leveledUp = levelForXp(xpAfter) > levelForXp(xpBefore)`。
- IPC 接入：`entries:create` 成功后调 `profile.onRecordCreated()`；`entries:set-done` 且 `done === true` 成功后调 `profile.onTodoDone(id)`；XP 变化广播 `CH.profileChanged`（携带最新 ProfileState）；`leveledUp` 时再广播 `CH.profileLevelUp`（携带 `{ level, newTitles: Title[] }`）；新增 handler `profile:get` / `profile:set-title`（成功后广播 `profileChanged`）。
- preload/`api.ts` 补充 `profile: { get(): Promise<ProfileState>; setTitle(id: string): Promise<ProfileState>; onChanged(cb: (s: ProfileState) => void): () => void; onLevelUp(cb: (p: { level: number; newTitles: Title[] }) => void): () => void }`。

**Tests:**
- `levels.test.ts`：`levelForXp(0) === 1`；`levelForXp(levelStartXp(2) - 1) === 1` 且 `levelForXp(levelStartXp(2)) === 2`；3 级边界同理；`levelStartXp(15) === 3430`；`levelForXp(3429) === 14`、`levelForXp(3430) === 15`、`levelForXp(99999) === 15`；`nextLevelXp(3430) === 3430` 且未满级时单调递增；`TITLES.length === 10` 且 `TITLES.map(t => t.minLevel)` 为 `[1,2,3,5,7,9,11,13,14,15]`；`titlesForLevel` 随等级增长且 Lv.15 时返回全部 10 个；`weekRange`：用本地时间构造周三 `new Date(2026, 11, 16, 10, 0)`，断言 from 为 2026-12-14 00:00 本地、to 为 2026-12-21 00:00 本地，且周日 23:59 仍属当周。
- `profile.test.ts`（内存 SQLite + 注入 clock/today 假值）：完成待办 +10 且同一条二次调用不再加；取消后再勾不重复加；同一天创建两条记录只 +5 一次，第二天再创建再 +5；本周第 15 条仍 +10，第 16 条返回 `quotaExceeded: true` 且 xp 不变、`xp_awarded_at` 仍为 NULL；把注入时钟推到下周一后额度重置可再拿；跨过阈值时 `leveledUp === true` 且 `profileLevelUp` 含新解锁称号；`selectTitle` 选未解锁抛 `TITLE_LOCKED`、选已解锁成功并持久化。

- [ ] **Step 1: 写 levels.test.ts / profile.test.ts 失败测试，运行确认失败**
- [ ] **Step 2: 实现 levels.ts / profile.ts，运行测试通过**
- [ ] **Step 3: 接入 ipc.ts / preload / api.ts，`npm run typecheck` 通过**
- [ ] **Step 4: Commit** `git add src && git commit -m "feat: 等级经验规则与称号服务"`

---

### Task 13: 等级徽章、称号面板与升级祝贺

**Files:**
- Create: `src/renderer/src/components/LevelBadge.vue`, `src/renderer/src/components/TitlePanel.vue`, `src/renderer/src/stores/profile.ts`
- Modify: `src/renderer/src/App.vue`, `src/renderer/src/styles/theme.css`

**Interfaces:**
- Produces：`useProfileStore()` state `profile: ProfileState | null`、`levelUpToast: { level: number; newTitles: Title[] } | null`；actions `init()`（读 `profile.get()` 并订阅 `onChanged` / `onLevelUp`）、`selectTitle(id)`（调 `api.profile.setTitle(id)`）、`dismissLevelUp()`。
- `LevelBadge.vue`：顶栏显示 `Lv.{level}` + 当前称号名 + 细进度条（未满级 `ratio = (xp - levelStartXp(level)) / (nextLevelXp(xp) - levelStartXp(level))`；满级 `ratio = 1` 且显示“已满级”）；点击 emit `open-panel`。
- `TitlePanel.vue`：弹出面板列出全部 TITLES（已解锁可点击切换、未解锁置灰显示所需等级），当前称号有选中标记；顶部显示“本周完成经验 {weeklyDoneCount}/{weeklyLimit}”，满额时提示“本周经验额度已用完，下周继续”；关闭按钮。
- 升级祝贺：收到 `onLevelUp` 时在屏幕中上方弹出圆角提示卡（“升到 Lv.{level} 啦！” + 新解锁称号名 + 暖心一句），约 3 秒自动消失；样式沿用清新主题。

- [ ] **Step 1: 实现 profile store 与 LevelBadge / TitlePanel，接入 App.vue 顶栏**
- [ ] **Step 2: 实现升级祝贺弹层，`npm run typecheck` 通过**
- [ ] **Step 3: 验证** 手动：完成待办看到经验增长与进度条变化、额度计数 x/15；跨阈值弹出祝贺与新称号；打开称号面板切换已解锁称呼并重启保持；超过 15 条后完成不加经验但能正常置灰
- [ ] **Step 4: Commit** `git add src/renderer && git commit -m "feat: 等级徽章、称号面板与升级祝贺"`

---

### Task 14: 提醒扫描器（到点弹系统通知）

**Files:**
- Create: `src/main/reminders.ts`, `src/main/reminders.test.ts`
- Modify: `src/main/index.ts`

**Interfaces:**
- Produces：

```ts
export function computeDueReminders(entries: Entry[], nowMs: number): Entry[]
// 已完成(done_at非空)、未设 reminder_at、reminder_fired=1 跳过；
// reminder_at <= now 且 reminder_at >= now - CATCH_UP_WINDOW_MS 的产出
export function createReminderScanner(deps: {
  repo: Pick<EntriesRepo, 'allForReminder' | 'update'>
  notify: (title: string, body: string, entryId: string, date: string) => void
  clock?: () => number
}): { scanOnce(): void; start(): void; stop(): void; catchUpSummary(): void }
```

- `scanOnce()`：取 `allForReminder()` → `computeDueReminders` → 先 `update(id, { reminder_fired: 1 })` 再 `notify('今日事提醒', title, id, date)`；`start()` 每 `SCAN_INTERVAL_MS` 调一次；`catchUpSummary()` 用于启动与唤醒：聚合补扫到的多条，>1 条时合并为一条“有 N 条错过的提醒”通知。
- 主进程 `notify`：`new Notification({ title, body })`，`click` 时显示主窗口并发送 `CH.focusEntry`；`powerMonitor.on('resume' | 'unlock-screen')` 调 `catchUpSummary()`。

- [ ] **Step 1: 写失败测试**（注入固定时钟：到点触发一次并写回 fired；二次扫描不重复；未到点不触发；已完成不触发；24 小时内补发、超过不补；多条合并汇总）
- [ ] **Step 2: 实现 reminders.ts，测试通过**
- [ ] **Step 3: 接入 `src/main/index.ts`（启动扫描 + 事件监听）**
- [ ] **Step 4: 验证** `npm run dev`：建 1 分钟后提醒的待办 → 到点系统通知；点击通知唤起主窗口
- [ ] **Step 5: Commit** `git add src/main && git commit -m "feat: 待办到点提醒扫描与系统通知"`

---

### Task 15: 托盘驻留、单实例锁、关闭即隐藏

**Files:**
- Create: `src/main/tray.ts`, `resources/trayTemplate.png`, `resources/trayTemplate@2x.png`（16/32px 单色图标）
- Modify: `src/main/index.ts`

**Interfaces:**
- Produces：`createAppTray(deps: { onQuickAdd(): void; onToggleMain(): void; onToggleWidget(): void; onToggleAutostart(): void; onQuit(): void; getAutostart(): boolean; getWidgetVisible(): boolean }): { refreshMenu(): void; destroy(): void }`。菜单：快速新建、显示/隐藏主窗口、显示/隐藏桌面挂件（checkbox）、开机自启（checkbox）、退出。点击图标调 `onToggleMain`。
- 主进程：`app.requestSingleInstanceLock()` 失败即退出，`second-instance` 显示主窗口；主窗口 `close` 且 `!isQuitting` → `preventDefault()` + `hide()`；托盘退出设 `isQuitting = true` 后 `app.quit()`；`activate` 事件显示主窗口。
- 快速新建：显示主窗口并向渲染进程发 `CH.focusEntry`（空 id，渲染层聚焦今天/打开新建待办表单）。

- [ ] **Step 1: 实现 tray.ts 与主进程生命周期改造**
- [ ] **Step 2: 验证** `npm run dev`：关闭主窗隐藏、托盘仍在；菜单各项正常；二次启动唤起已有窗口
- [ ] **Step 3: Commit** `git add src/main resources && git commit -m "feat: 托盘驻留与单实例"`

---

### Task 16: 开机自启开关

**Files:**
- Create: `src/main/autostart.ts`, `src/main/autostart.test.ts`
- Modify: `src/main/ipc.ts`, `src/main/index.ts`, `src/renderer/src/App.vue`（设置弹层）

**Interfaces:**
- Produces：`createAutostart(adapter: { get(): { openAtLogin: boolean }; set(opts: { openAtLogin: boolean; path?: string }): void; isPackaged: boolean; execPath: string }): { get(): boolean; set(enabled: boolean): void }`；打包态调用 `app.setLoginItemSettings({ openAtLogin: enabled })`（Windows 打包态附 `path: execPath`）。
- IPC `autostart:get/set` 接入真实实现；`set` 后刷新托盘菜单；设置弹层（齿轮打开）含：开机自启开关、挂件显示开关、导出 JSON、导入 JSON。

- [ ] **Step 1: 写 autostart.test.ts**（fake adapter 验证 get/set 透传与回读）
- [ ] **Step 2: 实现并接入 IPC、设置弹层**
- [ ] **Step 3: 验证** `npm run dev` 切换开关无报错，托盘勾选态同步
- [ ] **Step 4: Commit** `git add src && git commit -m "feat: 开机自启开关与设置弹层"`

---

### Task 17: 桌面挂件窗口

**Files:**
- Create: `src/main/widget.ts`, `src/renderer/widget.html`, `src/renderer/src/widget/main.ts`, `src/renderer/src/widget/Widget.vue`
- Modify: `electron.vite.config.ts`（renderer 增加 `widget.html` 入口）、`src/main/index.ts`, `src/main/ipc.ts`

**Interfaces:**
- Produces：`createWidgetManager(deps: { preload: string; devUrl?: string; productionHtml: string; settingsRepo }): { show(): void; hide(): void; toggle(): void; isVisible(): boolean }`
  - 窗口：`{ width: 300, height: 380, frame: false, transparent: true, resizable: false, skipTaskbar: true, hasShadow: false, show: false, ...(process.platform === 'darwin' ? { type: 'desktop' } : {}) }`；位置读 `widget_x/widget_y`，缺失则主屏右上角留边距；启动时按 `widget_visible` 恢复显隐；`moved` 防抖 300ms 写回坐标。
- Widget.vue：今日待办（今日到期未完成 + 逾期未完成带来源标注）列表，空态显示暖心提示；点击条目或按钮调 `window.todaywell.widget.openMain()` 唤起主窗口并定位今天；监听 `entries.onChanged` 刷新；每分钟检查跨天则重载。

- [ ] **Step 1: 配置多入口并实现 widget.ts**
- [ ] **Step 2: 实现 Widget.vue，接入托盘 onToggleWidget 与设置开关**
- [ ] **Step 3: 验证** `npm run dev`：挂件显示今日待办与逾期标注；拖动重启后位置保持；显隐正常；点击唤起主窗
- [ ] **Step 4: Commit** `git add src electron.vite.config.ts && git commit -m "feat: 桌面挂件窗口"`

---

### Task 18: 导出 / 导入 JSON

**Files:**
- Create: `src/main/backup.ts`, `src/main/backup.test.ts`
- Modify: `src/main/ipc.ts`（接入真实实现）、`src/renderer/src/App.vue`（设置弹层按钮）

**Interfaces:**
- Produces：

```ts
export function validateBackup(raw: unknown): BackupFile          // 校验失败抛 Error('INVALID_BACKUP')
export function exportEntries(repo: EntriesRepo, filePath: string): Promise<void>
// 未删除全量条目 → { schemaVersion: 1, exportedAt: now, entries }
export function importEntries(repo: EntriesRepo, filePath: string): Promise<ImportResult>
// 校验 → 逐条 repo.upsertFromBackup(e) 统计 created/updated/skipped
```

- ipc：`backup:export` 用 `dialog.showSaveDialog`（默认 `todaywell-backup-YYYYMMDD.json`）；`backup:import` 用 `dialog.showOpenDialog` → 成功后广播 `entries:changed` 并返回 `ImportResult`；渲染层导入前 `confirm('导入将覆盖同 id 且更新时间更新的条目，继续？')`。
- 测试：round-trip 导出后清库导入计数正确且数据一致；非法 schemaVersion / 缺必填字段抛 INVALID_BACKUP；旧 updated_at skipped、新 updated_at updated。

- [ ] **Step 1: 写 backup.test.ts 失败测试 → 实现 backup.ts 实现通过**
- [ ] **Step 2: 接入 IPC 与设置弹层按钮，手动验证导出 → 删条目 → 导入恢复**
- [ ] **Step 3: Commit** `git add src && git commit -m "feat: 导出导入 JSON 备份"`

---

### Task 19: 双平台打包、安装说明与真机验收

**Files:**
- Create: `electron-builder.yml`, `README.md`
- Modify: `package.json`（`dist:mac` / `dist:win` 脚本）

**Interfaces:**
- `electron-builder.yml`：`appId: com.todaywell.app`、`productName: TodayWell`、`directories.output: dist`、`files: [out/**, resources/**]`、`asarUnpack: ["**/node_modules/better-sqlite3/**"]`、`npmRebuild: true`、`mac: { target: [{ target: dmg, arch: [arm64] }], category: public.app-category.productivity, identity: null }`、`win: { target: [{ target: nsis, arch: [x64] }] }`、`nsis: { oneClick: false, allowToChangeInstallationDirectory: true }`。
- README：功能简介、Mac 首次打开步骤（系统设置 → 隐私与安全性 → 仍要打开）、Windows 首次运行步骤（SmartScreen → 更多信息 → 仍要运行）、数据文件位置（`userData/todaywell.db`）、验收记录小节。

- [ ] **Step 1: 编写 electron-builder.yml 与 README，`npm run build` 通过**
- [ ] **Step 2: 打 Mac 包并安装验证**：启动不崩、增删改查、重启数据在、提醒/挂件可用
- [ ] **Step 3: 打 Windows 包并在 Windows 安装验证** 同上，按 README 首次信任运行成功
- [ ] **Step 4: 对照设计文档第 7 节手动验收清单逐项打勾写入 README**
- [ ] **Step 5: Commit** `git add electron-builder.yml package.json README.md && git commit -m "build: 双平台未签名安装包与安装说明"`

---

## Self-Review 记录

- **Spec coverage**：界面/月历→Task 7–8；详情与表单→Task 9；逾期顺延/置灰/取消→Task 10；每日一句与完成反馈→Task 11；等级规则与经验服务→Task 12；等级界面/称号切换/额度展示→Task 13；到点提醒→Task 14；托盘/单实例→Task 15；自启→Task 16；挂件→Task 17；导出导入→Task 18；打包验收→Task 19；数据模型与 V2 预留→Task 2–4。无缺口。
- **Placeholder scan**：无 TBD/TODO；提醒默认预填规则（完成日期当天 09:00）、逾期展示范围（仅今天面板与挂件）、汇总阈值（>1 条合并）、每周完成经验额度 15 次（周一起始自然周）、15 级封顶与称号解锁等级表（1,2,3,5,7,9,11,13,14,15）均已写死。
- **Type consistency**：`Entry`/`EntryInput`/`EntryPatch`/`ProfileState`/`Title`/`CH`/`window.todaywell` 在 Task 2/4/6/12/13/14/17/18 中一致；`repo` 方法名（`allForReminder`、`findIncludingDeleted`、`upsertFromBackup`、`claimTodoXp`、`countTodoXpAwardedBetween`）与使用处一致。

# 今日事 TodayWell V1 设计文档

- 日期：2026-12-16
- 状态：已与用户对齐
- 后续阶段：V2 账号数据同步（Baïkal + CalDAV）；V3 薄 REST 适配层 + 手机端（可换架构）

## 1. 目标与边界

V1 是 Mac + Windows 纯本地桌面版：打开即用、不依赖网络和服务端、到点能提醒、常驻托盘、桌面有挂件。

**V1 做**：日程 + 待办（统一条目表 + 类型字段）、月/周日历视图、今日/待办视图、增删改表单、重复规则（仅整系列改/删）、到点系统提醒（含休眠唤醒补扫）、托盘/菜单栏驻留、开机自启开关、桌面挂件、导出/导入 JSON、双平台未签名安装包。

**V1 不做**：账号与同步、手机端、REST 接口、工作记录/学习计划条目类型、重复日程单次例外与夏令时边界、代码签名/公证、原生 WidgetKit 小组件。

**明确技术放弃**：Java 本地服务；原生 Swift 桌面小组件（桌面挂件用 Electron 自绘窗口）。

## 2. 技术选型

| 层 | 选型 | 说明 |
|---|---|---|
| 桌面壳 | Electron | 跨平台一致，托盘/通知/原生模块生态成熟 |
| 构建 | electron-vite + TypeScript | 主进程/preload/渲染进程统一 Vite 构建 |
| 前端 | Vue 3 + Pinia + FullCalendar | FullCalendar 提供月/周日历、事件渲染、rrule 重复展开 |
| 重复规则 | rrule（RRULE 字符串存储） | 标准格式，V2 可直接映射 iCalendar |
| 本地存储 | SQLite（better-sqlite3，仅在主进程） | 条目按时间范围查询；配置量小用键值表 |
| 打包 | electron-builder | Mac dmg、Windows nsis；不签名 |
| 测试 | Vitest | 覆盖主进程数据与提醒逻辑 |

## 3. 总体架构

- **主进程**：唯一的数据所有者。负责 SQLite 建表与迁移、仓储层、IPC 处理、提醒扫描器、托盘菜单、开机自启、桌面挂件窗口、导出/导入文件对话框。
- **渲染进程（主窗口 + 挂件窗口）**：只做展示与交互，不直接访问数据库，统一通过 preload 暴露的 `window.todaywell` 调 IPC。
- **安全基线**：`contextIsolation: true`、`nodeIntegration: false`、`sandbox` 按需开启；preload 只暴露白名单 API，不暴露 `ipcRenderer` 本体。
- **数据变更通知**：主进程任何条目变更后向所有窗口广播 `entries:changed`，主窗口的 Pinia store 收到后按当前可见范围重拉；挂件窗口也监听刷新。

进程/模块关系（逻辑层）：

```
渲染进程(Vue) ──window.todaywell(IPC)──▶ preload ──▶ ipcMain
                                                        ├─ entriesRepo / settingsRepo ─▶ SQLite
                                                        ├─ reminders（30s 扫描 + resume/unlock 补扫）
                                                        ├─ tray / autostart
                                                        ├─ widget window（无边框窗口，加载同一前端）
                                                        └─ export/import（文件对话框）
```

## 4. 数据模型（SQLite）

库文件放在 `app.getPath('userData')/todaywell.db`，开启 WAL。迁移用 `PRAGMA user_version` 递增执行，启动时自动升级。

### entries（统一条目表）

| 字段 | 类型 | 说明 |
|---|---|---|
| id | TEXT PK | 本地生成 UUID，V2 对齐远端资源 |
| kind | TEXT NOT NULL | `event`（日程）/ `todo`（待办） |
| title | TEXT NOT NULL | 标题（必填） |
| notes | TEXT | 备注 |
| start_at | INTEGER | 开始时间，UTC 毫秒；待办可为 NULL（无截止） |
| end_at | INTEGER | 结束时间，UTC 毫秒 |
| all_day | INTEGER 0/1 | 是否全天 |
| tz | TEXT | 创建时的原时区 IANA 名（如 Asia/Shanghai） |
| rrule | TEXT | RRULE 字符串（如 `FREQ=WEEKLY;BYDAY=MO,WE`），仅日程使用 |
| completed_at | INTEGER | 待办完成时间；未完成 NULL |
| reminder_offset_minutes | INTEGER | 提醒偏移（0 = 开始时，5/15/30…）；NULL = 不提醒 |
| reminder_fired_for | INTEGER | 已提醒过的那次发生时刻（UTC 毫秒），防重复提醒 |
| deleted_at | INTEGER | 软删除标记（V1 删除即写此字段，查询一律过滤） |
| created_at | INTEGER | 创建时间（UTC 毫秒） |
| updated_at | INTEGER | 更新时间（UTC 毫秒） |

V2 预留口径：`id`（UUID）、`updated_at`、`deleted_at`、`tz`、`rrule` 全部按同步需要保留，V1 不做同步队列。

### settings（键值配置）

| 字段 | 类型 | 说明 |
|---|---|---|
| key | TEXT PK | 配置名：`autostart`、`widget_visible`、`widget_x`、`widget_y`、`schema_notes` 等 |
| value | TEXT | JSON 序列化值 |

## 5. 功能设计

### 5.1 界面结构

主导航四项：**日历 / 今日 / 待办 / 设置**，顶部带快速新建入口。

- **日历视图**：FullCalendar 月 / 周切换；条目渲染为事件，带 rrule 的条目由 `@fullcalendar/rrule` 展开；点击空档以该时间预填新建，点击条目打开编辑表单。
- **今日视图**：当天日程 + 未完成待办，勾选完成。
- **待办视图**：未完成 / 已完成分组，勾选完成、可编辑、删除。
- **条目表单**：标题（必填）、类型（日程/待办）、开始/结束时间、全天开关、备注、重复规则（无/每天/每周/每月/工作日）、提醒（无/开始时/提前 5/15/30 分钟）、待办完成勾选。
- **重复条目**：V1 编辑/删除均作用于整个系列；表单内明确提示“修改将作用于整个重复系列”。
- **设置页**：开机自启开关、桌面挂件显示/隐藏与重置位置、导出 JSON、导入 JSON。

### 5.2 提醒机制

- 提醒偏移存 `reminder_offset_minutes`；已触发次数用 `reminder_fired_for` 记录发生时刻。
- 计算口径：对未删除且设了提醒的条目，由 `start_at` + `rrule` 展开得到发生时刻序列；某次发生时刻减偏移 ≤ 当前时间，且该发生时刻不等于 `reminder_fired_for`，则触发通知并写回 `reminder_fired_for`。
- **扫描时机**：主进程每 30 秒扫描一次（常量）；应用启动时、`powerMonitor` 的 `resume` / `unlock-screen` 事件时立即补扫。
- **补发窗口**：只补 24 小时内的错过提醒，窗口内同一发生时刻只提醒一次；更早的不补。启动时若有多条错过，合并为一条汇总通知（“有 N 条错过的提醒”）。
- **通知点击**：唤起主窗口并定位到对应条目/视图。
- **边界声明**：完全退出应用后不提醒；托盘常驻 + 开机自启已覆盖日常使用。

### 5.3 常驻与入口

- 托盘/菜单栏图标（macOS 用 template image 适配深浅色）；菜单项：快速新建、显示/隐藏主窗口、开机自启（勾选态）、显示/隐藏桌面挂件、退出。
- 点击托盘图标切换主窗口显示/隐藏；**关闭主窗口仅隐藏不退出**，只有托盘“退出”才真正退出。
- 单实例锁：重复启动唤起已有主窗口。
- 开机自启：`app.setLoginItemSettings`，默认关闭，用户可在设置页或托盘菜单开关，两处状态同步。
- Mac 顶部菜单栏图标即托盘；Windows 对齐配置，用系统托盘图标。

### 5.4 桌面挂件

- 独立无边框、透明、不抢焦点的 `BrowserWindow`，加载同一套渲染入口的挂件页。
- 内容：今日日程列表 + 未完成待办（最多展示若干条，超出提示），点击条目或“打开今日事”唤起主窗口。
- 贴桌面：macOS 使用桌面层级窗口（`type: 'desktop'`），Windows 用无边框小窗常驻桌面区域；窗口位置可拖动并持久化（`widget_x` / `widget_y`），托盘菜单可显示/隐藏。
- 数据与主窗口一致，监听 `entries:changed` 刷新，跨天时自动按新的一天重查。

### 5.5 导出/导入 JSON

- **导出**：保存对话框选路径，输出 `{ schemaVersion: 1, exportedAt, entries: [...] }`，全量未删除条目（可选带软删除数据不导出）。
- **导入**：文件选择 → 校验 `schemaVersion` 与字段合法性 → 按 `id` 新增或更新（`updated_at` 更新者覆盖）；导入前弹窗提示会覆盖同 id 条目。
- 用途：V1 唯一数据副本的备份手段，也是以后升级/迁移的兜底。

## 6. 分发

- electron-builder 产出：macOS dmg（arm64）、Windows nsis（x64）。
- **不签名不公证**；README 写清首次打开步骤：Mac 在“系统设置 → 隐私与安全性”点“仍要打开”，Windows SmartScreen 点“仍要运行”。
- better-sqlite3 为原生模块：打包时经 `electron-builder install-app-deps` 针对 Electron ABI 重建，并 `asarUnpack` 解包原生文件。

## 7. 测试与验收

**自动化（Vitest）**：
- 仓储：创建/更新/软删除/按时间范围查询/待办勾选/默认值（UUID、时间戳）。
- 提醒：单次与重复条目的触发判定、同一发生时刻不重复提醒、24 小时补发窗口、时钟注入测试。
- 导入导出：校验通过/拒绝非法数据、按 updated_at 覆盖规则。
- 设置仓储读写。

**手动验收（对应 V1 验证标准）**：
1. 增删改查正常；重启应用数据仍在。
2. 到点弹系统通知；锁屏/合盖睡眠后唤醒能补发 24 小时内漏掉的提醒。
3. 关闭主窗口后托盘仍在，托盘菜单可快速新建、显隐挂件、切换开机自启、退出。
4. 桌面挂件显示今日日程与待办，位置重启后保持。
5. 导出 JSON 后清空数据再导入可完整恢复。
6. Mac 与 Windows 各打包一份安装包，未签名状态下按说明可安装、运行并完成一次日常使用。

## 8. 为 V2 同步预留的口子

- 条目从创建起即带 UUID、`created_at` / `updated_at`、软删除 `deleted_at`、UTC 时间 + 原时区 `tz`、标准 `rrule`。
- V2 接入 CalDAV/Baïkal 时：首次同步将本地全部未删除条目视为待推送，凭 UUID 生成远端资源标识，冲突按整条由用户选择（不做字段级合并）。
- 预留字段在 V1 只存储、不参与同步逻辑。

# 今日事 TodayWell V2 同步设计（方案 A：自建薄同步服务）

- 日期：2026-12-16
- 状态：方向已定，待评审后实施
- 技术选型：Java 21 + Spring Boot 3 + MySQL 8 + Flyway；先本机联调，后补域名 HTTPS 部署
- 现状前提：桌面端为本地优先（SQLite 为工作副本），已有本地占位账号（手机号 + 6 位密码）；条目自带 UUID / `updated_at` / `deleted_at`

## 1. 目标与边界

**V2 做**
- 服务端：手机号 + 密码注册 / 登录 / 退出；条目与等级档案（经验、称号）的双向同步；增量拉取与推送；冲突检测
- 桌面端：登录注册接服务端；同步开关变为真实同步；自动同步（启动 / 本地变更后防抖 / 定时 / 手动）；同步状态展示；离线可写、联网补推
- 本机联调优先：`docker compose` 起 MySQL + 服务端（localhost），后续再加域名 + HTTPS

**V2 不做**
- 短信验证码（沿用手机号 + 6 位密码，服务端加限速/锁定补偿）
- 多用户共享日历、团队协作、Web 端
- 端到端加密（先保证 HTTPS 传输加密 + 服务端密码哈希）

## 2. 服务端

### 2.1 表结构（MySQL，Flyway 管理）

- `users`：`id BIGINT AUTO_INCREMENT PK`、`phone VARCHAR(11) UNIQUE`、`password_hash VARCHAR(100)`（BCrypt）、`sync_rev BIGINT DEFAULT 0`（该用户当前已分配的最大同步版本）、`created_at`、`updated_at`
- `sessions`：`token_hash CHAR(64) PK`、`user_id`、`expires_at`、`created_at`（随机 32 字节 token，仅存 SHA-256 哈希）
- `entries`：`user_id` + `id CHAR(36)` 联合主键（`id` 为客户端 UUID），业务字段与桌面端一致（`kind,date,time,title,content,reminder_at,reminder_fired,done_at,xp_awarded_at,deleted_at,created_at,updated_at`），另加 `server_rev BIGINT`（写入时在事务里递增 `users.sync_rev` 并赋给该行）
- `user_profile`：`user_id PK`、`xp`、`selected_title`、`last_record_bonus_date`、`updated_at`、`server_rev`

同步游标：每个用户一个单调递增 `sync_rev`；拉取返回 `server_rev > cursor` 的条目/档案；推送成功的每条记录分配新 `server_rev`。

### 2.2 接口（前缀 `/api/v1`，JSON）

| 接口 | 说明 |
|---|---|
| `POST /auth/register` `{phone, password}` | 11 位手机号 + 6 位密码（非空白）；成功返回 `{token, phone}`；重复手机号 409 `PHONE_EXISTS` |
| `POST /auth/login` `{phone, password}` | 成功返回 `{token, phone}`；错误统一 `INVALID_CREDENTIALS` |
| `POST /auth/logout`（需 token） | 使当前 token 失效 |
| `GET /account/me`（需 token） | 返回 `{phone}`；用于校验 token |
| `POST /sync`（需 token） | 请求 `{cursor, entries:[Entry...], profile?: Profile}`，条目含本地 `base_rev`（该条上次同步到的服务端版本，本地新条目为 null）；返回 `{cursor, entries:[...], profile?, accepted:[{id, server_rev}], conflicts:[{localId, serverEntry}]}` |

`POST /sync` 处理顺序：
1. 校验 token；逐条校验 payload（kind 合法、todo 标题非空、note 内容非空、日期格式等）
2. **推送**：对每条本地变更：
   - 服务端无该条目 → 插入，分配 `server_rev`，返回 accepted
   - 服务端存在且 `base_rev == 当前 server_rev` → 覆盖，分配新 `server_rev`，accepted
   - 服务端存在且 `base_rev != 当前 server_rev`（被别人改过）→ **冲突**：不动服务端数据，返回 `conflicts` 与服务端当前版本
   - 档案 `profile`：请求带 `base_rev`，规则同上
3. **拉取**：返回该用户所有 `server_rev > cursor` 的条目（含软删除墓碑）与档案；`cursor` 返回本次最大 `server_rev`
4. 单个事务提交；同一条目在一次请求里只处理一次

### 2.3 安全

- 密码 BCrypt 加盐哈希，不存明文；6 位密码较弱 → 登录限速（同手机号 5 次失败锁 15 分钟）+ 生产强制 HTTPS
- token 仅返回一次，服务端只存 SHA-256 哈希；默认 30 天有效，登出即失效
- 所有 SQL 走参数化（MyBatis/JPA）；请求体做字段白名单与长度限制
- 桌面端不直接暴露 token 给 WebView 以外的第三方；生产环境走 HTTPS

## 3. 桌面端改造

### 3.1 账号与登录态

- 注册 / 登录 / 退出改为调用服务端接口（Rust 侧 `reqwest` 发请求，不经过 WebView fetch，便于统一处理超时与 HTTPS）
- 服务地址放在本地设置（联调默认 `http://127.0.0.1:8080`），设置页显示/可配置
- 登录成功：token 存本地（后续升级为系统钥匙串），同时保存 `phone`；下次启动自动登录：本地 token 有效即可进入；网络不可用时保持登录态，联网后恢复同步
- 本地占位 `accounts` 表退居离线缓存（缓存最近登录的手机号与 token 状态），新注册统一走服务端

### 3.2 本地库迁移（SQLite 迁移 v3）

- `entries` 新增 `base_rev INTEGER`（上次与服务端对齐的版本；本地改动后仍保留旧值用于冲突检测）
- 新增 `settings` 键：`server_url`、`auth_token`、`auth_phone`、`sync_cursor`、`last_sync_at`、`profile_base_rev`、`profile_synced_at`
- 新增 `conflicts` 表：`id`（本地冲突副本 UUID）、`kind`（entry/profile）、`local_json`、`server_json`、`created_at`，供用户后续处理
- 迁移规则继续遵守：只追加不修改旧迁移，升级前自动备份

### 3.3 同步流程

- 触发时机：登录成功后、应用启动、本地条目/档案变更后防抖 3 秒、每 5 分钟定时、手动“立即同步”、网络恢复
- 推送内容：本地脏条目 = `updated_at > last_sync_at`（或 `base_rev` 为空的新建条目）+ 删除墓碑；档案在 xp/称号变更时置脏
- 收到响应：
  - accepted：更新本地 `base_rev` 为返回的 `server_rev`
  - 拉取的远端条目：本地无此条 → 直接写入；本地有且未改 → 用远端覆盖并更新 `base_rev`；本地有改动且与远端不同 → 若 `base_rev != server_rev` 生成冲突副本（本地保留一份新 UUID 副本 + 采用远端版本），存在 `conflicts` 表并在小本本/设置里提示用户选择保留哪份
  - 软删除条目同步后本地标记删除（保留墓碑）；`cursor` 与 `last_sync_at` 更新
- 失败处理：网络错误 / 401 / 409 等给出状态与原因；指数退避重试（3s → 10s → 30s → 60s 封顶）；401 时提示重新登录

### 3.4 界面

- 设置里“数据同步”：
  - 未登录打开 → 注册/登录弹窗（沿用现有交互，改为调用服务端）
  - 登录后显示同步状态：上次同步时间、当前状态（同步中 / 已同步 / 同步失败原因）、冲突数量（点开处理）
  - “立即同步”按钮；服务地址（联调期显示，可折叠）

## 4. 实施顺序

1. **服务端骨架**：Spring Boot 3 + Flyway + MySQL `docker-compose.yml`（本机联调）；健康检查接口
2. **认证**：注册 / 登录 / 退出 / me；BCrypt、token 会话、登录限速；接口测试
3. **同步接口**：`/sync` 推送 + 拉取 + 冲突检测；服务端集成测试（两客户端模拟冲突、删除、增量游标）
4. **桌面端同步客户端**：Rust 新增同步模块（HTTP client、v3 迁移、dirty 判定、冲突落库、游标/时间记录）
5. **改接账号**：设置面板注册/登录/退出改走服务端；同步开关触发真实同步；状态与“立即同步” UI
6. **本机联调验收**：两台“客户端”数据互相出现；断网写入恢复后补推；双端同改触发冲突；删除同步；重启后自动登录与自动同步；等级档案同步
7. **部署（后续）**：域名 + HTTPS（Caddy/Nginx 反代）+ Docker 部署说明

## 5. 验收标准（本机联调）

1. 注册后自动登录；重启应用仍保持登录并自动同步
2. 设备 A 建待办/备注/勾完成/改时间 → 设备 B 同步后一致（用两个独立 SQLite 数据目录模拟）
3. 断网时本地可读写；恢复网络自动补推且不丢失
4. A、B 同时改同一条 → 不静默覆盖，生成冲突副本并提示选择
5. 删除条目同步到另一端（另一端消失，但墓碑保留）
6. 等级经验、当前称号同步一致
7. 密码错误连续 5 次后登录被锁定并给出提示

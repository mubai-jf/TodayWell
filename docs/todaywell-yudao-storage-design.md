# 今日事接入 yudao 后台的数据存储方案

- 日期：2026-12-17
- 状态：方向已确认（多用户注册登录 + 桌面/手机自动双向同步，多端同时改不互相覆盖），待实施
- 备注：曾评估过更省事的「单表整包 JSON 云备份」极简版，因不满足多用户 + 自动双向同步，已排除
- 背景：V2 同步的客户端协议已定（见 [todaywell-v2-sync-design.md](todaywell-v2-sync-design.md)，下称「v2 文档」）。本项目后台改用同级目录 `yudao` 里的 ruoyi-vue-pro（Spring Boot 3 + MyBatis Plus + MySQL + Vue3 管理后台）来承载。本方案替代 v2 文档里的「自建薄同步服务」部分；客户端同步协议（`base_rev / server_rev / cursor`、冲突检测、离线补推）保持不变。

## 1. 结论

在 yudao 里新增一个业务模块 `yudao-module-todaywell`，数据存进 yudao 的 MySQL 库（`ruoyi-vue-pro`），建 3 张表：

| 表 | 存什么 | 粒度 |
|---|---|---|
| `todaywell_user` | 账号（手机号 + BCrypt 密码） | 1 用户 1 行 |
| `todaywell_entry` | 待办 / 备注条目（含软删除墓碑） | 1 条目 1 行 |
| `todaywell_profile` | 等级档案（经验、称号）+ 同步版本号发号器 | 1 用户 1 行 |

客户端接口挂 `/app-api/todaywell/**`；登录直接复用 yudao 系统模块现成的 OAuth2 令牌服务，不再自己造会话表。

## 2. 方案对比

### 方案 1（推荐）：每条目一行 + 每用户版本号增量同步

待办/备注一条一行落 MySQL，每行带服务端分配的版本号 `server_rev`；每个用户一个单调递增的 `sync_rev` 做游标。客户端带 `cursor` 拉增量、带 `base_rev` 推变更，版本对不上就报冲突。

- 优点：契合 yudao 生态（MyBatis Plus、代码生成、后台管理、多租户都能直接用）；能按用户/日期查询统计；多端同时改能检测冲突；同步只传变更。
- 成本：一个模块 + 3 张表 + 几个 `/app-api/todaywell/**` 接口。
- 数据量：一个人一年几千条，单表几十万行级别，无压力。

### 方案 2：整包 JSON 一行（云备份式）

每用户一行 `todaywell_snapshot(user_id, payload JSON, version)`，客户端整包上传/下载，服务端不解析内容。

- 优点：服务端最省事，1 张表 1 个接口。
- 缺点：双端同时改只能整包覆盖或整包冲突，做不了条目级冲突检测；后台没法查询/统计/管理；数据多了每次全量传。
- 只适合「云备份」，不适合桌面 + 手机的多端同步，不推荐。

### 方案 3：按 v2 文档另起独立薄同步服务

独立 Spring Boot + Flyway + 自有 `users/sessions/entries/user_profile` 表，不接 yudao。

- 优点：与 v2 文档完全一致，完全自控。
- 缺点：账号、token、部署运维、管理后台都要再造一套；和 yudao 后台并排两套系统，登录用户和后台用户互相看不到。与「yudao 是本项目后台」的现状背离，不推荐。

## 3. 账号怎么放

- 不用 `system_users`：那是后台管理员。
- 不启用 yudao 自带的 `member` 会员模块：它目前在根 pom 和 `yudao-server/pom.xml` 里是注释掉的，仓库 SQL（`sql/mysql/ruoyi-vue-pro.sql` 只有 system/infra 共 48 张表）里也没有 `member_*` 表；要启用得整包补表、补菜单，而且它的注册接口强制走短信验证码，和 v2「手机号 + 6 位密码、不做短信」冲突，还是得自己加注册接口。偏重。
- **推荐**：在 todaywell 模块里自带 `todaywell_user` 表，注册/登录/登出三个小接口自己写；登录成功后调用系统模块的 `OAuth2TokenCommonApi.createAccessToken(...)` 发 yudao 令牌（用户类型用 `UserTypeEnum.MEMBER`，即 `/app-api/**` 路径对应的类型），登出调用 `removeAccessToken(...)`。不新增会话表。
- 以后若要接入 yudao 会员体系（积分、等级、小程序登录），再把 `todaywell_user` 并入 `member_user` 即可，数据表的 `user_id` 不用动。

令牌有效期：yudao 默认客户端 `default` 的访问令牌只有 1800 秒（30 分钟），刷新令牌 30 天。在后台「系统管理 → OAuth2 客户端」新增一个 `todaywell` 客户端（SQL 插入 `system_oauth2_client` 一行亦可），把访问令牌有效期设长（如 30 天 = 2592000 秒），客户端就不用频繁刷新。

## 4. 表结构（MySQL DDL）

三张表都带 `tenant_id`（yudao 多租户开着，SQL 插件会自动补 `tenant_id` 条件，列必须存在）；DO **不继承** `BaseDO / TenantBaseDO`，原因见第 6 节。

### 4.1 `todaywell_user` 用户表

```sql
CREATE TABLE `todaywell_user` (
  `id`          BIGINT       NOT NULL AUTO_INCREMENT COMMENT '用户编号',
  `mobile`      VARCHAR(11)  NOT NULL COMMENT '手机号',
  `password`    VARCHAR(100) NOT NULL COMMENT 'BCrypt 加密后的密码',
  `status`      TINYINT      NOT NULL DEFAULT 0 COMMENT '状态：0 正常 1 禁用',
  `register_ip` VARCHAR(32)  NULL COMMENT '注册 IP',
  `login_ip`    VARCHAR(50)  NULL COMMENT '最后登录 IP',
  `login_date`  DATETIME     NULL COMMENT '最后登录时间',
  `create_time` DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP COMMENT '注册时间',
  `tenant_id`   BIGINT       NOT NULL DEFAULT 0 COMMENT '租户编号',
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_tenant_mobile` (`tenant_id`, `mobile`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='今日事用户表';
```

### 4.2 `todaywell_entry` 条目表（待办 / 备注）

```sql
CREATE TABLE `todaywell_entry` (
  `id`             BIGINT       NOT NULL AUTO_INCREMENT COMMENT '服务端主键',
  `user_id`        BIGINT       NOT NULL COMMENT '用户编号，关联 todaywell_user.id',
  `client_id`      CHAR(36)     NOT NULL COMMENT '客户端生成的条目 UUID',
  `kind`           VARCHAR(8)   NOT NULL COMMENT '类型：todo 待办 / note 备注',
  `entry_date`     DATE         NOT NULL COMMENT '归属日期',
  `entry_time`     VARCHAR(5)   NULL COMMENT '可选时刻 HH:mm',
  `title`          VARCHAR(255) NOT NULL DEFAULT '' COMMENT '待办标题（备注意为空串）',
  `content`        TEXT         NOT NULL COMMENT '备注正文（待办为空串）',
  `reminder_at`    BIGINT       NULL COMMENT '定点提醒时间（毫秒时间戳）',
  `reminder_fired` TINYINT      NOT NULL DEFAULT 0 COMMENT '提醒是否已触发：0 否 1 是',
  `done_at`        BIGINT       NULL COMMENT '完成时间（毫秒时间戳）',
  `xp_awarded_at`  BIGINT       NULL COMMENT '发放经验时间（毫秒时间戳）',
  `deleted_at`     BIGINT       NULL COMMENT '删除时间（毫秒时间戳）；非空=墓碑，不物理删',
  `created_at`     BIGINT       NOT NULL COMMENT '客户端创建时间（毫秒时间戳）',
  `updated_at`     BIGINT       NOT NULL COMMENT '客户端最后修改时间（毫秒时间戳）',
  `server_rev`     BIGINT       NOT NULL COMMENT '服务端版本号：每次被接受写入分配一个更大的值',
  `tenant_id`      BIGINT       NOT NULL DEFAULT 0 COMMENT '租户编号',
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_user_client` (`user_id`, `client_id`),
  KEY `idx_user_rev` (`user_id`, `server_rev`),
  KEY `idx_user_date` (`user_id`, `entry_date`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='今日事条目表（待办/备注）';
```

### 4.3 `todaywell_profile` 等级档案表

```sql
CREATE TABLE `todaywell_profile` (
  `id`                     BIGINT      NOT NULL AUTO_INCREMENT COMMENT '主键',
  `user_id`                BIGINT      NOT NULL COMMENT '用户编号',
  `xp`                     BIGINT      NOT NULL DEFAULT 0 COMMENT '经验值',
  `selected_title`         VARCHAR(32) NULL COMMENT '当前称号 id',
  `last_record_bonus_date` DATE        NULL COMMENT '最近一次“当天首次记录”加分日期',
  `server_rev`             BIGINT      NOT NULL DEFAULT 0 COMMENT '档案自身版本号；0 = 从未被服务端写过',
  `sync_rev`               BIGINT      NOT NULL DEFAULT 0 COMMENT '该用户已分配的最大版本号（发号器）',
  `tenant_id`              BIGINT      NOT NULL DEFAULT 0 COMMENT '租户编号',
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COMMENT='今日事等级档案表（每用户一行，兼做同步发号器）';
```

注册时在同一个事务里给用户插入一行默认档案（`xp=0, server_rev=0, sync_rev=0`）。

### 4.4 字段映射（客户端 ↔ 服务端）

桌面端 `entries` 表 / 移动端本地条目（见 `TodayWell/src/types.ts` 的 `Entry`）与服务端字段一一对应：

| 客户端 `Entry` | `todaywell_entry` | 说明 |
|---|---|---|
| `id` (UUID) | `client_id` | 两端保持同一个 UUID；服务端主键另用自增 `id` |
| `kind` | `kind` | `todo` / `note` |
| `date` | `entry_date` | `yyyy-MM-dd` |
| `time` | `entry_time` | `HH:mm` 或 NULL |
| `title` | `title` | 待办标题 |
| `content` | `content` | 备注正文 |
| `reminder_at` | `reminder_at` | 毫秒时间戳 |
| `reminder_fired` | `reminder_fired` | 0/1 |
| `done_at` | `done_at` | 毫秒时间戳 |
| `xp_awarded_at` | `xp_awarded_at` | 毫秒时间戳 |
| `deleted_at` | `deleted_at` | 毫秒时间戳，非空即墓碑 |
| `created_at` | `created_at` | 客户端毫秒时间戳，原样存 |
| `updated_at` | `updated_at` | 客户端毫秒时间戳，原样存 |
| `base_rev`（同步时带） | 不落表 | 只出现在同步请求里，用于冲突检测 |
| — | `server_rev` | 服务端分配 |

档案 `BackupProfile`（`xp, selected_title, last_record_bonus_date`）↔ `todaywell_profile` 同名字段；`base_rev / server_rev / sync_rev` 同上。

## 5. 同步流程

接口：`POST /app-api/todaywell/sync`（必须带 token）。请求/响应体沿用 v2 文档 §2.2：

```
请求：{ cursor, entries: [Entry + base_rev], profile?: { xp, selected_title, last_record_bonus_date, base_rev } }
响应：{ cursor, entries: [...], profile?, accepted: [{id, server_rev}], conflicts: [{local_id, server_entry}], profile_conflict? }
```

服务端在一个事务里按顺序做：

1. **加锁**：`SELECT ... FROM todaywell_profile WHERE user_id = ? FOR UPDATE`，同一用户两台设备同时同步会排队，版本号不会抢。
2. **推条目**（同一次请求里同一 `client_id` 只处理一次）：按 `(user_id, client_id)` 查
   - 服务端没有 → 插入，`server_rev = ++sync_rev`，进 `accepted`
   - 有且 `base_rev == 行.server_rev` → 整条覆盖业务字段（包括 `deleted_at` 墓碑），`server_rev = ++sync_rev`，进 `accepted`
   - 有但 `base_rev != 行.server_rev` → **冲突**：服务端不动，把当前服务端行放进 `conflicts`
3. **推档案**：`server_rev == 0`（服务端还没写过）或 `base_rev == server_rev` → 覆盖并 `server_rev = ++sync_rev`；否则回冲突，附服务端当前档案（响应字段 `profile_conflict`）。
4. **拉增量**：`WHERE user_id = ? AND server_rev > cursor` 查出条目；档案若 `server_rev > cursor` 一并返回；响应 `cursor = 当前 sync_rev`（本次已分配的最大值）。
5. 写回 `sync_rev`，提交事务。

约定：

- **删除**就是客户端置 `deleted_at` 后的普通更新，服务端存墓碑、永不物理删；另一端拉到墓碑后本地也标删。
- 冲突的客户端处理保持 v2 文档 §3.3：本地写 `conflicts` 表、保留本地副本 + 采用服务端版本，界面提示用户选择。
- 服务端不重算经验/等级/每周额度，只存客户端算好的 `xp / selected_title / last_record_bonus_date` 最终值。
- 请求校验：`kind ∈ {todo, note}`；todo 的 `title` 非空且 ≤ 255；日期为合法 `yyyy-MM-dd`；时间合法 `HH:mm` 或空；`content` ≤ 64KB（对应 TEXT）。不合法返回参数错误。

## 6. 与 yudao 的对接点

1. **新模块**：`yudao-module-todaywell`，目录结构照 `yudao-module-system`（`controller/app/...`、`dal/dataobject`、`dal/mysql`、`service`、`convert`）。根 `pom.xml` 的 `<modules>` 和 `yudao-server/pom.xml` 的 `<dependencies>` 各加一行。
2. **接口路径**：
   - `POST /app-api/todaywell/auth/register` `{mobile, password}` → 建用户 + 默认档案，返回与登录相同的令牌结构；`@PermitAll`
   - `POST /app-api/todaywell/auth/login` `{mobile, password}` → `{userId, accessToken, refreshToken, expiresTime}`；`@PermitAll`
   - `POST /app-api/todaywell/auth/logout` → 使当前 token 失效
   - `POST /app-api/todaywell/sync` → 第 5 节
   yudao 的安全配置是「除 `@PermitAll` 和配置白名单外，一律必须登录」，所以只需给注册/登录标 `@PermitAll`，其余接口自动要求 token。
3. **请求头**：`Authorization: Bearer <token>`（yudao 会自动去掉 `Bearer ` 前缀，不带也能识别）和 `tenant-id: 1`。多租户开着，`yudao.tenant.enable: true`，**不带 `tenant-id` 会直接报错**。默认租户编号是 1。
4. **返回外壳**：统一 `CommonResult` → `{code: 0, data: {...}, msg: ""}`。客户端先判 `code == 0` 再取 `data`；`code == 401` 重新登录，其他非 0 按 `msg` 提示。HTTP 状态码基本恒为 200。
5. **为什么 DO 不继承 `BaseDO / TenantBaseDO`**：
   - `BaseDO` 带 `@TableLogic deleted`，MyBatis Plus 会自动给查询拼 `deleted = 0`，墓碑行被过滤掉，同步就拉不到删除了；而且它自带的 `create_time/update_time` 是服务端审计时间，和客户端毫秒时间戳 `created_at/updated_at` 语义重复。
   - `tenant_id` 列保留即可：yudao 的多租户 SQL 插件（`TenantDatabaseInterceptor`，挂在 MyBatis Plus 的 `TenantLineInnerInterceptor` 上）会自动给未忽略的表补 `tenant_id` 条件和插入值，DO 里加不加 `tenantId` 字段都行（加了也别手动赋值）。
6. **登录令牌**：系统模块 `OAuth2TokenCommonApi.createAccessToken(userId, UserTypeEnum.MEMBER.getValue(), "todaywell")`；提前在 `system_oauth2_client` 里加 `client_id='todaywell'` 一行（后台「系统管理 → OAuth2 客户端」可配），把 `access_token_validity_seconds` 设成 2592000（30 天）。
7. **后台管理**：yudao 管理后台新增「今日事」菜单组和 3 个页面（用户管理 / 条目管理 / 等级档案），配套 `/admin-api/todaywell/**` 接口，按 yudao 的 RBAC 权限控制，详见第 10 节。

## 7. 客户端要改的点

桌面端（Rust 侧 `reqwest`）和移动端（uni-app）各自：

- 服务地址指向 yudao（本机联调 `http://127.0.0.1:48080`）；
- 每个请求带 `Authorization: Bearer <token>`、`tenant-id: 1` 两个头；
- 解析 `CommonResult` 外壳，`code != 0` 当错误处理；
- 其余完全按 v2 文档 §3：本地 SQLite 迁移 v3（`base_rev`、`conflicts` 表、settings 键）、dirty 判定、防抖/定时/手动同步、冲突副本，协议字段和流程不变，只是路径从 `/api/v1/sync` 变成 `/app-api/todaywell/sync`。

## 8. 边界约定

- 经验/称号以客户端推送的档案为准，服务端不做业务重算。
- 登录防爆破：6 位密码较弱，同一手机号连续输错 5 次锁定 15 分钟（用 yudao 现成的 Redis 计数即可）；生产环境走 HTTPS。
- 单条标题 ≤ 255 字符；备注正文 ≤ 64KB。
- 软删除行永久保留（个人数据量小，不必清理）。
- 同一用户的多设备同步由档案行行锁串行化；不同用户互不影响。

## 9. 实施顺序

1. 建模块 `yudao-module-todaywell` + 3 张表 DDL（DDL 由你执行）
2. auth：注册 / 登录 / 登出 + `todaywell` OAuth2 客户端配置
3. `/app-api/todaywell/sync` + 服务端集成测试（两客户端冲突、删除、增量游标、payload 校验）
4. 桌面端按 v2 文档 §3 接入同步
5. 移动端按同一协议接入
6. 后台管理：`/admin-api/todaywell/**` 接口 + `yudao-ui-admin-vue3` 3 个页面 + 菜单与权限（见第 10 节）

## 10. 后台管理菜单与页面（yudao 管理后台）

在 `yudao-ui-admin-vue3` 新增一个顶级目录「今日事」，下面 3 个菜单，与 3 张表一一对应。接口走 `/admin-api/todaywell/**`（后台管理员登录态），用 yudao 自带的 RBAC：接口上 `@PreAuthorize("@ss.hasPermission('...')")`，菜单/按钮在「系统管理 → 菜单管理」里配（或执行 SQL），再在角色里授权。

### 菜单结构

| 菜单 | 类型 | 路由 / 组件 | 权限标识 |
|---|---|---|---|
| 今日事 | 目录 | `/todaywell`，图标 `ep:calendar` | — |
| └ 用户管理 | 菜单 | `user` → `todaywell/user/index` | `todaywell:user:query`、`todaywell:user:update` |
| └ 条目管理 | 菜单 | `entry` → `todaywell/entry/index` | `todaywell:entry:query` |
| └ 等级档案 | 菜单 | `profile` → `todaywell/profile/index` | `todaywell:profile:query` |

按钮权限：用户管理里的「启用/禁用」「重置密码」共用 `todaywell:user:update`；条目管理、等级档案是只读页面，不配按钮权限。yudao 的超管角色（`super_admin`）默认拥有全部权限，其他角色需在「角色管理」里勾选。

### 10.1 用户管理（`todaywell_user`）

- 列表列：用户编号、手机号、状态（正常/禁用）、注册 IP、注册时间、最后登录 IP、最后登录时间
- 筛选：手机号（模糊）、状态、注册时间范围
- 操作（操作列文字链接）：
  - 启用 / 禁用：改 `status`；禁用后登录和 `/sync` 都拒绝（返回统一错误提示）
  - 重置密码：弹窗输入 6 位新密码，BCrypt 入库；后台只看得到密码哈希，不能查看原密码
- 不做新增、删除：账号统一由客户端注册产生；用户不要了就禁用，不做物理删除，避免条目和档案成为孤儿数据
- 接口：`GET /admin-api/todaywell/user/page`、`PUT /admin-api/todaywell/user/update-status`、`PUT /admin-api/todaywell/user/reset-password`

### 10.2 条目管理（`todaywell_entry`）

只读页面：数据全部由客户端同步产生，后台不新增、不修改（改了会和客户端的同步版本号对不上，触发冲突回滚）。

- 列表列：归属日期、类型（待办/备注）、标题或内容摘要（单行省略，悬浮看全文）、所属用户（手机号）、待办状态（未完成/已完成）、完成时间、提醒时间、最后修改时间、已删除标记
- 筛选：用户手机号、类型、归属日期范围、完成状态（全部/未完成/已完成）、关键词（标题/内容模糊匹配）、是否含已删除（开关，默认不含墓碑）
- 操作列：查看详情（弹窗展示完整字段：client_id、归属日期、时刻、标题、正文全文、提醒时间、提醒已触发、完成时间、经验发放时间、创建/修改/删除时间、server_rev）
- 接口：`GET /admin-api/todaywell/entry/page`（返回手机号等展示字段）、`GET /admin-api/todaywell/entry/get?id=`

### 10.3 等级档案（`todaywell_profile`）

- 列表列：所属用户（手机号）、经验值、当前称号（按客户端 10 个称号 id → 名称映射显示：如 `sprout` 小芽芽、`star-of-today` 今日之星；未知值直接显示 id）、最近首次记录加分日期、同步版本号（sync_rev）
- 筛选：手机号
- 只读。以后若要「后台调整经验」，必须走同步发号逻辑（`server_rev = ++sync_rev` 并分配新版本号），否则客户端拉不到这次改动，还可能把后台值覆盖掉
- 接口：`GET /admin-api/todaywell/profile/page`

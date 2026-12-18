# 今日事接入 yudao 后端 — 实施计划

> 对应设计：[todaywell-yudao-storage-design.md](./todaywell-yudao-storage-design.md)（§4 表结构、§5 同步协议、§6 对接点、§10 后台菜单）

**目标**：在 `E:/TW/yudao/ruoyi-vue-pro` 新增 `yudao-module-todaywell`，提供 `/app-api/todaywell/**`（注册/登录/登出 + 双向同步）与 `/admin-api/todaywell/**`（用户/条目/档案只读与状态管理），并在 `yudao-ui-admin-vue3` 增加「今日事」菜单与 3 个页面。

**约束**：DDL / 菜单 SQL 由用户自己执行（交付 `sql/todaywell/todaywell.sql`）；只改代码，不打包、不提交。

## 任务清单

- [x] 1. 后端骨架：`yudao-module-todaywell/pom.xml`；根 `pom.xml` 加 `<module>`；`yudao-server/pom.xml` 加依赖
- [x] 2. 数据层：`ErrorCodeConstants`（1-030 段）、`TodayWellUserDO / TodayWellEntryDO / TodayWellProfileDO`（不继承 BaseDO/TenantBaseDO）、3 个 Mapper（`BaseMapperX`）
- [x] 3. App 认证：`AppTodayWellAuthController`（`/todaywell/auth/{register,login,logout}`，注册/登录 `@PermitAll`）+ `TodayWellAuthServiceImpl`（BCrypt、Redis 5 次错 15 分钟锁、OAuth2 客户端 `todaywell`）
- [x] 4. App 同步：`AppTodayWellSyncController`（`POST /todaywell/sync`）+ `TodayWellSyncServiceImpl`（事务、档案行 `FOR UPDATE`、发号器 `sync_rev`、推送/冲突/拉取、入参校验）
- [x] 5. 管理端接口：`/todaywell/user/{page,update-status,reset-password}`、`/todaywell/entry/{page,get}`、`/todaywell/profile/page`，`@PreAuthorize` 权限标识
- [x] 6. SQL：`sql/todaywell/todaywell.sql` — 3 张表 DDL + `system_oauth2_client` 的 `todaywell` 客户端 + `system_menu` 今日事目录/3 菜单/权限按钮
- [x] 7. 管理后台 UI：`src/api/todaywell/{user,entry,profile}/index.ts`；`src/views/todaywell/{user,entry,profile}/index.vue`
- [x] 8. 验证：`./backend-mvn.cmd -o -pl yudao-server -am -DskipTests compile` 通过；管理后台 `vue-tsc --noEmit` 新增 0 错误（仓库原有 4 处 bpm/iot/mes 的 ElMessageBox 报错，与本次无关）；新文件 prettier 通过

## 关键约定

- 同步请求/响应体 snake_case（`@JsonNaming(SnakeCaseStrategy)`），与客户端 `Entry` 字段一致；认证接口按 yudao 习惯 camelCase。
- 同步响应：`{cursor, entries, profile, accepted:[{id, server_rev}], conflicts:[{local_id, server_entry}], profile_conflict}`。
- 档案行兼任发号器：`sync_rev` 每分配一次版本 +1；`server_rev = 0` 表示服务端从未写过。

## 验证命令

```bash
# 后端编译（不跑测试）
JAVA_HOME=E:/Java/JDK_21 E:/maven/apache-maven-3.9.9/bin/mvn.cmd \
  -s E:/TW/yudao/maven-settings.xml -gs E:/TW/yudao/maven-settings.xml \
  -f E:/TW/yudao/ruoyi-vue-pro/pom.xml -pl yudao-module-todaywell -am -DskipTests compile

# 管理后台类型检查（基线 0 错误）
cd E:/TW/yudao/yudao-ui-admin-vue3 && npx vue-tsc --noEmit
```

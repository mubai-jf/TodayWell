# 今日事 TodayWell

一个轻量、可爱、本地优先的个人日历与待办桌面应用（Mac / Windows）。

- 打开即月历：切换年月、点选某天记录待办与备注
- 待办：完成日期 + 可选时刻、可设定点提醒、逾期自动带到今天并标注来源、勾选置灰可取消
- 备注：多行文本随想，支持换行
- 节假日：内置中国 2026 年法定假日 / 调休补班 / 周末标记（本地数据，不联网）
- 暖心：每日一句 + 完成待办随机鼓励 + 周末/节假日记录暖心话
- 等级称号：15 级成长曲线、10 个称号可解锁并手动切换、每周 15 次完成经验额度
- 常驻：托盘/菜单栏驻留、开机自启开关、桌面挂件、JSON 备份导入导出

技术栈：Tauri 2（Rust）+ Vue 3 + TypeScript + SQLite（rusqlite）。

详细设计与实施记录见 [docs/](docs/)。

## 界面预览

![今日事主界面](docs/screenshots/main.png)

## 开发

前置：Node 20+、Rust 工具链（`rustup`）；macOS 需 Xcode Command Line Tools，Windows 需 MSVC Build Tools。

```bash
npm install
npm run dev        # 开发运行（Tauri dev）
npm test           # 前端 Vitest
npm run typecheck  # 前端类型检查
cd src-tauri && cargo test   # Rust 单元测试
```

## 打包（未签名，不公证）

```bash
npm run build      # macOS 上产出 .app / .dmg；Windows 上产出 NSIS 安装包
```

macOS 打包完成后会自动把 dmg 收集到项目根目录的 `mac/` 文件夹：
- 文件名按日期命名（如 `今日事_20261216.dmg`），同一天多次打包自动追加序号 `_2`、`_3`…
- 该目录只保留最新一次打包的文件，历史文件会被自动清理

### 首次打开说明

- **macOS**：未签名应用首次打开会被 Gatekeeper 拦截。到「系统设置 → 隐私与安全性」底部点「仍要打开」，或右键应用选择「打开」后确认。
- **Windows**：SmartScreen 提示时点「更多信息 → 仍要运行」。

### 数据位置

- SQLite 数据库：系统应用数据目录下的 `com.todaywell.app/todaywell.db`
  - macOS：`~/Library/Application Support/com.todaywell.app/todaywell.db`
  - Windows：`%APPDATA%\com.todaywell.app\todaywell.db`
- 设置 → 导出备份／导入备份：备份 JSON 包含条目、等级经验与当前称号；导入不会重复发放经验。

## 验收记录（Task 19）

自动化：

- [x] 前端 Vitest：14 项通过（月历网格、节假日/周末/补班、逾期标签、每日一句）
- [x] Rust `cargo test`：26 项通过（迁移、仓储、settings、等级经验、提醒、备份）
- [x] `npm run typecheck` 通过
- [x] `npm run build` 产出 macOS 应用包（见 `src-tauri/target/release/bundle/`）

手动验收清单（需真机操作逐项确认）：

- [ ] 打开即月历，年月切换与回到今天正常；2026 年法定假日、调休补班、周末有对应标记和图例
- [ ] 点某天可建待办（日期 + 可选时刻 + 可选定点提醒）与备注（多行换行）；重启数据仍在
- [ ] 过期的未完成待办出现在「今天」并带来源标注；勾选后所有日期视图置灰；取消勾选恢复
- [ ] 到点弹系统通知；锁屏/睡眠唤醒能补发 24 小时内漏掉的提醒；已完成的不响
- [ ] 底部每日一句当天固定；完成待办有随机鼓励反馈
- [ ] 关闭主窗口托盘仍在；托盘菜单（快速新建/显隐挂件/自启/退出）正常；挂件位置重启保持
- [ ] 导出 JSON → 清数据 → 导入完整恢复（条目、等级经验、当前称号都回来；导入不涨经验）
- [ ] 完成待办与当天首次记录能加经验，升级弹祝贺并解锁新称号；可切换已解锁称呼并重启保持；一周完成超过 15 条后不再加经验但待办仍能正常完成，下周额度恢复
- [ ] 后台常驻空载时内存/CPU 占用符合预期
- [ ] Windows 安装包在 Windows 机器上构建并首次信任运行成功

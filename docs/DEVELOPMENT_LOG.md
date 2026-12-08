# Firefly Class（萤火班级）V0.1 — 开发日志

## 2026-12-01 · Phase 0（技术验证与可交互原型）

### 1. 环境检查与初始化
- 开发主机：`macOS Darwin 24.5.0 (Apple Silicon arm64)`，局域网测试地址 `10.10.10.198`。
- 工具链检查与补齐：
  - Node.js `v26.10.0` / npm `11.19.1`（已预装）
  - 安装 Rust 稳定版工具链：`rustc 1.100.1 (stable-aarch64-apple-darwin)` + `cargo`
  - 验证 macOS 本地离线中文语音：`Tingting (zh_CN)`、`Meijia (zh_TW)`、`Sinji (zh_HK)` 可用
  - 验证 Google Drive 插件账号已连接，定位 `ChatGPT` 目录用于归档
- 初始化独立 Git 仓库（`main` 分支），未修改桌面其他 Firefly 系列项目文件。

### 2. 开源技术调研
- 完成 ClassIsland（GPL-3.0）、Class-Widgets（v1 GPL-3.0 / v2 MIT）、classroom-widgets（MIT）及 CSES 课程表交换格式调研，产出 `docs/TECH_RESEARCH.md`。
- 确立**完全独立开发路线**，不 Fork 或复制任何 GPL 代码；全栈采用 MIT / Apache-2.0 / Public Domain 宽松许可依赖。

### 3. 架构搭建与核心实现
- 搭建 Rust Workspace（5 个成员：`firefly-core`、`firefly-storage`、`firefly-platform`、`firefly-server`、`firefly-class-desktop`）与 React 19 + TypeScript + Vite + Tailwind CSS v4 前端工作区。
- **SQLite 数据层**：编写完整 24 张规范化业务表迁移（`0001_initial_schema.sql`），启用 WAL 与外键约束，实现升级前自动备份与 `VACUUM INTO` 一致性快照备份；预置 44 名虚构学生、6 个小组、8 门小学学科与周一至周五样例课表、通知（含草稿与发布态）、作业、红花、听写/古诗材料与 2 条示例自动化规则。
- **实时服务与安全**：Axum HTTP + WebSocket 网关，默认仅允许本机回环访问，提供局域网远程开关、5 分钟一次性配对码与 SVG 二维码、SHA-256 哈希设备令牌与一键撤销、按接口作用域隔离的 IP 限流、指令唯一 ID 幂等去重与过期拒绝。
- **跨平台适配与桌面壳**：
  - `crates/platform` 实现 Windows Win32 全屏与希沃/PowerPoint 识别代码（`#[cfg(target_os = "windows")]`）及 Windows SAPI 5 中文语音适配，并在 macOS 提供 `osascript` 前台检测 + `/usr/bin/say` 可停止中文语音实现。
  - `apps/desktop` 集成 Tauri 2 系统托盘、关窗最小化托盘、单实例锁（`tauri-plugin-single-instance`）、开机自启接口（`tauri-plugin-autostart`）、全局快捷键（`Ctrl+Shift+F`）及真实窗口四态桥接（今日看板 / 置顶课表浮条 / 独立活动 / 隐藏）。
- **三端界面**：完成 `/screen`（学生大屏）、`/admin`（教师后台）、`/mobile`（手机遥控端）可交互原型，采用萤火暖米白 + 琥珀暖金设计语言，实现“编辑保存”与“立即上屏”彻底分离、学生大屏严格隐去未交作业名单与待听写词语。

### 4. 开发中发现并修复的真实缺陷
1. **限流桶作用域冲突**：首次端到端测试中，连续发送 11 条控制指令后调用 `/api/security/pair` 返回 429。原因为 `/api/commands` 与 `/api/security/pair` 共用了同一个按 IP 计数的限流队列。已将限流桶键改为 `(scope, IpAddr)`（区分 `"commands"` 与 `"pair"`），复测全部通过。
2. **后台侧边栏人数初始闪烁**：浏览器实测发现 `/admin` 首帧在 `students` 列表尚未返回时短暂显示 `0人`。已改为优先回退至 `dashboard.student_count`（首包即含 `44`），消除视觉闪烁。

### 5. 阶段验证结论
- 前端构建（`tsc -b && vite build`）0 报错；Vitest 单元测试 2/2 通过。
- Rust 全工作区编译（含 Tauri 2 桌面客户端）0 告警；Cargo 单元测试 5/5 通过。
- 端到端验证脚本 `tests/phase0_verify.mjs` 8/8 全部通过。
- 浏览器三端实测 0 控制台报错并保存 4 张运行截图至 `docs/screenshots/`。
- Windows 特有能力与 NSIS 安装包已做好完整适配代码与 CI 构建工作流，因当前开发机为 macOS，所有 Windows 实机项在 `docs/ACCEPTANCE.md` 中诚实标注为「待 Windows 实机验证」。


---

## 2026-12-07 · Phase 1（名单、课程表、作息、通知、倒数日与今日看板完整版）

### 1. 数据库升级与自动备份验证
- 新增迁移脚本 `crates/storage/migrations/0002_phase1_schedule_and_settings.sql`，支持全天节假日覆盖（`schedule_overrides.time_slot_id` 可空）并写入默认学期开学基准日 `term_start_date`。
- 重启 `firefly-server` 升级已有 Phase 0 数据库时，实测自动触发升级前备份：`.firefly-data/firefly_class.db.bak.20261207045743`，原 44 名虚构学生与历史数据零丢失。

### 2. 核心业务实现
- **学生名单与小组**：实现 `RosterManager` 与对应 REST API（`/api/class`、`/api/students`、`/api/students/import-csv`、`/api/students/export-csv`、`/api/groups`），通过软停用与稳定 `student_id` 确保改名、改学号、换组后红花/作业等历史记录保持完整。
- **课程表与作息引擎**：`crates/core::schedule` 升级为 `evaluate_schedule_with_term`，自动计算第 N 周与单/双周；前端 `TimetableManager` 提供全周/单周/双周网格、作息时间段、学科课前准备、临时调课与全天节假日覆盖、JSON/CSV 导入导出。
- **通知全生命周期**：扩展通知编辑、`starts_at`/`expires_at` 有效时间窗口自动过滤、置顶切换、撤回与删除，大屏仅展示已发布且在有效时间窗内的通知。
- **多倒数日与到期自动归档**：实现 `CountdownManager` 与后端 `auto_archive_expired_countdowns`，已过目标日期的倒数日自动停止倒计时并归档。
- **学生大屏外观与多显示器**：实现 `DisplayConfig`（7 项模块开关、3 套主题、标准/1366×768 一屏紧凑布局、字号缩放、目标显示器选择），并在 `apps/desktop/src/lib.rs` 接入 Tauri 2 `available_monitors()` 与目标显示器移动。

### 3. 验收测试结果
- Rust 单元测试：**7/7 通过**（含单双周/节假日调度、通知生效期、学生改名保历史、倒数日自动归档、课表 CSV 读写）。
- 前端构建（`tsc -b && vite build`）：989ms 零报错；Vitest 单元测试：**3/3 通过**。
- 端到端实测：`phase0_verify.mjs` **8/8 回归通过** + `phase1_verify.mjs` **6/6 全部通过**。
- 浏览器 1366×768 实测：0 控制台报错，紧凑版今日看板实现 1366×768 一屏零滚动完整显示，保存 4 张 Phase 1 截图至 `docs/screenshots/`。


---

## 2026-12-08 · Phase 2（红花榜完整版与作业五态登记完整版）

### 1. 数据库迁移 `0003` 与升级前自动备份
- 新增迁移脚本 `crates/storage/migrations/0003_phase2_rewards_and_homework.sql`，建立可配置奖励规则表 `reward_rules`（预置 5 条小学生常用正向规则并预留高光清单、课堂印章、许愿奖励分类）与作业收交索引。
- 启动 Phase 2 新版 `firefly-server` 升级已有 Phase 1 数据库时，自动触发升级前备份：`.firefly-data/firefly_class.db.bak.20261208135413`，无损升级至 schema v3。

### 2. 红花榜与作业登记落地
- **后端（`crates/storage/src/phase2.rs` + `crates/server/src/phase2_routes.rs`）**：实现红花批量发放、软撤销、周与学期聚合统计、奖励规则 CRUD、作业 CRUD、5MB 受控本地附件写入与防目录穿越读取接口、五态批量收交（全班/整组/多选/单人）及单名学生历史作业查询。
- **教师后台（`RewardManager.tsx` + `HomeworkManager.tsx`）**：新增顶层导航「红花榜与正向激励」与「作业发布与五态登记」，满足 2 次点击内高频发红花与批量勾作业的班务体验。
- **手机遥控端（`MobilePage.tsx`）**：新增红花规则快捷标签，并将原本只读的作业概览升级为可点击展开的实时五态收交登记面板（支持按小组筛选与一键本组/全班已交）。

### 3. 测试与验收结论
- Rust 单元测试：**9/9 通过**（0 告警）；前端构建 1.04s 0 报错，Vitest **3/3 通过**。
- 全量端到端回归与实测：`phase0_verify.mjs` (8/8) + `phase1_verify.mjs` (6/6) + `phase2_verify.mjs` (5/5) 共 **19/19 全通过**（含附件读取内容校验与路径穿越拦截 400）。
- 浏览器实测：Desktop 1366×768 后台红花榜/五态作业/单生历史与 Mobile 390×844 实时作业登记均 **0 控制台报错、无横向溢出**，已保存 3 张 Phase 2 截图至 `docs/screenshots/`。

# Changelog — Firefly Class（萤火班级）

All notable changes to this project will be documented in this file.

## [0.1.0-phase2] - 2026-12-08

### Added
- **数据库迁移 `0003_phase2_rewards_and_homework.sql`**：新增 `reward_rules` 表（内置 5 条常用小学正向规则，预留 `highlight`/`stamp`/`wish_reward` 激励分类）及作业查询索引；升级已有数据库时再次实测自动触发升级前备份（`firefly_class.db.bak.20261208135413`）。
- **红花榜完整版（`RewardManager` + `/api/rewards/*` + `/api/reward-rules`）**：
  - 支持按小组多选或按学生名单多选批量发放、一键套用奖励规则、一键软撤销；
  - 新增本周与本学期统计汇总（小组集体成果 + 仅教师后台可见的个人明细）及按对象筛选的历史流水；
  - 学生大屏坚持正向激励原则，不公示个人排名、负面评价或未获奖励名单。
- **作业发布与五态收交登记完整版（`HomeworkManager` + `/api/assignments/*` + `/api/media/assignments/*`）**：
  - 支持按日期与学科发布、编辑、删除作业，以及受控本地附件存储（`media/assignments/`，上限 5MB，严格校验防目录穿越）；
  - 支持五态收交登记（待登记/已交/未交/补交/请假）——支持单人点选、勾选多名学生批量登记、按小组一键已交、全班一键已交与备注；
  - 支持单个学生历史作业完整查询（五态统计 + 时间轴明细）；
  - 手机遥控端 `/mobile` 升级为可实时展开按小组或全班勾选五态收交，以及一键套用红花规则。
- 新增 Phase 2 Rust 单元测试（总计 9/9）、端到端验证脚本 `tests/phase2_verify.mjs`（5/5 通过），并通过 Phase 0/1/2 全量回归（19/19 通过）。

## [0.1.0-phase1] - 2026-12-07

### Added
- **数据库迁移 `0002_phase1_schedule_and_settings.sql`**：支持全天节假日覆盖（`time_slot_id` 可空）与学期基准日配置，并在实际升级 Phase 0 数据库时自动触发升级前一致性备份（`firefly_class.db.bak.*`）。
- **统一学生名单与小组管理（`RosterManager`）**：支持班级信息与班级寄语编辑、小组增改删、学生新增/编辑/软停用（保留稳定 `student_id` 不破坏红花/作业历史记录）、按学号更新与 CSV 批量导入导出。
- **完整课程表、作息、单双周与临时调课（`TimetableManager`）**：支持按开学基准日自动判定学期周次与单/双周、可视化 7×5 周课表网格（全周/单周/双周覆盖）、作息时间段维护、学科与课前准备提醒维护、单节临时调课/取消/全天节假日覆盖，以及完整 JSON / CSV 导入导出。
- **班级通知全生命周期**：支持通知标题/正文编辑、生效时间（`starts_at`）与到期时间（`expires_at`）自动过滤、置顶切换、草稿/发布/撤回/删除与历史状态筛选，保持「保存」与「立即上屏」彻底分离。
- **多倒数日与到期自动归档（`CountdownManager`）**：支持多倒数日增改删、颜色/优先级/首页常驻主推配置，过期倒数日自动停止倒计时并归档。
- **今日看板完整外观与多显示器配置（`DisplaySettingsManager` + 升级版 `ScreenPage`）**：
  - 7 项模块显示开关实时推送生效；
  - 3 套配色主题（萤火暖纸、教室高对比亮色、护眼深色模式）；
  - 新增 **1366×768 一屏无滚动紧凑布局（`compact`）**，实测零滚动完整展示全部模块；
  - 扩展 Tauri 2 桌面端多显示器枚举与目标显示器窗口移动接口。
- 新增 Phase 1 Rust 单元测试（总计 7/7）、Vitest 前端单元测试（总计 3/3）及端到端验证脚本 `tests/phase1_verify.mjs`（6/6 通过）。

## [0.1.0-phase0] - 2026-12-01

### Added
- 完成三款开源教室软件（ClassIsland、Class-Widgets、classroom-widgets）技术调研与合规边界分析（`docs/TECH_RESEARCH.md`）。
- 建立完整项目文档体系（产品规格、架构设计、数据模型、路线图、使用指南、开发日志、验收报告）。
- 搭建 Rust Workspace + Tauri 2 桌面端 + React/TypeScript/Vite/Tailwind 前端一体化工程。
- 实现 SQLite 本地持久化与 24 张完整业务表迁移（含升级前自动备份机制），内置 44 名虚构学生、6 个小组、样例周课表、通知、倒数日、作业与示例自动化规则。
- 实现内嵌 Axum HTTP API 与 WebSocket 实时状态同步服务，支持局域网远程开关、一次性配对码与二维码、设备令牌撤销、限流、指令唯一 ID 幂等与过期校验。
- 实现学生大屏（今日看板/课表浮条/课堂活动/隐藏）、教师管理后台与手机遥控端可交互原型。
- 实现跨平台系统适配层（`crates/platform`）：全屏避让检测（Windows Win32 + 希沃/PowerPoint 识别实现；macOS 活动窗口实现）、离线中文可停止语音播报（Windows SAPI 5 实现；macOS `say` Tingting 实测）。
- 实现 Tauri 2 系统托盘、关窗最小化到托盘、单实例锁、全局快捷键、开机自启接口以及防过期补播的自动弹出/定时收起调度器。
- 配置 Windows NSIS 安装包构建链路（`tauri.conf.json` + GitHub Actions Windows 构建工作流 + `cargo-xwin` 交叉编译说明）与 Windows 实机验收清单。

# Changelog — Firefly Class（萤火班级）

All notable changes to this project will be documented in this file.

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

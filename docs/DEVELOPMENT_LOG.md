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

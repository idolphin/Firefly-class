# Firefly Class（萤火班级）V0.1 — 系统架构设计

## 1. 架构总览

Firefly Class 采用**单机一体化进程架构（Single-Binary Local-First Architecture）**：教室电脑仅安装一个桌面程序，启动后在用户交互式会话内同时运行：

1. **Tauri 2 桌面宿主（`apps/desktop`）**：管理学生大屏窗口（全屏看板 / 浮条 / 课堂活动 / 隐藏）、系统托盘、全局快捷键、单实例锁与开机自启。
2. **Rust 领域与存储层（`crates/core` + `crates/storage`）**：统一的业务状态机、课程作息计算器、自动化规则评估器、SQLite 持久化与迁移管理。
3. **内嵌本地 HTTP + WebSocket 网关（`crates/server`）**：基于 Axum 提供 REST API、WebSocket 实时事件总线与静态前端资源托管（供教室本机浏览器、办公电脑浏览器与手机浏览器直接访问）。
4. **跨平台系统适配层（`crates/platform`）**：隔离 Windows 与 macOS 的底层系统能力（前台全屏窗口检测、离线中文语音合成与停止控制、显示器信息）。
5. **统一 Web 前端（`apps/web`）**：React + TypeScript + Vite + Tailwind CSS，按路由隔离三种界面：
   - `/screen`（学生大屏，运行于 Tauri 桌面窗口或本机调试）
   - `/admin`（教师管理后台）
   - `/mobile`（手机遥控端）

```mermaid
flowchart LR
    subgraph ClassroomPC["教室电脑（单进程 Tauri 2 应用）"]
        ScreenUI["学生大屏 WebView (/screen)"]
        TauriHost["Tauri 2 宿主\n托盘 / 窗口 / 快捷键 / 单实例"]
        Core["crates/core\n业务状态 / 课表调度 / 自动化"]
        Storage["crates/storage\nSQLite + 迁移 + 快照备份"]
        Platform["crates/platform\n全屏检测 / SAPI(Win) / say(macOS)"]
        Server["crates/server\nAxum HTTP + WebSocket"]
        ScreenUI <-->|Tauri IPC / WS| TauriHost
        TauriHost <--> Core
        Server <--> Core
        Core <--> Storage
        Core <--> Platform
    end

    AdminBrowser["教师电脑浏览器 (/admin)"] <-->|局域网 HTTP + WS + Token| Server
    MobileBrowser["手机浏览器 (/mobile)\nAndroid Chrome / iOS Safari"] <-->|扫码配对 + Token + WS| Server
```

## 2. 安全边界与权限隔离

1. **Tauri 原生权限严格仅限本机桌面窗口**：
   - Tauri 窗口只加载受信任的本地打包资源（生产态）或本机 devUrl；远程浏览器（教师电脑/手机）通过独立 Axum HTTP/WS 服务访问，**完全无法接触 Tauri IPC 或原生系统权限**。
2. **默认仅本机监听（`127.0.0.1`），远程开关受控**：
   - 系统配置项 `remote_access_enabled` 控制是否允许非回环地址访问 API 与遥控端；默认关闭，由教师在教室电脑主动开启（开发验证模式可由教师显式开启并随时一键关闭）。
3. **一次性短时配对码 + 设备令牌（Bearer Token）**：
   - 教师端生成 5 分钟有效、一次性使用的配对码与配对二维码。
   - 手机扫码或输入配对码换取设备专属随机 Token（数据库仅存储 SHA-256 哈希，不存明文），并记录设备名称、User-Agent 与最后活跃时间，随时可一键撤销授权。
4. **限流与防重放/幂等**：
   - 配对接口与认证失败实施按来源 IP 的滑动窗口限流。
   - 遥控指令携带唯一 `command_id`、有效期 `expires_at` 和 `issued_at`；服务端执行幂等去重与过期拒绝，断线重连只同步最新状态快照，不补播历史播报指令。
5. **生产传输加密规划**：
   - 局域网 Phase 0 先验证 HTTP/WS 直连可达性与校园网 VLAN/AP 隔离情况；Phase 4 提供局域网自签/校内可信 TLS（HTTPS/WSS）或校园内网受控网关方案，不将未保护后台暴露至公网。

## 3. 实时同步与控制闭环

```mermaid
sequenceDiagram
    participant Phone as 手机遥控端
    participant Server as Axum Server
    participant Core as Core Engine
    participant Desktop as Tauri 桌面窗口

    Phone->>Server: POST /api/commands (command_id, action, expires_at) + Bearer Token
    Server->>Core: 校验 Token / 幂等 / 过期时间
    Core->>Desktop: 派发窗口/语音/模式执行指令 (Sync Result Channel)
    Desktop-->>Core: 返回真实执行结果 (applied / deferred_by_fullscreen / shown_without_focus / error)
    Core->>Server: 持久化操作日志 + 广播 WS state_snapshot
    Server-->>Phone: HTTP 200 返回真实 CommandResult
    Server-->>Desktop: WS 推送最新 ScreenState
```

**关键保证**：手机端只有在收到服务端确认的真实执行结果后才显示“已生效”；如果因为全屏授课避让、免打扰或 Windows 前台激活限制未完全生效，服务端如实返回状态码与说明文本。

## 4. 模块与目录结构

```text
Firefly Class/
├── Cargo.toml                 # Rust Workspace
├── package.json               # 前端工作区与统一脚本
├── apps/
│   ├── web/                   # 共用 React + TS + Vite + Tailwind 界面
│   └── desktop/               # Tauri 2 桌面客户端（src-tauri 角色）
├── crates/
│   ├── core/                  # 领域模型、课表调度器、命令/自动化逻辑
│   ├── storage/               # SQLite 连接、版本化迁移、种子数据、备份
│   ├── platform/              # Windows / macOS 平台适配（全屏检测、离线语音）
│   └── server/                # Axum 本地 HTTP API + WebSocket + 静态托管
├── docs/                      # 需求、调研、架构、数据模型、验收与日志文档
├── tests/                     # 集成测试与端到端验证脚本
└── release/                   # Phase 阶段归档包与构建说明
```

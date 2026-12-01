# Firefly Class（萤火班级）V0.1 — 部署与使用指南

## 1. 运行环境要求

- **目标教室电脑（正式版）**：Windows 10 x64（1809 及以上，建议保持系统安全更新），Intel Core i3-6100 / 8GB RAM 及以上，已安装 Microsoft Edge WebView2 Runtime（NSIS 安装包会自动检查）。
- **开发与预览环境（Phase 0 当前验证环境）**：macOS Apple Silicon / Intel 或 Windows 10/11 x64，需 Rust 稳定版工具链与 Node.js 20+。
- **教师手机遥控端**：无需安装 App，使用 Android Chrome 或 iOS Safari 访问教室电脑局域网地址即可。

## 2. 启动方式

### 方式一：启动 Tauri 2 桌面客户端（推荐，含大屏窗口与系统托盘）

```bash
npm install
npm run desktop:dev
```

启动后将同时：
1. 在系统托盘常驻「萤火班级」图标，关闭大屏窗口不会退出后台服务。
2. 启动内嵌本地 HTTP + WebSocket 服务（默认端口 `47820`）。
3. 打开学生大屏窗口（默认显示「今日看板」，可通过托盘、快捷键 `Cmd/Ctrl+Shift+F` 或手机遥控随时切换）。

### 方式二：仅启动本地后端与 Web 预览（适合服务器或无桌面测试）

```bash
npm run build:web
cargo run -p firefly-server
```

## 3. 访问三种界面

| 界面 | 本机地址 | 局域网地址（开启远程后） |
| --- | --- | --- |
| 学生大屏 | `http://127.0.0.1:47820/screen` | 仅建议在教室大屏本地打开 |
| 教师管理后台 | `http://127.0.0.1:47820/admin` | `http://<教室IP>:47820/admin` |
| 手机遥控端 | `http://127.0.0.1:47820/mobile` | `http://<教室IP>:47820/mobile` |

## 4. 手机扫码配对与遥控步骤

1. 在教室电脑进入教师后台 `http://127.0.0.1:47820/admin` → **连接与安全**。
2. 打开 **「允许局域网远程访问」** 开关（默认关闭，仅在经学校许可的教室局域网开启）。
3. 点击 **「生成配对二维码」**，生成 5 分钟有效的一次性配对码。
4. 用教师手机（连接同一教室 Wi-Fi/局域网）扫码打开链接，自动绑定设备令牌并进入手机遥控首页。
5. 若教室 Wi-Fi 开启了 **AP 客户端隔离** 或教师 Wi-Fi 与教室有线网处于 **不同 VLAN**，手机将无法直连教室电脑；请勿私自改动学校网络设备，记录网络现象并在 Phase 4 评估校内合规中转方案。

## 5. 数据目录与安全说明

- 默认数据目录：
  - macOS：`~/Library/Application Support/com.firefly.class/`（或通过 `FIREFLY_DATA_DIR` 环境变量指定）
  - Windows：`%LOCALAPPDATA%\com.firefly.class\`
- 升级安装默认保留 SQLite 数据库（`firefly_class.db`）与 `media/` 目录。
- 所有教师编辑操作采用 **「保存」与「立即上屏」分离** 机制，修改草稿不会在未经确认时打断课堂大屏。

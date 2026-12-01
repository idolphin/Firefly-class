# Firefly Class（萤火班级）V0.1

> 温暖、轻量、本地优先的小学班级管理与教室大屏协同软件（Firefly 系列独立应用）。

## 项目愿景

让教室里的关键信息清晰可见，让老师用手机就能从容掌控教室大屏与课堂常规，让重复班务按作息自动运转——不依赖云端账户、不依赖外部 AI、不绑定互联网，专为配置有限的教室 Windows 电脑打造。

## 当前阶段：Phase 0（技术验证与可交互原型）

- **本地一体化后端**：Rust + Axum HTTP/WebSocket + SQLite（WAL 模式，24 张完整业务表结构 + 44 名虚构学生与样例课表）。
- **Tauri 2 桌面客户端**：系统托盘、单实例运行、开机自启接口、全局快捷键、全屏看板/桌面课表浮条/课堂活动/隐藏四态切换。
- **三端隔离界面**：
  - 学生大屏：`/screen`（全屏今日看板、桌面课表浮条、课堂活动预览、完全隐藏）
  - 教师管理后台：`/admin`（通知/作业/课表/红花/44人学生名单/自动化规则/设备配对与系统诊断）
  - 手机遥控端：`/mobile`（连接状态、大屏四态切换、本节免打扰、小喇叭播报与停止、听写/朗读/背诵活动联动、快捷发红花）
- **关键技术原型**：
  - 局域网远程访问开关 + 短时一次性配对码与二维码 + Bearer Token 鉴权 + 限流 + 指令幂等与过期校验。
  - 全屏授课应用检测与自动避让原型（Windows `SHQueryUserNotificationState` + `GetForegroundWindow` + 希沃/PowerPoint 识别；macOS 活动应用查询）。
  - 中文离线可停止语音播报（Windows SAPI 5 适配层 + macOS `say` Tingting 实测验证）。
  - 自动弹出与定时收起规则调度器（防休眠/重启后补播过期规则）。

## 快速启动

### 1. 启动 Web + 本地后端开发预览

```bash
# 安装前端依赖
npm install

# 方式 A：启动完整 Tauri 2 桌面客户端（自动启动内嵌 Axum/WS 本地服务与桌面大屏窗口）
npm run desktop:dev

# 方式 B：独立启动本地后端服务（含托管构建后的前端静态页）
npm run build:web
cargo run -p firefly-server
```

默认本机访问地址：
- 教师管理后台：`http://127.0.0.1:47820/admin`
- 学生大屏预览：`http://127.0.0.1:47820/screen`
- 手机遥控端（开启局域网远程访问后）：`http://<教室电脑局域网IP>:47820/mobile`

## 项目文档

- [产品规格说明书](docs/PRODUCT_SPEC.md)
- [开源技术调研报告](docs/TECH_RESEARCH.md)
- [系统架构设计](docs/ARCHITECTURE.md)
- [数据模型设计](docs/DATA_MODEL.md)
- [分阶段开发路线图](docs/ROADMAP.md)
- [开发日志](docs/DEVELOPMENT_LOG.md)
- [验收与测试报告](docs/ACCEPTANCE.md)
- [部署与使用指南](docs/USER_GUIDE.md)
- [版本变更记录](CHANGELOG.md)

## 许可证说明

本项目为独立开发项目，核心依赖均采用 MIT / Apache-2.0 / Public Domain 等宽松开源许可证，未 Fork 或复制任何 GPL 开源项目代码。

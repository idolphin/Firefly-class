# Firefly Class（萤火班级）V0.1 — Phase 0 验收与测试报告

> 测试日期：2026-12-01  
> 测试环境：macOS Darwin 24.5.0 (Apple Silicon arm64) · Rust 1.100.1 · Node v26.10.0  
> 验收原则：实测为准，绝不以 macOS 预览或模拟结果替代 Windows 实机验收。

---

## 1. 自动化测试结果汇总

| 测试套件 | 执行命令 | 结果 | 覆盖内容 |
| --- | --- | --- | --- |
| **前端类型与构建** | `npm run build:web` | ✅ 通过（0 报错，752ms） | TypeScript 严格检查、Vite 生产包（JS 114.5KB gzip / CSS 6.6KB gzip） |
| **前端单元测试** | `npm run test:web` | ✅ 2/2 通过 | 学生大屏隐去未交作业统计与名单；听写模式未公布前隐藏待听写词语 |
| **Rust 工作区编译** | `cargo build --workspace --offline` | ✅ 通过（0 告警） | `firefly-core`、`firefly-storage`、`firefly-platform`、`firefly-server`、`firefly-class-desktop`（Tauri 2 桌面客户端） |
| **Rust 单元测试** | `cargo test --workspace --offline` | ✅ 5/5 通过 | 课表作息与调课计算、自动化防过期补播、SQLite 44人种子与重启持久化、离线中文语音探测、指令幂等/过期/全屏避让/一次性配对 |
| **端到端集成实测** | `node tests/phase0_verify.mjs` | ✅ 8/8 通过 | Health API、44人6小组、WebSocket 实时四态切换、希沃全屏避让与自动恢复规则、幂等与过期校验、Tingting 离线中文语音播报与立即停止、一次性配对与撤销、SQLite `VACUUM INTO` 备份 |
| **浏览器三端核验** | 内置浏览器访问 `/screen` `/admin` `/mobile` | ✅ 0 控制台报错 | 1366×768 桌面大屏与后台、390×844 手机遥控、真实 SVG 二维码生成、服务端回执展示 |

---

## 2. Phase 0 功能完成度与验证矩阵

| 编号 | 验证项 | macOS 开发机实测状态 | Windows 10 x64 实机状态 | 说明 |
| --- | --- | --- | --- | --- |
| 1 | 项目目录、Git 仓库与 10 份完整文档 | ✅ 已完成并验证 | 跨平台通用 | 独立于其他 Firefly 项目 |
| 2 | 三款开源项目调研与许可证结论 | ✅ 已完成 | 跨平台通用 | 详见 `docs/TECH_RESEARCH.md` |
| 3 | Tauri 2 桌面程序编译 + Web 预览 | ✅ 已编译（`target/debug/firefly-class-desktop`） | ⏳ 待 Windows 构建验收 | macOS 下可本地运行桌面壳与服务 |
| 4 | 今日看板 / 教师后台 / 手机遥控原型 | ✅ 已实测并截图 | ⏳ 待教室大屏(1366×768 / 1920×1080)实测 | 见 `docs/screenshots/` |
| 5 | SQLite 24表迁移、44名虚构学生与重启持久化 | ✅ 已通过单测与快照验证 | ⏳ 待 Win10 目录权限实测 | 不含真实学生数据 |
| 6 | WebSocket 实时控制与服务端真实回执 | ✅ 已实测（四态同步） | ⏳ 待教室真实局域网手机实测 | 含 VLAN/AP 隔离排查说明 |
| 7 | 系统托盘、关窗隐藏、单实例、开机自启接口 | ✅ 已完成代码集成并编译通过 | ⏳ 待 Windows 托盘与 `HKCU\Run` 实测 | 使用 Tauri 2 官方插件 |
| 8 | 全屏避让机制（希沃 / PowerPoint） | ✅ 策略逻辑与模拟全屏避让已验证 | ⏳ **待 Windows 实机验证** | 已编写 `SHQueryUserNotificationState` + `GetForegroundWindow` + 希沃/PPT识别代码 |
| 9 | 离线中文语音与立即停止 | ✅ macOS `Tingting zh_CN` 实测可播可停 | ⏳ **待 Windows SAPI 5 实机验证** | 已编写 Windows `System.Speech` 中文语音探测与可停止子进程实现 |
| 10 | 自动弹出、定时恢复与防过期补播规则 | ✅ 单测 + 端到端实测通过 | ⏳ 待 Windows 休眠恢复实测 | 严格 60 秒窗口，绝不补播过期规则 |
| 11 | Windows NSIS 安装包构建路线 | ⚠️ **构建配置已完成，受限于 macOS 环境未产出 `.exe`** | ⏳ 需 Windows 构建机或 GitHub Actions 生成 | 已配置 `tauri.conf.json` + `.github/workflows/windows-build.yml` |

---

## 3. Windows 安装包构建路线与当前阻塞说明

### 已完成的构建配置
1. `apps/desktop/tauri.conf.json` 已配置 NSIS 安装包目标：
   - 简体中文安装界面（`languages: ["SimpChinese", "English"]`）
   - 当前用户安装模式（`installMode: "currentUser"`，无需管理员修改教室系统组件）
   - WebView2 运行环境检测与内嵌引导（`webviewInstallMode: { type: "embedBootstrapper" }`）
   - 升级安装默认保留 `%LOCALAPPDATA%\com.firefly.class\` 下的数据库与附件
2. `.github/workflows/windows-build.yml` 已就绪：推送 Tag 或手动触发即可在官方 `windows-latest` Runner 上生成：
   - `Firefly-Class-Windows-x64-Setup.exe`
   - `Firefly-Class-Windows-x64-Portable.zip`
   - `SHA256SUMS.txt`

### 当前环境（macOS）阻塞说明（诚实记录）
- 本机为 `macOS arm64`，未安装 Windows MSVC SDK、`makensis`（NSIS）与 `llvm`/`cargo-xwin`，且 Tauri 官方强烈建议生产 Windows 安装包在原生 Windows 10/11 或 GitHub Actions `windows-latest` 环境生成并实机检验。
- 因此 Phase 0 **未在 macOS 上强行产出未经验证的 `.exe`**；待推送 GitHub 仓库触发 Actions 或接入教室/办公 Windows 电脑后，即可一键构建并在实机验收。

---

## 4. Windows 10 x64 教室实机验收清单（待 Phase 5 / 真机阶段逐项打勾）

> 目标机参考：Intel Core i3-6100 · 8GB RAM · 已授权 Windows 10 x64 · 希沃白板 + PowerPoint

- [ ] **安装与环境**：运行 `Firefly-Class-Windows-x64-Setup.exe`，验证未装 WebView2 时的检查/引导提示，确认不修改防火墙或系统策略。
- [ ] **开机自启与托盘**：重启登录教师账号后自动运行进入系统托盘；点击主窗口右上角“×”进入托盘不退出后台；二次双击桌面图标仅唤醒原实例（单实例生效）。
- [ ] **希沃与 PowerPoint 全屏避让**：
  - 打开 PowerPoint 全屏放映（`F5`），触发定时自动弹出规则 → 必须返回 `deferred_by_fullscreen` 且不遮挡 PPT。
  - 打开希沃白板进入授课全屏模式，触发定时自动弹出规则 → 必须避让不抢焦点。
  - 希沃仅停留在桌面常驻小工具栏时 → 不得误判为全屏导致全天无法自动弹出。
  - 全屏授课中教师手机主动点击「立即上屏」→ 校验实际行为及回执（如 Windows 拒绝抢前台则应返回 `shown_without_focus`）。
- [ ] **Windows SAPI 5 中文语音**：确认识别系统已安装中文语音（如 `Microsoft Huihui Desktop` / `Microsoft Yaoyao`），测试播报与中途立即停止；移除/无中文语音时界面给出清晰提示。
- [ ] **校园局域网手机实测**：用教师 Android Chrome 和 iOS Safari 扫描配对二维码，实测指令往返耗时 < 1 秒；若存在校园网 VLAN 隔离或 Wi-Fi AP 客户端隔离，记录具体网络拓扑与阻塞现象（不得擅改校园网络配置）。
- [ ] **低配资源实测（含全部 WebView2 子进程）**：
  - 使用任务管理器/性能监视器统计主进程 + 全部 `msedgewebview2.exe` 工作集总和。
  - 实测并记录后台隐藏态 CPU（目标 < 1%）与总内存（目标 ≤ 150MB）。
  - 实测并记录大屏显示态总内存（目标 ≤ 300MB），及与希沃/PPT 并存运行 1 个工作日的稳定性。

---

## 5. 运行截图索引

- 学生大屏今日看板（1366×768）：`docs/screenshots/screen_today_board.png`
- 教师管理后台总控（1366×768）：`docs/screenshots/admin_overview.png`
- 手机配对一次性二维码与安全设置：`docs/screenshots/admin_security_qr.png`
- 手机遥控端与服务端真实回执（390×844）：`docs/screenshots/mobile_remote.png`

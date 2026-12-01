# Firefly Class（萤火班级）V0.1 — 开源技术调研报告

> 调研日期：2026-12-01  
> 调研目标：在独立开发 Firefly Class 之前，系统分析三款代表性开源教室/课堂辅助软件的架构设计、Windows 兼容性、全屏避让机制与开源许可证边界，指导本项目的独立技术路线。

---

## 1. 调研对象总览

| 项目 | 仓库地址 | 技术栈 | 开源许可证 | 核心定位 |
| --- | --- | --- | --- | --- |
| **ClassIsland** | `ClassIsland/ClassIsland` | C# / .NET 8 + Avalonia UI（早期 WPF） | **GPL-3.0** | 教室大屏“灵动岛”式课表浮条、作息提醒与插件平台 |
| **Class-Widgets** | `Class-Widgets/Class-Widgets` | v1：Python + PyQt5 + PyQt-Fluent-Widgets<br>v2：Python + PySide6/QML + SDK | v1：**GPL-3.0**<br>v2：**MIT**（含 SDK） | 中文校园桌面课表浮条、倒计时、预备铃与插件生态 |
| **classroom-widgets** | `tinkertanker/classroom-widgets` | React + TypeScript + WebView2 桌面端 | **MIT** | 课堂教学实时工具箱（计时器、投票、随机点名、投影小窗） |

---

## 2. 六大重点研究维度分析

### 2.1 课程表数据结构与作息调度机制

1. **ClassIsland 的“三层解耦”模型（强烈推荐借鉴其思想）**
   - 将 **学科定义（Subjects）**、**时间表模板（TimeLayouts / TimeSlots）**、**课表方案（ClassPlans / TimetableEntries）** 三层分离。
   - 支持单双周/多周轮换规则、调课覆盖（单日临时课表或单节替换）、特殊作息（如雨天/运动会/半天课）。
   - 社区形成了 **CSES（Class Schedule Exchange Schema，课程表交换标准）**，采用 YAML/JSON 描述学科、课表与作息，支持在 ClassIsland、Class-Widgets 等软件间互通。
2. **Class-Widgets 的周课表与预备铃机制**
   - 区分“上课”“课间”“预备铃（课前 N 分钟）”“放学”状态，支持为不同学科配置课前准备提示。
3. **Firefly Class 选型结论**
   - 在 SQLite 中采用 `subjects`、`time_slots`、`timetable_entries`、`schedule_overrides` 四表解耦设计，均预留 `class_id`。
   - 调度器以纯函数（`crates/core::schedule`）实现，输入当前本地时间即可确定性计算：`current_slot`、`next_slot`、`phase`（课前 / 上课中 / 课间 / 放学 / 休假）与剩余分钟数，方便单元测试并确保断网离线稳定运行。
   - 导入导出兼容标准 JSON/CSV，后续 Phase 1 可平滑支持 CSES YAML 导入。

### 2.2 桌面浮条、系统托盘和开机自动运行机制

1. **桌面浮条（Floating Bar）**
   - ClassIsland / Class-Widgets 均采用无边框（`decorations: false`）、透明或圆角卡片背景、可置顶（`always_on_top`）且不占任务栏（`skip_taskbar: true`）的轻量窗口。
   - 在 Firefly Class 中，学生大屏需要支持 4 种模式：`today_board`（全屏今日看板）、`floating_bar`（顶部/侧边课表浮条）、`activity`（听写/朗读/背诵独立课堂活动）、`hidden`（完全隐藏回托盘）。通过 Tauri 2 动态调整窗口几何尺寸、全屏状态、置顶与任务栏显示即可一套窗口复用，降低额外 WebView2 进程开销。
2. **系统托盘与单实例**
   - 关闭主窗口拦截 `CloseRequested` 事件，改为隐藏窗口进入系统托盘，避免误触右上角“×”导致后台提醒与手机遥控中断。
   - 使用 `tauri-plugin-single-instance` 确保教室电脑仅运行一个实例；二次启动时唤醒已有窗口或提示已在托盘运行。
3. **开机自启动**
   - 在交互式桌面用户会话中通过 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`（`tauri-plugin-autostart`）实现用户登录后自动启动，**无需管理员权限，也不使用 Windows Service**（Windows Service 运行在 Session 0，无法直接显示桌面 UI）。

### 2.3 希沃白板、PowerPoint 等全屏应用的检测与避让

1. **业界通用方案（参考 ClassIsland 规则引擎与 Windows Win32 实践）**
   - **第一层（系统状态）**：调用 `SHQueryUserNotificationState` 查询 `QUNS_BUSY` / `QUNS_RUNNING_D3D_FULL_SCREEN` / `QUNS_PRESENTATION_MODE`。
   - **第二层（窗口几何与进程匹配）**：调用 `GetForegroundWindow()` → `GetWindowRect()` → `MonitorFromWindow()` + `GetMonitorInfoW()` 比对窗口矩形是否覆盖目标显示器（加入 ±4px 容差，兼容无边框白板与 DPI 缩放），同时排除 `Progman` / `WorkerW`（Windows 桌面外壳）与 `Shell_TrayWnd`（任务栏）以及本应用自身 PID。
   - **第三层（教育软件特征识别）**：通过 `GetWindowThreadProcessId` + `QueryFullProcessImageNameW` 识别常见授课软件：
     - PowerPoint 幻灯片放映：进程 `POWERPNT.EXE`，放映窗口类名 `screenClass` 或全屏几何尺寸。
     - 希沃白板 / 希沃授课助手：进程名包含 `EasiNote`、`Seewo`、`SeewoService`、`SeewoLink` 等（注意：希沃常驻悬浮工具栏本身不是全屏窗口，必须结合窗口覆盖面积判断，防止误判常驻小工具栏导致全天无法弹窗）。
2. **避让原则与安全边界**
   - 检测到全屏授课应用时，**暂停自动弹出规则**（返回 `deferred_by_fullscreen` 状态并记录日志），不抢占焦点。
   - **严禁**结束教学软件进程、注入钩子或模拟高权限输入抢前台。
   - 教师在手机遥控端主动点击“立即上屏”时，系统尝试调用 `show()` / `set_focus()`；若 Windows 拒绝前台激活（受 `LockSetForegroundWindow` 限制），需向手机端诚实返回实际结果（如 `shown_without_focus`），并保留托盘/快捷键手动调出方案。

### 2.4 提醒事件与自动化规则

1. **ClassIsland 规则引擎启示**
   - 将“触发器（Trigger）”“条件（Condition，如全屏避让、免打扰）”“动作（Action，如切换显示模式、小喇叭播报）”“持续时间与恢复策略”分离。
2. **Firefly Class 自动化防抖与防过期补播机制**
   - 自动化调度器每秒（低功耗 `tokio::time::interval(Duration::from_secs(1))`）检查启用中的规则。
   - **防过期补播（关键要求）**：维护 `last_checked_at` 与 `fired_keys`（规则 ID + 日期 + 触发分钟）。若电脑休眠恢复、系统重启或断网重连，调度窗口仅匹配“当前时刻 ±60 秒内”的触发点，绝不补播 5 分钟前或几小时前已过期的课前提醒或播报。
   - **自动恢复**：记录弹出前的显示模式（如 `floating_bar` 或 `hidden`），倒计时结束后自动恢复原状态（或配置回到今日看板）。

### 2.5 Windows 低配置设备（i3-6100 / 8GB / Win10 x64）兼容性

1. **三类技术路线对比**
   - **Python + PyQt（Class-Widgets）**：打包体积与内存常在 150~250MB，且内置 Python 解释器冷启动偏慢，缺乏原生高性能异步 HTTP/WS 网关。
   - **.NET 8 + Avalonia（ClassIsland）**：Windows 桌面渲染性能优秀，但在 Web 端（教师电脑浏览器后台 + Android/iOS 手机遥控端）无法直接复用 UI 组件，需要维护两套前端。
   - **Tauri 2 + Rust + WebView2 + React（Firefly Class 选定）**：
     - 后端（Rust + Axum + SQLite + 调度器）原生编译，常驻内存极低（通常 15~35MB），CPU 空闲接近 0%。
     - 桌面端复用 Windows 10/11 系统级 Microsoft Edge WebView2，**无需打包 Chromium（相比 Electron 节省 ~150MB 体积和显著内存）**。
     - 同一套 React + Tailwind 界面代码同时服务桌面大屏、本机/办公电脑教师后台和手机遥控端，单机一体化安装，无需 Node.js / Python / Docker。
     - **内存优化关键点**：在目标机验收时必须统计“主进程 + 所有 `msedgewebview2.exe` 子进程”的工作集总和；隐藏到托盘时尽量保持单窗口轻量化、避免后台高帧率动画与重型 DOM 渲染。
2. **Windows 7 → Windows 10 升级说明**
   - Tauri 2 + WebView2 官方完整支持 Windows 10 x64（1809+）及 Windows 11；Windows 7 已停止安全支持且现代 WebView2 运行时不再更新。项目明确以升级后的 **Windows 10 x64** 为正式运行与验收平台。

### 2.6 开源许可证与合规复用策略

| 项目 | 许可证 | 合规结论 |
| --- | --- | --- |
| ClassIsland | GPL-3.0（强传染性） | **禁止直接复制代码或 Fork**，仅借鉴公开架构思想与 CSES 交换格式理念。 |
| Class-Widgets v1 | GPL-3.0（强传染性） | **禁止直接复制代码**。 |
| Class-Widgets v2 | MIT | 允许合规参考，但技术栈（Python/Qt）与本项目不同，不直接引入代码。 |
| classroom-widgets | MIT | 允许参考 React 课堂组件交互思路，但 Firefly Class 采用独立设计与实现。 |
| Firefly Class 核心依赖 | MIT / Apache-2.0（Tauri 2、Rust、Axum、SQLite Public Domain、React、Tailwind） | 全部选用宽松许可证依赖，确保未来开源或校内分发无 GPL 传染风险。 |

---

## 3. 调研结论与最终技术选型

1. **路线确认**：采用**完全独立开发路线**，不 Fork 上述任何项目。
2. **架构定型**：
   - 桌面壳与系统能力：**Tauri 2 + Rust**
   - 本地持久化：**SQLite（`rusqlite` bundled，无需外部数据库）**
   - 本地与局域网服务：**Axum HTTP + WebSocket（同进程内嵌）**
   - 前端界面：**React 19 + TypeScript + Vite + Tailwind CSS v4**
   - 离线语音：**Windows SAPI 5（COM `ISpVoice` / PowerShell 降级校验）**，macOS 开发预览期使用系统 `say`（Tingting `zh_CN`）适配层。
   - Windows 安装包：**NSIS (`Firefly-Class-Windows-x64-Setup.exe`)**，配置 `webviewInstallMode` 检测/引导 WebView2 运行环境，升级默认保留用户数据目录。

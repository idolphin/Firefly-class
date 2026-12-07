use chrono::Utc;
use firefly_core::{CommandRequest, CommandStatus, ControlAction, DisplayMode, MonitorDescriptor};
use firefly_server::{start_server, AppEngine, WindowApplyOutcome, WindowBridge, DEFAULT_PORT};
use firefly_storage::Storage;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Size, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartManagerExt};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use uuid::Uuid;

struct TauriWindowBridge {
    app: AppHandle,
}

impl WindowBridge for TauriWindowBridge {
    fn apply_mode(&self, mode: DisplayMode, force_focus: bool) -> WindowApplyOutcome {
        let Some(win) = self.app.get_webview_window("screen") else {
            return WindowApplyOutcome {
                status: CommandStatus::Error,
                message: "未找到大屏桌面窗口句柄".to_string(),
            };
        };

        let result = match mode {
            DisplayMode::Hidden => {
                let _ = win.set_always_on_top(false);
                let _ = win.set_fullscreen(false);
                win.hide()
                    .map(|_| (CommandStatus::Applied, "桌面大屏窗口已隐藏至系统托盘".to_string()))
            }
            DisplayMode::FloatingBar => {
                let _ = win.set_fullscreen(false);
                let _ = win.set_decorations(false);
                let _ = win.set_always_on_top(true);
                let _ = win.set_size(Size::Logical(LogicalSize::new(920.0, 88.0)));
                if let Ok(Some(mon)) = win.current_monitor() {
                    let scale = mon.scale_factor();
                    let mon_w = mon.size().width as f64 / scale;
                    let x = ((mon_w - 920.0) / 2.0).max(16.0);
                    let _ = win.set_position(tauri::Position::Logical(LogicalPosition::new(x, 16.0)));
                }
                win.show()
                    .map(|_| (CommandStatus::Applied, "已切换为置顶桌面课表浮条".to_string()))
            }
            DisplayMode::TodayBoard | DisplayMode::Activity => {
                let _ = win.set_decorations(true);
                let _ = win.set_always_on_top(false);
                let _ = win.set_size(Size::Logical(LogicalSize::new(1280.0, 760.0)));
                let _ = win.center();
                let show_res = win.show();
                let focus_ok = if force_focus {
                    win.set_focus().is_ok()
                } else {
                    true
                };
                show_res.map(|_| {
                    if force_focus && !focus_ok {
                        (
                            CommandStatus::ShownWithoutFocus,
                            "窗口已显示，但系统拒绝强制抢占前台焦点，请通过托盘或快捷键切换".to_string(),
                        )
                    } else {
                        (
                            CommandStatus::Applied,
                            if mode == DisplayMode::Activity {
                                "桌面大屏已切换至独立课堂活动界面".to_string()
                            } else {
                                "桌面大屏已切换至今日看板".to_string()
                            },
                        )
                    }
                })
            }
        };

        match result {
            Ok((status, message)) => WindowApplyOutcome { status, message },
            Err(e) => WindowApplyOutcome {
                status: CommandStatus::Error,
                message: format!("桌面窗口操作失败：{}", e),
            },
        }
    }

    fn is_desktop_host(&self) -> bool {
        true
    }

    fn autostart_status(&self) -> Option<bool> {
        self.app.autolaunch().is_enabled().ok()
    }

    fn set_autostart(&self, enabled: bool) -> anyhow::Result<bool> {
        if enabled {
            self.app
                .autolaunch()
                .enable()
                .map_err(|e| anyhow::anyhow!("启用开机自启动失败: {e}"))?;
        } else {
            self.app
                .autolaunch()
                .disable()
                .map_err(|e| anyhow::anyhow!("关闭开机自启动失败: {e}"))?;
        }
        Ok(self.app.autolaunch().is_enabled().unwrap_or(enabled))
    }

    fn list_monitors(&self) -> Vec<MonitorDescriptor> {
        let Some(win) = self.app.get_webview_window("screen") else {
            return vec![];
        };
        let primary_name = win
            .primary_monitor()
            .ok()
            .flatten()
            .and_then(|m| m.name().cloned());
        let Ok(monitors) = win.available_monitors() else {
            return vec![];
        };
        monitors
            .into_iter()
            .enumerate()
            .map(|(idx, m)| {
                let name = m
                    .name()
                    .cloned()
                    .unwrap_or_else(|| format!("显示器 {}", idx + 1));
                let is_primary = primary_name.as_deref() == Some(name.as_str()) || idx == 0;
                MonitorDescriptor {
                    id: if is_primary {
                        "primary".to_string()
                    } else {
                        format!("monitor:{}", idx)
                    },
                    name,
                    width: m.size().width,
                    height: m.size().height,
                    is_primary,
                }
            })
            .collect()
    }

    fn apply_target_display(&self, target_display: &str) -> String {
        let Some(win) = self.app.get_webview_window("screen") else {
            return "未找到桌面窗口".to_string();
        };
        let target_mon = if target_display == "primary" {
            win.primary_monitor().ok().flatten()
        } else if let Some(idx_str) = target_display.strip_prefix("monitor:") {
            idx_str
                .parse::<usize>()
                .ok()
                .and_then(|idx| win.available_monitors().ok().and_then(|mut list| if idx < list.len() { Some(list.remove(idx)) } else { None }))
        } else {
            win.primary_monitor().ok().flatten()
        };

        if let Some(mon) = target_mon {
            let pos = mon.position();
            let _ = win.set_position(tauri::Position::Physical(PhysicalPosition::new(
                pos.x + 24,
                pos.y + 24,
            )));
            let label = mon
                .name()
                .cloned()
                .unwrap_or_else(|| target_display.to_string());
            format!("已移动大屏窗口至显示器 {} ({}×{})", label, mon.size().width, mon.size().height)
        } else {
            format!("已保存目标显示器 {}（当前未检测到该外接屏幕，保持主屏）", target_display)
        }
    }
}

fn open_url_in_default_browser(url: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn resolve_data_dir(app: &AppHandle) -> PathBuf {
    if let Ok(env_dir) = std::env::var("FIREFLY_DATA_DIR") {
        return PathBuf::from(env_dir);
    }
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from(".firefly-data"))
}

fn resolve_web_dist(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("FIREFLY_WEB_DIR") {
        let pb = PathBuf::from(p);
        if pb.join("index.html").exists() {
            return Some(pb);
        }
    }
    if let Ok(resource_dir) = app.path().resource_dir() {
        let web_dir = resource_dir.join("web-dist");
        if web_dir.join("index.html").is_file() {
            return Some(web_dir);
        }
    }
    for candidate in [
        PathBuf::from("apps/web/dist"),
        PathBuf::from("../web/dist"),
        PathBuf::from("../../apps/web/dist"),
    ] {
        if candidate.join("index.html").exists() {
            return Some(candidate);
        }
    }
    None
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "firefly_server=info,info".to_string()),
        )
        .init();

    let port: u16 = std::env::var("FIREFLY_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Single instance: focus existing screen window when user launches a second copy
            if let Some(win) = app.get_webview_window("screen") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let data_dir = resolve_data_dir(&handle);
            let db_path = data_dir.join("firefly_class.db");
            let storage = Storage::open(&db_path)?;
            let bridge = Arc::new(TauriWindowBridge {
                app: handle.clone(),
            });
            let engine = Arc::new(AppEngine::new(storage, bridge, port));
            app.manage(engine.clone());

            // Start embedded local Axum HTTP + WebSocket server inside the same process
            let server_engine = engine.clone();
            let web_dir = resolve_web_dist(&handle);
            tauri::async_runtime::spawn(async move {
                if let Err(e) = start_server(server_engine, port, web_dir).await {
                    tracing::error!("Embedded HTTP/WS server failed: {}", e);
                }
            });

            // Intercept close on student screen window -> hide into system tray (keep background rules alive)
            if let Some(win) = app.get_webview_window("screen") {
                let win_clone = win.clone();
                let engine_close = engine.clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                        let _ = engine_close.execute_command(
                            CommandRequest {
                                command_id: format!("tray-close-{}", Uuid::new_v4()),
                                issued_at: Some(Utc::now()),
                                expires_at: None,
                                action: ControlAction::HideScreen,
                            },
                            "desktop_window_close",
                        );
                    }
                });
            }

            // Build System Tray
            let show_board = MenuItem::with_id(app, "show_board", "打开今日看板", true, None::<&str>)?;
            let show_bar = MenuItem::with_id(app, "show_bar", "切换课表浮条", true, None::<&str>)?;
            let hide_screen = MenuItem::with_id(app, "hide_screen", "隐藏大屏到托盘", true, None::<&str>)?;
            let open_admin = MenuItem::with_id(app, "open_admin", "打开教师管理后台", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出萤火班级", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_board, &show_bar, &hide_screen, &open_admin, &quit])?;

            let engine_tray = engine.clone();
            let mut tray_builder = TrayIconBuilder::with_id("firefly-tray")
                .menu(&menu)
                .tooltip("Firefly Class · 萤火班级（后台运行中）")
                .on_menu_event(move |app_handle, event| {
                    let act = match event.id().as_ref() {
                        "show_board" => Some(ControlAction::ShowTodayBoard { force: true }),
                        "show_bar" => Some(ControlAction::ShowFloatingBar),
                        "hide_screen" => Some(ControlAction::HideScreen),
                        "open_admin" => {
                            open_url_in_default_browser(&format!("http://127.0.0.1:{}/admin", port));
                            None
                        }
                        "quit" => {
                            app_handle.exit(0);
                            None
                        }
                        _ => None,
                    };
                    if let Some(action) = act {
                        let _ = engine_tray.execute_command(
                            CommandRequest {
                                command_id: format!("tray-{}", Uuid::new_v4()),
                                issued_at: Some(Utc::now()),
                                expires_at: None,
                                action,
                            },
                            "system_tray",
                        );
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("screen") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            // Global shortcut: Ctrl+Shift+F (Win) / Super+Shift+F (macOS) to toggle Today Board
            let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyF);
            let engine_hk = engine.clone();
            if let Err(e) = app.global_shortcut().on_shortcut(shortcut, move |_app, _sc, event| {
                if event.state() == ShortcutState::Pressed {
                    let current = engine_hk.screen_state.lock().unwrap().mode;
                    let action = if current == DisplayMode::Hidden {
                        ControlAction::ShowTodayBoard { force: true }
                    } else {
                        ControlAction::HideScreen
                    };
                    let _ = engine_hk.execute_command(
                        CommandRequest {
                            command_id: format!("hotkey-{}", Uuid::new_v4()),
                            issued_at: Some(Utc::now()),
                            expires_at: None,
                            action,
                        },
                        "global_shortcut",
                    );
                }
            }) {
                tracing::warn!("Global shortcut registration skipped: {}", e);
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Firefly Class desktop application");
}

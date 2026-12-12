use firefly_core::BoardConfig;
use firefly_platform::{pin_to_desktop_bottom, unpin_from_desktop};
use firefly_server::{start_server, AppEngine, DesktopHostBridge, DEFAULT_PORT};
use firefly_storage::Storage;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, LogicalSize, Manager, Size, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartManagerExt};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

struct TauriBoardBridge {
    app: AppHandle,
}

impl TauriBoardBridge {
    fn apply_window_pin(&self, config: &BoardConfig) -> String {
        let Some(win) = self.app.get_webview_window("board") else {
            return "未找到桌面看板窗口".to_string();
        };

        if config.pinned_to_desktop {
            let _ = win.set_decorations(false);
            let _ = win.set_skip_taskbar(true);
            let _ = win.set_always_on_top(false);

            #[cfg(target_os = "windows")]
            {
                if let Ok(hwnd) = win.hwnd() {
                    let outcome =
                        pin_to_desktop_bottom(hwnd.0 as isize, config.left_margin_px as i32);
                    return outcome.message;
                }
                return "已应用桌面窗口设置".to_string();
            }

            #[cfg(not(target_os = "windows"))]
            {
                let outcome = pin_to_desktop_bottom(0, config.left_margin_px as i32);
                return outcome.message;
            }
        } else {
            let _ = win.set_decorations(true);
            let _ = win.set_skip_taskbar(false);
            let _ = win.set_size(Size::Logical(LogicalSize::new(1280.0, 760.0)));
            let _ = win.center();

            #[cfg(target_os = "windows")]
            {
                if let Ok(hwnd) = win.hwnd() {
                    return unpin_from_desktop(hwnd.0 as isize).message;
                }
                return "已切换为普通桌面窗口模式".to_string();
            }

            #[cfg(not(target_os = "windows"))]
            {
                return unpin_from_desktop(0).message;
            }
        }
    }
}

impl DesktopHostBridge for TauriBoardBridge {
    fn is_desktop_host(&self) -> bool {
        true
    }

    fn apply_board_config(&self, config: &BoardConfig) -> String {
        self.apply_window_pin(config)
    }

    fn show_board(&self) {
        if let Some(win) = self.app.get_webview_window("board") {
            let _ = win.show();
        }
    }

    fn hide_board(&self) {
        if let Some(win) = self.app.get_webview_window("board") {
            let _ = win.hide();
        }
    }
}

fn resolve_data_dir(app: &AppHandle) -> PathBuf {
    if let Ok(env_dir) = std::env::var("FIREFLY_DATA_DIR") {
        return PathBuf::from(env_dir);
    }
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from(".firefly-board-data"))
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
            if let Some(win) = app.get_webview_window("board") {
                let _ = win.show();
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
            let db_path = data_dir.join("firefly_board.db");
            let storage = Storage::open(&db_path)?;
            let bridge = Arc::new(TauriBoardBridge {
                app: handle.clone(),
            });

            // Apply saved desktop bottom-layer pinning right on launch
            let initial_cfg = storage.get_config();
            let pin_msg = bridge.apply_window_pin(&initial_cfg);
            tracing::info!("{}", pin_msg);

            let engine = Arc::new(AppEngine::new(storage, bridge, port));
            app.manage(engine.clone());

            let server_engine = engine.clone();
            let web_dir = resolve_web_dist(&handle);
            tauri::async_runtime::spawn(async move {
                if let Err(e) = start_server(server_engine, port, web_dir).await {
                    tracing::error!("Embedded HTTP/WS server failed: {}", e);
                }
            });

            // Keep alive in tray when closed
            if let Some(win) = app.get_webview_window("board") {
                let win_clone = win.clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            // Minimal system tray
            let show_board = MenuItem::with_id(app, "show_board", "显示桌面看板", true, None::<&str>)?;
            let hide_board = MenuItem::with_id(app, "hide_board", "隐藏桌面看板", true, None::<&str>)?;
            let open_qr = MenuItem::with_id(app, "open_qr", "手机扫码编辑", true, None::<&str>)?;
            let toggle_autostart =
                MenuItem::with_id(app, "toggle_autostart", "切换开机自启动", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出萤火班级", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[&show_board, &hide_board, &open_qr, &toggle_autostart, &quit],
            )?;

            let engine_tray = engine.clone();
            let mut tray_builder = TrayIconBuilder::with_id("firefly-tray")
                .menu(&menu)
                .tooltip("Firefly Class · 教室桌面卡片看板")
                .on_menu_event(move |app_handle, event| match event.id().as_ref() {
                    "show_board" => {
                        if let Some(win) = app_handle.get_webview_window("board") {
                            let _ = win.show();
                        }
                    }
                    "hide_board" => {
                        if let Some(win) = app_handle.get_webview_window("board") {
                            let _ = win.hide();
                        }
                    }
                    "open_qr" => {
                        if let Some(win) = app_handle.get_webview_window("board") {
                            let _ = win.show();
                        }
                        let _ = engine_tray.events_tx.send(
                            serde_json::json!({ "type": "open_qr_modal" }).to_string(),
                        );
                    }
                    "toggle_autostart" => {
                        let enabled = app_handle.autolaunch().is_enabled().unwrap_or(false);
                        if enabled {
                            let _ = app_handle.autolaunch().disable();
                        } else {
                            let _ = app_handle.autolaunch().enable();
                        }
                    }
                    "quit" => {
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("board") {
                            let _ = win.show();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            // Global shortcut: Ctrl+Shift+F toggles visibility
            let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyF);
            if let Err(e) = app
                .global_shortcut()
                .on_shortcut(shortcut, move |app_handle, _sc, event| {
                    if event.state() == ShortcutState::Pressed {
                        if let Some(win) = app_handle.get_webview_window("board") {
                            if win.is_visible().unwrap_or(true) {
                                let _ = win.hide();
                            } else {
                                let _ = win.show();
                            }
                        }
                    }
                })
            {
                tracing::warn!("Global shortcut registration skipped: {}", e);
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Firefly Class desktop application");
}

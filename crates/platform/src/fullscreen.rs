use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullscreenReport {
    pub is_fullscreen: bool,
    pub app_name: Option<String>,
    pub detection_source: String,
    pub is_teaching_app: bool,
    pub os: String,
    pub notes: String,
}

/// Detects whether a foreground fullscreen application (such as PowerPoint slideshow or Seewo EasiNote)
/// is active so automatic popups can defer gracefully without stealing focus.
pub fn detect_fullscreen_app() -> FullscreenReport {
    #[cfg(target_os = "windows")]
    {
        detect_windows_fullscreen()
    }
    #[cfg(target_os = "macos")]
    {
        detect_macos_fullscreen()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        FullscreenReport {
            is_fullscreen: false,
            app_name: None,
            detection_source: "unsupported_os".to_string(),
            is_teaching_app: false,
            os: std::env::consts::OS.to_string(),
            notes: "Fullscreen detection not implemented on this OS".to_string(),
        }
    }
}

#[cfg(target_os = "macos")]
fn detect_macos_fullscreen() -> FullscreenReport {
    use std::process::Command;

    // Query frontmost app name cleanly without requiring invasive accessibility hacks
    let output = Command::new("osascript")
        .args([
            "-e",
            "tell application \"System Events\" to get name of first application process whose frontmost is true",
        ])
        .output();

    let app_name = output
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());

    let is_teaching = app_name
        .as_deref()
        .map(|n| {
            let low = n.to_lowercase();
            low.contains("powerpoint") || low.contains("keynote") || low.contains("seewo") || low.contains("easinote")
        })
        .unwrap_or(false);

    FullscreenReport {
        is_fullscreen: false,
        app_name,
        detection_source: "macos_system_events_prototype".to_string(),
        is_teaching_app: is_teaching,
        os: "macos".to_string(),
        notes: "macOS 开发预览模式：可识别前台应用名称，并支持在后台模拟希沃/PPT全屏避让；真实 Windows 全屏检测需在 Windows 10 教室机实测验收。".to_string(),
    }
}

#[cfg(target_os = "windows")]
fn detect_windows_fullscreen() -> FullscreenReport {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };

    unsafe {
        // Layer 1: Windows Shell User Notification State
        let quns_fullscreen = SHQueryUserNotificationState()
            .map(|s| {
                s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE
            })
            .unwrap_or(false);

        let hwnd: HWND = GetForegroundWindow();
        if hwnd.0.is_null() {
            return FullscreenReport {
                is_fullscreen: quns_fullscreen,
                app_name: None,
                detection_source: "win32_shquery".to_string(),
                is_teaching_app: false,
                os: "windows".to_string(),
                notes: "No foreground window handle".to_string(),
            };
        }

        // Ignore desktop shell & taskbar
        let mut class_buf = [0u16; 256];
        let class_len = GetClassNameW(hwnd, &mut class_buf);
        let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
        if matches!(
            class_name.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return FullscreenReport {
                is_fullscreen: false,
                app_name: Some(class_name),
                detection_source: "win32_shell_excluded".to_string(),
                is_teaching_app: false,
                os: "windows".to_string(),
                notes: "Foreground is Windows shell/desktop".to_string(),
            };
        }

        // Identify owning process and ignore self
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return FullscreenReport {
                is_fullscreen: false,
                app_name: Some("Firefly Class".to_string()),
                detection_source: "win32_self_excluded".to_string(),
                is_teaching_app: false,
                os: "windows".to_string(),
                notes: "Foreground window is Firefly Class itself".to_string(),
            };
        }

        let mut proc_name = None;
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            if QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size).is_ok() {
                let full_path = String::from_utf16_lossy(&buf[..size as usize]);
                proc_name = full_path.rsplit('\\').next().map(|s| s.to_string());
            }
            let _ = CloseHandle(handle);
        }

        // Layer 2: Foreground window geometry vs monitor bounds (4px tolerance for borderless whiteboards)
        let mut win_rect = RECT::default();
        let mut geom_fullscreen = false;
        if GetWindowRect(hwnd, &mut win_rect).is_ok() {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let tol = 4;
                geom_fullscreen = win_rect.left <= mi.rcMonitor.left + tol
                    && win_rect.top <= mi.rcMonitor.top + tol
                    && win_rect.right >= mi.rcMonitor.right - tol
                    && win_rect.bottom >= mi.rcMonitor.bottom - tol;
            }
        }

        // Layer 3: Teaching software identification (PowerPoint / Seewo EasiNote)
        let low_proc = proc_name.as_deref().unwrap_or("").to_lowercase();
        let is_ppt_show = low_proc.contains("powerpnt") && (class_name == "screenClass" || geom_fullscreen);
        let is_seewo_full = (low_proc.contains("easinote") || low_proc.contains("seewo")) && geom_fullscreen;
        let is_teaching_app = is_ppt_show || is_seewo_full;

        FullscreenReport {
            is_fullscreen: quns_fullscreen || geom_fullscreen || is_teaching_app,
            app_name: proc_name.or(Some(class_name)),
            detection_source: "win32_combined".to_string(),
            is_teaching_app,
            os: "windows".to_string(),
            notes: "Win32 SHQueryUserNotificationState + GetForegroundWindow + Monitor bounds".to_string(),
        }
    }
}

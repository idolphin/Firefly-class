use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DesktopRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopPinOutcome {
    pub applied: bool,
    pub message: String,
    pub rect: Option<DesktopRect>,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{DesktopPinOutcome, DesktopRect};
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW,
        GWLP_WNDPROC, GWL_EXSTYLE, HWND_BOTTOM, HWND_NOTOPMOST, SPI_GETWORKAREA, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOWPOS,
        WM_WINDOWPOSCHANGING, WNDPROC, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    static ORIG_WNDPROCS: OnceLock<Mutex<HashMap<isize, isize>>> = OnceLock::new();
    static PINNED_HWNDS: OnceLock<Mutex<HashMap<isize, bool>>> = OnceLock::new();

    unsafe extern "system" fn bottom_pin_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let key = hwnd.0 as isize;
        let is_pinned = PINNED_HWNDS
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|map| map.get(&key).copied())
            .unwrap_or(false);

        if is_pinned && msg == WM_WINDOWPOSCHANGING && lparam.0 != 0 {
            let wp = &mut *(lparam.0 as *mut WINDOWPOS);
            wp.hwndInsertAfter = HWND_BOTTOM;
        }

        let orig_ptr = ORIG_WNDPROCS
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|map| map.get(&key).copied());

        if let Some(ptr) = orig_ptr {
            let orig: WNDPROC = std::mem::transmute(ptr);
            CallWindowProcW(orig, hwnd, msg, wparam, lparam)
        } else {
            LRESULT(0)
        }
    }

    pub fn primary_work_area() -> Option<DesktopRect> {
        unsafe {
            let mut rc = RECT::default();
            if SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&mut rc as *mut RECT).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
            {
                Some(DesktopRect {
                    x: rc.left,
                    y: rc.top,
                    width: (rc.right - rc.left).max(640),
                    height: (rc.bottom - rc.top).max(400),
                })
            } else {
                None
            }
        }
    }

    pub fn pin_to_desktop_bottom(hwnd_raw: isize, left_margin_px: i32) -> DesktopPinOutcome {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let work_area = primary_work_area().unwrap_or(DesktopRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        });

        let margin = left_margin_px.clamp(0, (work_area.width / 3).max(0));
        let rect = DesktopRect {
            x: work_area.x + margin,
            y: work_area.y,
            width: (work_area.width - margin).max(640),
            height: work_area.height,
        };

        unsafe {
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let new_ex = (ex_style | (WS_EX_TOOLWINDOW.0 as isize)) & !(WS_EX_APPWINDOW.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);

            // Install subclass once so clicking a card never lifts the board over teaching apps
            let orig_map = ORIG_WNDPROCS.get_or_init(|| Mutex::new(HashMap::new()));
            if let Ok(mut map) = orig_map.lock() {
                if !map.contains_key(&hwnd_raw) {
                    let prev = SetWindowLongPtrW(
                        hwnd,
                        GWLP_WNDPROC,
                        bottom_pin_wndproc as *const () as isize,
                    );
                    if prev != 0 {
                        map.insert(hwnd_raw, prev);
                    }
                }
            }

            if let Ok(mut pinned) = PINNED_HWNDS.get_or_init(|| Mutex::new(HashMap::new())).lock() {
                pinned.insert(hwnd_raw, true);
            }

            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }

        DesktopPinOutcome {
            applied: true,
            message: format!(
                "已贴合 Windows 桌面底层（左侧为桌面图标预留 {}px，位置 {}×{}）",
                margin, rect.width, rect.height
            ),
            rect: Some(rect),
        }
    }

    pub fn unpin_from_desktop(hwnd_raw: isize) -> DesktopPinOutcome {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        if let Ok(mut pinned) = PINNED_HWNDS.get_or_init(|| Mutex::new(HashMap::new())).lock() {
            pinned.insert(hwnd_raw, false);
        }
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
        }
        DesktopPinOutcome {
            applied: true,
            message: "已切换为普通桌面窗口模式".to_string(),
            rect: None,
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::{DesktopPinOutcome, DesktopRect};

    pub fn primary_work_area() -> Option<DesktopRect> {
        None
    }

    pub fn pin_to_desktop_bottom(_hwnd_raw: isize, left_margin_px: i32) -> DesktopPinOutcome {
        DesktopPinOutcome {
            applied: false,
            message: format!(
                "当前为非 Windows 环境（已保存左侧留白 {}px，Windows 教室电脑运行后将自动贴合桌面底层）",
                left_margin_px
            ),
            rect: None,
        }
    }

    pub fn unpin_from_desktop(_hwnd_raw: isize) -> DesktopPinOutcome {
        DesktopPinOutcome {
            applied: true,
            message: "已切换为普通窗口模式".to_string(),
            rect: None,
        }
    }
}

pub use imp::{pin_to_desktop_bottom, primary_work_area, unpin_from_desktop};

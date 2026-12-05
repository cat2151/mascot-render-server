use eframe::CreationContext;
use mascot_render_protocol::ScreenRectPx;

#[derive(Default)]
pub(crate) struct NativeWindowHandle {
    #[cfg(target_os = "windows")]
    hwnd: Option<std::num::NonZeroIsize>,
}

impl NativeWindowHandle {
    pub(crate) fn from_creation_context(cc: &CreationContext<'_>) -> Self {
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};

            let hwnd = cc
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => Some(handle.hwnd),
                    _ => None,
                });
            Self { hwnd }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = cc;
            Self::default()
        }
    }

    /// egui-winit 0.38 は Windows で枠なしウィンドウに必ず影を付け、止める API が無い。
    /// 非クライアント領域を無くして、透明な枠の影と輪郭線を消す。
    pub(crate) fn disable_drop_shadow(&self) {
        #[cfg(target_os = "windows")]
        if let Some(hwnd) = self.hwnd {
            disable_drop_shadow_for_hwnd(hwnd);
        }
    }

    pub(crate) fn monitor_screen_rect(&self) -> Option<ScreenRectPx> {
        #[cfg(target_os = "windows")]
        {
            self.hwnd.and_then(monitor_screen_rect_for_hwnd)
        }

        #[cfg(not(target_os = "windows"))]
        {
            None
        }
    }
}

#[cfg(target_os = "windows")]
fn disable_drop_shadow_for_hwnd(hwnd: std::num::NonZeroIsize) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    };

    const SUBCLASS_ID: usize = 1;
    let hwnd = hwnd.get() as HWND;
    unsafe {
        if SetWindowSubclass(hwnd, Some(no_shadow_subclass_proc), SUBCLASS_ID, 0) == 0 {
            mascot_render_control::log_server_error(
                "failed to subclass mascot window to remove drop shadow",
            );
            return;
        }
        // 非クライアント領域を今すぐ計算し直させる。
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// winit は影を出すために上端 1px を非クライアント領域として残す。
/// クライアント領域をウィンドウ全体にして、影とその 1px の線を出さない。
#[cfg(target_os = "windows")]
unsafe extern "system" fn no_shadow_subclass_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    _subclass_id: usize,
    _ref_data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_NCCALCSIZE;

    if msg == WM_NCCALCSIZE && wparam != 0 {
        return 0;
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(target_os = "windows")]
fn monitor_screen_rect_for_hwnd(hwnd: std::num::NonZeroIsize) -> Option<ScreenRectPx> {
    use std::mem::size_of;

    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };

    unsafe {
        let monitor = MonitorFromWindow(hwnd.get() as HWND, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        };
        if GetMonitorInfoW(monitor, &mut info as *mut MONITORINFO) == 0 {
            return None;
        }
        Some(screen_rect_from_monitor_rect(info.rcMonitor))
    }
}

#[cfg(target_os = "windows")]
fn screen_rect_from_monitor_rect(rect: windows_sys::Win32::Foundation::RECT) -> ScreenRectPx {
    screen_rect_from_monitor_bounds([rect.left, rect.top, rect.right, rect.bottom])
}

#[cfg(any(test, target_os = "windows"))]
fn screen_rect_from_monitor_bounds([left, top, right, bottom]: [i32; 4]) -> ScreenRectPx {
    ScreenRectPx {
        min_x: left as f32,
        min_y: top as f32,
        max_x: right as f32,
        max_y: bottom as f32,
    }
}

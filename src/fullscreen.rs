use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{HWND, RECT};

use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};

use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
};

use windows_sys::Win32::UI::WindowsAndMessaging::*;

// =====================================================
// FULLSCREEN DETECTION
// =====================================================

const EDGE_TOLERANCE: i32 = 2;

pub fn is_fullscreen(island_hwnd: HWND) -> bool {
    unsafe {
        let foreground = GetForegroundWindow();

        // Ignore invalid windows and our own island.
        if foreground.is_null() || foreground == island_hwnd {
            return false;
        }

        // Ignore Windows desktop and shell.
        if foreground == GetDesktopWindow() || foreground == GetShellWindow() {
            return false;
        }

        // Ignore minimized and invisible windows.
        if IsWindowVisible(foreground) == 0 || IsIconic(foreground) != 0 {
            return false;
        }

        // Ignore desktop and taskbar window classes.
        let mut class_buffer = [0u16; 128];

        let length = GetClassNameW(
            foreground,
            class_buffer.as_mut_ptr(),
            class_buffer.len() as i32,
        );

        if length > 0 {
            let class_name = String::from_utf16_lossy(&class_buffer[..length as usize]);

            if matches!(
                class_name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
        }

        // Find the monitor containing the foreground
        // application.
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONULL);

        if monitor.is_null() {
            return false;
        }

        let mut info: MONITORINFO = zeroed();

        info.cbSize = size_of::<MONITORINFO>() as u32;

        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }

        // The island currently lives on the primary
        // monitor. Ignore fullscreen applications on
        // other displays.
        if info.dwFlags & 1 == 0 {
            return false;
        }

        let mut window_rect: RECT = zeroed();

        // Obtain the visible physical window bounds.
        let result = DwmGetWindowAttribute(
            foreground,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut window_rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        );

        // Fall back to ordinary window bounds if DWM
        // cannot provide the extended frame.
        if result < 0 {
            if GetWindowRect(foreground, &mut window_rect) == 0 {
                return false;
            }
        }

        // Reject invalid or empty rectangles.
        if window_rect.right <= window_rect.left || window_rect.bottom <= window_rect.top {
            return false;
        }

        // A regular maximized window normally fills
        // the work area, not the entire monitor.
        let style = GetWindowLongW(foreground, GWL_STYLE) as u32;

        if style & WS_CAPTION == WS_CAPTION && IsZoomed(foreground) != 0 {
            return false;
        }

        covers_monitor(&window_rect, &info.rcMonitor)
    }
}

// =====================================================
// RECTANGLE COMPARISON
// =====================================================

fn covers_monitor(window: &RECT, monitor: &RECT) -> bool {
    window.left <= monitor.left + EDGE_TOLERANCE
        && window.top <= monitor.top + EDGE_TOLERANCE
        && window.right >= monitor.right - EDGE_TOLERANCE
        && window.bottom >= monitor.bottom - EDGE_TOLERANCE
}

// =====================================================
// REGRESSION TESTS
// =====================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor() -> RECT {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }
    }

    #[test]
    fn detects_exact_fullscreen() {
        assert!(covers_monitor(&monitor(), &monitor(),));
    }

    #[test]
    fn rejects_normal_maximized_window() {
        let window = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };

        assert!(!covers_monitor(&window, &monitor(),));
    }

    #[test]
    fn rejects_small_window() {
        let window = RECT {
            left: 100,
            top: 100,
            right: 1200,
            bottom: 800,
        };

        assert!(!covers_monitor(&window, &monitor(),));
    }

    #[test]
    fn accepts_small_boundary_difference() {
        let window = RECT {
            left: 1,
            top: 1,
            right: 1919,
            bottom: 1079,
        };

        assert!(covers_monitor(&window, &monitor(),));
    }

    #[test]
    fn detects_borderless_fullscreen() {
        let window = RECT {
            left: -1,
            top: -1,
            right: 1921,
            bottom: 1081,
        };

        assert!(covers_monitor(&window, &monitor(),));
    }
}

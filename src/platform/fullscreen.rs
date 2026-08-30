pub struct FullscreenDetector;

impl FullscreenDetector {
    #[cfg(target_os = "windows")]
    pub fn is_foreground_fullscreen() -> bool {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_STYLE, GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowLongW,
            GetWindowRect, SM_CXSCREEN, SM_CYSCREEN, WS_CAPTION, WS_POPUP,
        };

        unsafe {
            let fg_window = GetForegroundWindow();
            if fg_window.0.is_null() {
                return false;
            }

            let mut class_buf = [0u16; 128];
            let len = GetClassNameW(fg_window, &mut class_buf);
            let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);

            if class_name == "Progman"
                || class_name == "WorkerW"
                || class_name == "Shell_TrayWnd"
                || class_name == "Shell_SecondaryTrayWnd"
                || class_name == "Windows.UI.Core.CoreWindow"
                || class_name == "WallCharacterBackgroundClass"
                || class_name.is_empty()
            {
                return false;
            }

            let mut rect = RECT::default();
            if GetWindowRect(fg_window, &mut rect).is_ok() {
                let screen_w = GetSystemMetrics(SM_CXSCREEN);
                let screen_h = GetSystemMetrics(SM_CYSCREEN);

                let covers_screen = rect.left <= 0
                    && rect.top <= 0
                    && rect.right >= screen_w
                    && rect.bottom >= screen_h;

                if !covers_screen {
                    return false;
                }

                let style = GetWindowLongW(fg_window, GWL_STYLE) as u32;

                let has_caption = (style & WS_CAPTION.0) == WS_CAPTION.0;
                let is_popup = (style & WS_POPUP.0) == WS_POPUP.0;

                if is_popup || !has_caption {
                    return true;
                }
            }
        }
        false
    }

    #[cfg(not(target_os = "windows"))]
    pub fn is_foreground_fullscreen() -> bool {
        false
    }
}

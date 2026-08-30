pub fn is_desktop_visible() -> bool {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetDesktopWindow, GetWindow, GW_HWNDNEXT, 
            IsWindowVisible, GetClassNameW, GetSystemMetrics, 
            SM_CXSCREEN, SM_CYSCREEN, IsZoomed
        };

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);

        let desktop = GetDesktopWindow();
        
        use windows::Win32::UI::WindowsAndMessaging::GW_CHILD;
        let mut hwnd = GetWindow(desktop, GW_CHILD);
        
        if let Ok(h) = hwnd {
            hwnd = Ok(h);
        }

        let mut current_hwnd = match hwnd {
            Ok(h) => h,
            Err(_) => return true,
        };

        while !current_hwnd.0.is_null() {
            if IsWindowVisible(current_hwnd).as_bool() {
                
                // Check if the window is "Cloaked" (hidden by DWM, common in Windows 10/11 UWP apps)
                use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
                let mut cloaked: u32 = 0;
                let res = DwmGetWindowAttribute(
                    current_hwnd, 
                    DWMWA_CLOAKED, 
                    &mut cloaked as *mut _ as *mut std::ffi::c_void, 
                    std::mem::size_of::<u32>() as u32
                );
                
                if res.is_ok() && cloaked != 0 {
                    // Ignore this invisible window
                    current_hwnd = match GetWindow(current_hwnd, GW_HWNDNEXT) {
                        Ok(h) => h,
                        Err(_) => break,
                    };
                    continue;
                }

                let mut class_name = [0u16; 256];
                let len = GetClassNameW(current_hwnd, &mut class_name);
                let name = String::from_utf16_lossy(&class_name[..len as usize]);

                // Ignore Alt+Tab and Task View overlays so it doesn't pause
                if name == "XamlExplorerHostIslandWindow" 
                    || name == "ForegroundStaging" 
                    || name == "TaskSwitcherWnd" 
                    || name == "MultitaskingViewFrame" 
                {
                    current_hwnd = match GetWindow(current_hwnd, GW_HWNDNEXT) {
                        Ok(h) => h,
                        Err(_) => break,
                    };
                    continue;
                }
                
                // Reached the real desktop layer. No fullscreen windows blocked us.
                if name == "Progman" || name == "WorkerW" {
                    return true;
                }

                if IsZoomed(current_hwnd).as_bool() {
                    return false; // Occluded by a maximized window
                }

                let mut rect = windows::Win32::Foundation::RECT::default();
                if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(current_hwnd, &mut rect).is_ok() {
                    let width = rect.right - rect.left;
                    let height = rect.bottom - rect.top;
                    
                    if width >= screen_w - 10 && height >= screen_h - 10 {
                        return false; // Occluded by a borderless fullscreen window
                    }
                }
            }

            // Move to the next window (down in Z-order)
            current_hwnd = match GetWindow(current_hwnd, GW_HWNDNEXT) {
                Ok(h) => h,
                Err(_) => break,
            };
        }

        true
    }
}

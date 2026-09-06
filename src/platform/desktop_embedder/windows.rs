#[cfg(target_os = "windows")]
use super::DesktopEmbedder;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, EnumWindows, FindWindowExW,
    FindWindowW, GWL_STYLE, GetSystemMetrics, GetWindowLongW, HWND_BOTTOM, HWND_TOP,
    RegisterClassExW, SMTO_NORMAL, SW_SHOW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SendMessageTimeoutW, SetParent, SetWindowLongW, SetWindowPos, ShowWindow, WNDCLASSEXW,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

pub struct WindowsEmbedder;

unsafe fn get_wallpaper_worker_handles(
    sleep_ms: u64,
) -> Result<(HWND, HWND, HWND, HWND), &'static str> {
    let progman = match unsafe { FindWindowW(w!("Progman"), None) } {
        Ok(h) => h,
        Err(_) => return Err("Could not find Progman window."),
    };

    let mut result: usize = 0;
    unsafe {
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0x0000000D),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            Some(&mut result),
        );
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0x0000000D),
            LPARAM(1),
            SMTO_NORMAL,
            1000,
            Some(&mut result),
        );
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            Some(&mut result),
        );
    }

    if sleep_ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(sleep_ms));
    }

    struct WorkerFinder {
        defview_parent: HWND,
        defview_hwnd: HWND,
        wallpaper_worker: HWND,
    }

    let mut finder = WorkerFinder {
        defview_parent: HWND::default(),
        defview_hwnd: HWND::default(),
        wallpaper_worker: HWND::default(),
    };

    unsafe extern "system" fn enum_proc(top_hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let f = &mut *(lparam.0 as *mut WorkerFinder);
            let def_view = FindWindowExW(top_hwnd, None, w!("SHELLDLL_DefView"), None);

            if let Ok(h) = def_view {
                if !h.0.is_null() {
                    f.defview_parent = top_hwnd;
                    f.defview_hwnd = h;

                    let next = FindWindowExW(None, top_hwnd, w!("WorkerW"), None);
                    if let Ok(nw) = next {
                        if !nw.0.is_null() {
                            f.wallpaper_worker = nw;
                        }
                    }
                }
            }
            BOOL::from(true)
        }
    }

    let lparam = LPARAM(&mut finder as *mut WorkerFinder as isize);
    unsafe {
        let _ = EnumWindows(Some(enum_proc), lparam);
    }

    let target_worker = if !finder.wallpaper_worker.0.is_null() {
        finder.wallpaper_worker
    } else {
        HWND::default()
    };

    Ok((
        progman,
        finder.defview_parent,
        finder.defview_hwnd,
        target_worker,
    ))
}

impl DesktopEmbedder for WindowsEmbedder {
    fn embed_window(&self, window_handle: isize) -> Result<(), &'static str> {
        let hwnd = HWND(window_handle as *mut _);
        if hwnd.0.is_null() {
            return Err("Invalid window handle");
        }

        unsafe {
            let (progman, defview_parent, defview_hwnd, target_worker) =
                get_wallpaper_worker_handles(0)?;

            let final_parent = if !target_worker.0.is_null() {
                target_worker
            } else {
                progman
            };

            let _ = ShowWindow(final_parent, SW_SHOW);

            let current_style = GetWindowLongW(hwnd, GWL_STYLE);
            let new_style = (current_style & !(WS_POPUP.0 as i32))
                | (WS_CHILD.0 as i32)
                | (WS_VISIBLE.0 as i32)
                | (WS_CLIPSIBLINGS.0 as i32)
                | (WS_CLIPCHILDREN.0 as i32);
            let _ = SetWindowLongW(hwnd, GWL_STYLE, new_style);

            use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, WS_EX_TRANSPARENT};
            let current_ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, current_ex_style | (WS_EX_TRANSPARENT.0 as i32));

            let prev_parent = SetParent(hwnd, final_parent);
            if prev_parent.is_err() {
                log::error!("WindowsEmbedder: SetParent returned an error");
            }

            use windows::Win32::UI::WindowsAndMessaging::{
                SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
            };
            let _x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let _y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let _width = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1920);
            let _height = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1080);

            let insert_after = if final_parent == target_worker {
                HWND_TOP
            } else if !defview_hwnd.0.is_null() {
                defview_hwnd
            } else {
                HWND_BOTTOM
            };

            use windows::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOSIZE};
            let _ = SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );

            let _ = ShowWindow(hwnd, SW_SHOW);

            if !defview_parent.0.is_null() {
                let _ = InvalidateRect(defview_parent, None, BOOL::from(true));
                let _ = UpdateWindow(defview_parent);
            }
        }
        Ok(())
    }

    fn adjust_to_screen(&self, window_handle: isize) -> Result<(), &'static str> {
        use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetParent};

        let hwnd = HWND(window_handle as *mut _);
        if hwnd.0.is_null() {
            return Err("Invalid window handle");
        }

        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
            };
            let parent = GetParent(hwnd);
            let _x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let _y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let (_width, _height) = if let Ok(p) = parent {
                if !p.0.is_null() {
                    let mut rect = RECT::default();
                    let _ = GetClientRect(p, &mut rect);
                    let w = (rect.right - rect.left).max(1);
                    let h = (rect.bottom - rect.top).max(1);
                    (w, h)
                } else {
                    let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1920);
                    let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1080);
                    (w, h)
                }
            } else {
                let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1920);
                let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1080);
                (w, h)
            };

            use windows::Win32::UI::WindowsAndMessaging::{SWP_NOZORDER, SWP_NOACTIVATE, SWP_SHOWWINDOW, SWP_FRAMECHANGED};
            let _ = SetWindowPos(
                hwnd,
                HWND(std::ptr::null_mut()), // ignored due to SWP_NOZORDER
                _x,
                _y,
                _width,
                _height,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            );
        }
        Ok(())
    }
}

/// Step 1: Create the popup window (before WGPU init).
/// WGPU will initialize on this window as a normal popup → fast DX12 init.
pub fn create_wallpaper_window() -> Result<HWND, &'static str> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    unsafe {
        static REGISTERED: AtomicBool = AtomicBool::new(false);
        let class_name = w!("WallCharacterBackgroundClass");
        let hinstance = GetModuleHandleW(None).map_err(|_| "Failed to get module handle")?;

        if !REGISTERED.swap(true, Ordering::SeqCst) {
            unsafe extern "system" fn window_proc(
                hwnd: HWND,
                msg: u32,
                wparam: WPARAM,
                lparam: LPARAM,
            ) -> windows::Win32::Foundation::LRESULT {
                if msg == 0x0014 { // WM_ERASEBKGND
                    return windows::Win32::Foundation::LRESULT(1);
                }
                if msg == 0x0084 { // WM_NCHITTEST → HTTRANSPARENT (click-through)
                    return windows::Win32::Foundation::LRESULT(-1isize as _);
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }

            let wnd_class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(std::ptr::null_mut()),
                ..Default::default()
            };
            let _ = RegisterClassExW(&wnd_class);
        }

        use windows::Win32::UI::WindowsAndMessaging::{
            SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        };
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1920);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1080);

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name,
            w!("Wall Character Background"),
            WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            x,
            y,
            width,
            height,
            None,
            None,
            hinstance,
            None,
        )
        .map_err(|_| "Failed to create popup window")?;

        eprintln!("[WIN32] Created popup window: {:?}", hwnd);
        Ok(hwnd)
    }
}

/// Step 2: After WGPU is initialized, embed the window into the desktop (WorkerW).
pub fn embed_into_desktop(hwnd: HWND) -> Result<(), &'static str> {
    unsafe {
        let (progman, defview_parent, defview_hwnd, target_worker) =
            get_wallpaper_worker_handles(500)?;

        let final_parent = if !target_worker.0.is_null() {
            target_worker
        } else {
            progman
        };

        let _ = ShowWindow(final_parent, SW_SHOW);

        let _prev_parent = SetParent(hwnd, final_parent);

        let current_style = GetWindowLongW(hwnd, GWL_STYLE);
        let new_style = (current_style & !(WS_POPUP.0 as i32)) | (WS_CHILD.0 as i32);
        let _ = SetWindowLongW(hwnd, GWL_STYLE, new_style);

        let insert_after = if final_parent == target_worker {
            HWND_TOP
        } else if !defview_hwnd.0.is_null() {
            defview_hwnd
        } else {
            HWND_BOTTOM
        };

        use windows::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOSIZE};
        let _ = SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_SHOWWINDOW | SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        );

        if !defview_parent.0.is_null() {
            let _ = InvalidateRect(defview_parent, None, BOOL::from(true));
            let _ = UpdateWindow(defview_parent);
        }

        eprintln!("[WIN32] Embedded into WorkerW. HWND={:?}, parent={:?}", hwnd, final_parent);
        Ok(())
    }
}

/// Legacy wrapper kept for compatibility.
pub fn attach_desktop_window() -> Result<HWND, &'static str> {
    let hwnd = create_wallpaper_window()?;
    embed_into_desktop(hwnd)?;
    Ok(hwnd)
}


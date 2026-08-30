#![cfg(target_os = "windows")]

use super::DesktopEmbedder;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, EnumWindows, FindWindowExW, FindWindowW, GetClassNameW,
    GetSystemMetrics, GetWindowLongW, RegisterClassExW, SendMessageTimeoutW, SetParent,
    SetWindowLongW, SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW, GWL_STYLE, HWND_TOP,
    SMTO_NORMAL, SM_CXSCREEN, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_SHOW, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_VISIBLE, HWND_BOTTOM
};
use windows::core::w;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct WindowsEmbedder;

impl DesktopEmbedder for WindowsEmbedder {
    fn embed_window(&self, window_handle: isize) -> Result<(), &'static str> {
        let hwnd = HWND(window_handle as *mut _);
        if hwnd.0.is_null() {
            return Err("Invalid window handle");
        }

        unsafe {
            let progman = match FindWindowW(w!("Progman"), None) {
                Ok(h) if !h.0.is_null() => h,
                _ => return Err("Failed to find Progman window"),
            };

            let mut result: usize = 0;
            let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0x0000000D), LPARAM(0), SMTO_NORMAL, 1000, Some(&mut result));
            let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0x0000000D), LPARAM(1), SMTO_NORMAL, 1000, Some(&mut result));
            let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, Some(&mut result));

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
                    let mut class_buf = [0u16; 64];
                    let len = GetClassNameW(top_hwnd, &mut class_buf);
                    let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);

                    let def_view = FindWindowExW(top_hwnd, None, w!("SHELLDLL_DefView"), None);

                    if let Ok(h) = def_view {
                        if !h.0.is_null() {
                            f.defview_parent = top_hwnd;
                            f.defview_hwnd = h;
                        }
                    }
                    
                    if class_name == "WorkerW" {
                        if !f.defview_parent.0.is_null() && f.wallpaper_worker.0.is_null() {
                            f.wallpaper_worker = top_hwnd;
                        }
                    }
                    BOOL::from(true)
                }
            }

            let lparam = LPARAM(&mut finder as *mut WorkerFinder as isize);
            let _ = EnumWindows(Some(enum_proc), lparam);

            let target_worker = if !finder.wallpaper_worker.0.is_null() {
                finder.wallpaper_worker
            } else {
                HWND::default()
            };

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

            let prev_parent = SetParent(hwnd, final_parent);
            if prev_parent.is_err() {
                eprintln!("WindowsEmbedder: SetParent returned an error");
            }

            use windows::Win32::UI::WindowsAndMessaging::{
                SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN
            };
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let width = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1920);
            let height = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1080);

            let insert_after = if final_parent == target_worker {
                HWND_TOP
            } else if !finder.defview_hwnd.0.is_null() {
                finder.defview_hwnd
            } else {
                HWND_BOTTOM
            };

            use windows::Win32::UI::WindowsAndMessaging::{SWP_NOSIZE, SWP_NOMOVE};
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

            if !finder.defview_parent.0.is_null() {
                let _ = InvalidateRect(finder.defview_parent, None, BOOL::from(true));
                let _ = UpdateWindow(finder.defview_parent);
            }
        }
        Ok(())
    }

    fn adjust_to_screen(&self, window_handle: isize) -> Result<(), &'static str> {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetClientRect, GetParent, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN
        };

        let hwnd = HWND(window_handle as *mut _);
        if hwnd.0.is_null() {
            return Err("Invalid window handle");
        }

        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
            let parent = GetParent(hwnd);
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let (width, height) = if let Ok(p) = parent {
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

            use windows::Win32::UI::WindowsAndMessaging::{SWP_NOSIZE, SWP_NOMOVE};
            let _ = SetWindowPos(
                hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        Ok(())
    }
}

pub fn attach_desktop_window() -> Result<HWND, &'static str> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    unsafe {
        let progman = match FindWindowW(w!("Progman"), None) {
            Ok(h) if !h.0.is_null() => h,
            _ => return Err("Failed to find Progman window"),
        };

        let mut result: usize = 0;
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0x0000000D), LPARAM(0), SMTO_NORMAL, 1000, Some(&mut result));
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0x0000000D), LPARAM(1), SMTO_NORMAL, 1000, Some(&mut result));
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, Some(&mut result));

        std::thread::sleep(std::time::Duration::from_millis(500));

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
                let mut class_buf = [0u16; 64];
                let len = GetClassNameW(top_hwnd, &mut class_buf);
                let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);

                let def_view = FindWindowExW(top_hwnd, None, w!("SHELLDLL_DefView"), None);

                if let Ok(h) = def_view {
                    if !h.0.is_null() {
                        f.defview_parent = top_hwnd;
                        f.defview_hwnd = h;
                    }
                }
                
                if class_name == "WorkerW" {
                    if !f.defview_parent.0.is_null() && f.wallpaper_worker.0.is_null() {
                        f.wallpaper_worker = top_hwnd;
                    }
                }
                BOOL::from(true)
            }
        }

        let lparam = LPARAM(&mut finder as *mut WorkerFinder as isize);
        let _ = EnumWindows(Some(enum_proc), lparam);

        let target_worker = if !finder.wallpaper_worker.0.is_null() {
            finder.wallpaper_worker
        } else {
            HWND::default()
        };

        let final_parent = if !target_worker.0.is_null() {
            target_worker
        } else {
            progman
        };

        let _ = ShowWindow(final_parent, SW_SHOW);

        static REGISTERED: AtomicBool = AtomicBool::new(false);
        let class_name = w!("WallCharacterBackgroundClass");
        let hinstance = GetModuleHandleW(None).map_err(|_| "Failed to get module handle")?;

        if !REGISTERED.swap(true, Ordering::SeqCst) {
            unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> windows::Win32::Foundation::LRESULT {
                if msg == 0x0014 { 
                    return windows::Win32::Foundation::LRESULT(1);
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }

            let wnd_class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wnd_class);
        }

        use windows::Win32::UI::WindowsAndMessaging::{
            SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN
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
        ).map_err(|_| "Failed to create popup window")?;

        let _prev_parent = SetParent(hwnd, final_parent);

        let current_style = GetWindowLongW(hwnd, GWL_STYLE);
        let new_style = (current_style & !(WS_POPUP.0 as i32)) | (WS_CHILD.0 as i32);
        let _ = SetWindowLongW(hwnd, GWL_STYLE, new_style);

        let insert_after = if final_parent == target_worker {
            HWND_TOP
        } else if !finder.defview_hwnd.0.is_null() {
            finder.defview_hwnd
        } else {
            HWND_BOTTOM
        };

        use windows::Win32::UI::WindowsAndMessaging::{SWP_NOSIZE, SWP_NOMOVE};
        let _ = SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_SHOWWINDOW | SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        );

        if !finder.defview_parent.0.is_null() {
            let _ = InvalidateRect(finder.defview_parent, None, BOOL::from(true));
            let _ = UpdateWindow(finder.defview_parent);
        }

        Ok(hwnd)
    }
}

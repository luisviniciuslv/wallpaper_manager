pub mod fallback;
pub mod linux;
pub mod windows;

pub trait DesktopEmbedder: Send + Sync {
    fn embed_window(&self, window_handle: isize) -> Result<(), &'static str>;
    fn adjust_to_screen(&self, window_handle: isize) -> Result<(), &'static str>;
}

pub fn get_desktop_embedder() -> Box<dyn DesktopEmbedder> {
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsEmbedder)
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxEmbedder)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Box::new(fallback::FallbackEmbedder)
    }
}

#[cfg(target_os = "windows")]
pub fn attach_desktop_window() -> Result<::windows::Win32::Foundation::HWND, &'static str> {
    windows::attach_desktop_window()
}

#[cfg(target_os = "windows")]
pub fn create_wallpaper_window() -> Result<::windows::Win32::Foundation::HWND, &'static str> {
    windows::create_wallpaper_window()
}

#[cfg(target_os = "windows")]
pub fn embed_into_desktop(hwnd: ::windows::Win32::Foundation::HWND) -> Result<(), &'static str> {
    windows::embed_into_desktop(hwnd)
}

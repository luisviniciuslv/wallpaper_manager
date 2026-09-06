#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsVersion {
    Windows10,
    Windows11,
    WindowsOlder,
    Linux,
    Unknown,
}

pub fn get_os_version() -> OsVersion {
    #[cfg(target_os = "linux")]
    {
        return OsVersion::Linux;
    }

    #[cfg(target_os = "windows")]
    {
        use winreg::RegKey;
        use winreg::enums::*;

        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(key) =
            hklm.open_subkey_with_flags("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", KEY_READ)
        {
            let build: String = key
                .get_value("CurrentBuildNumber")
                .unwrap_or_else(|_| "0".to_string());
            if let Ok(build_num) = build.parse::<u32>() {
                if build_num >= 22000 {
                    return OsVersion::Windows11;
                } else {
                    return OsVersion::Windows10;
                }
            }
        }
        OsVersion::Unknown
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        OsVersion::Unknown
    }
}

pub trait OsBehavior: Send + Sync {
    /// Initializes DPI awareness for the process
    fn setup_dpi_awareness(&self);
    /// Returns the preferred wgpu::CompositeAlphaMode string/mode (abstracted to avoid wgpu dependency here if possible, but we can just use an enum)
    fn get_preferred_alpha_mode(&self) -> PreferredAlphaMode;
    /// Determines if UWP/minimized windows should be strictly filtered out by IsIconic
    fn strictly_filter_minimized_windows(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferredAlphaMode {
    OpaqueOrAuto, // Windows 10 prefers this to avoid black screen / direct composition failure
    PreMultiplied, // Windows 11 handles this well with DWM
    Default,
}

lazy_static::lazy_static! {
    pub static ref OS_INFO: OsVersion = get_os_version();
    pub static ref OS_BEHAVIOR: Box<dyn OsBehavior> = get_os_behavior();
}

fn get_os_behavior() -> Box<dyn OsBehavior> {
    match *OS_INFO {
        OsVersion::Windows10 => Box::new(Windows10Behavior),
        OsVersion::Windows11 => Box::new(Windows11Behavior),
        _ => Box::new(DefaultBehavior),
    }
}

struct Windows10Behavior;
impl OsBehavior for Windows10Behavior {
    fn setup_dpi_awareness(&self) {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::UI::HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
            };
            if !SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).is_ok() {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetProcessDPIAware();
            }
        }
    }

    fn get_preferred_alpha_mode(&self) -> PreferredAlphaMode {
        PreferredAlphaMode::OpaqueOrAuto
    }

    fn strictly_filter_minimized_windows(&self) -> bool {
        true // Windows 10 keeps UWP background windows as IsZoomed = true, so we need IsIconic check
    }
}

struct Windows11Behavior;
impl OsBehavior for Windows11Behavior {
    fn setup_dpi_awareness(&self) {
        #[cfg(target_os = "windows")]
        unsafe {
            use windows::Win32::UI::HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
            };
            if !SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).is_ok() {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetProcessDPIAware();
            }
        }
    }

    fn get_preferred_alpha_mode(&self) -> PreferredAlphaMode {
        PreferredAlphaMode::PreMultiplied
    }

    fn strictly_filter_minimized_windows(&self) -> bool {
        true // Good practice for Windows 11 as well
    }
}

struct DefaultBehavior;
impl OsBehavior for DefaultBehavior {
    fn setup_dpi_awareness(&self) {}
    fn get_preferred_alpha_mode(&self) -> PreferredAlphaMode {
        PreferredAlphaMode::Default
    }
    fn strictly_filter_minimized_windows(&self) -> bool {
        false
    }
}

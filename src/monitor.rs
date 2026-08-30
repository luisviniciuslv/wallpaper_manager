use std::collections::HashMap;
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};

#[derive(Debug, Clone)]
pub struct MonitorInfo {
    pub id: u32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

pub fn get_monitors() -> HashMap<u32, MonitorInfo> {
    struct EnumState {
        monitors: HashMap<u32, MonitorInfo>,
        counter: u32,
    }
    
    let mut state = EnumState {
        monitors: HashMap::new(),
        counter: 1, // ID starts at 1
    };
    
    unsafe extern "system" fn monitor_enum_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        unsafe {
            let state = &mut *(lparam.0 as *mut EnumState);
            
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            
            if GetMonitorInfoW(hmonitor, &mut info as *mut _ as *mut _).as_bool() {
                let rect = info.monitorInfo.rcMonitor;
                
                let mut name_len = 0;
                while name_len < info.szDevice.len() && info.szDevice[name_len] != 0 {
                    name_len += 1;
                }
                let name = String::from_utf16_lossy(&info.szDevice[..name_len]);
                
                let is_primary = (info.monitorInfo.dwFlags & 1) != 0; // MONITORINFOF_PRIMARY = 1
                
                let monitor_info = MonitorInfo {
                    id: state.counter,
                    name,
                    x: rect.left,
                    y: rect.top,
                    width: (rect.right - rect.left) as u32,
                    height: (rect.bottom - rect.top) as u32,
                    is_primary,
                };
                
                state.monitors.insert(state.counter, monitor_info);
                state.counter += 1;
            }
            
            BOOL::from(true)
        }
    }
    
    unsafe {
        let lparam = LPARAM(&mut state as *mut EnumState as isize);
        let _ = EnumDisplayMonitors(None, None, Some(monitor_enum_proc), lparam);
    }
    
    state.monitors
}

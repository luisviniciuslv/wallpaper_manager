use chrono::Local;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;
use lazy_static::lazy_static;

lazy_static! {
    static ref LOG_FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);
}

pub fn init_logger() {
    let mut exe_path = std::env::current_exe().unwrap_or_default();
    exe_path.set_file_name("wallpaper_manager.log");
    
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(exe_path) {
        *LOG_FILE.lock().unwrap() = Some(file);
        log("=== Logger Initialized ===");
    }
}

pub fn log(msg: &str) {
    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
    let formatted = format!("[{}] {}\n", timestamp, msg);
    
    if let Ok(mut file_lock) = LOG_FILE.lock() {
        if let Some(file) = file_lock.as_mut() {
            let _ = file.write_all(formatted.as_bytes());
            let _ = file.flush();
        }
    }
}

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;

static LOG_FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);

pub fn init_logger() {
    let mut exe_path = std::env::current_exe()
        .unwrap_or_else(|_| std::path::PathBuf::from("C:\\scripts\\wall_fallback"));
    exe_path.set_file_name("wallpaper_manager.log");

    eprintln!("[LOGGER] Opening log at: {:?}", exe_path);

    match OpenOptions::new().create(true).append(true).open(&exe_path) {
        Ok(file) => {
            *LOG_FILE.lock().unwrap() = Some(file);
            raw_log("INFO", "=== Logger Initialized ===");
        }
        Err(e) => {
            eprintln!("[LOGGER ERROR] Failed to open log: {}", e);
        }
    }
}

pub fn raw_log(level: &str, msg: &str) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let h = (now % 86400) / 3600;
    let m = (now % 3600) / 60;
    let s = now % 60;
    let line = format!("{:02}:{:02}:{:02} [{}] {}\n", h, m, s, level, msg);

    eprintln!("{}", line.trim());

    if let Ok(mut guard) = LOG_FILE.lock() {
        if let Some(ref mut f) = *guard {
            let _ = f.write_all(line.as_bytes());
            let _ = f.flush();
        }
    }
}

pub fn log(msg: &str) {
    raw_log("INFO", msg);
}

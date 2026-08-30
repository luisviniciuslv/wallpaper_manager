pub mod cli;
pub mod fullscreen;
pub mod embedder;
pub mod renderer;
pub mod daemon;
pub mod media;
pub mod config;
pub mod occlusion;
pub mod ipc;
pub mod media_handler;
pub mod monitor;
pub mod logger;

use clap::Parser;
use cli::{Cli, Commands};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

async fn send_ipc_command(cmd: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut stream = TcpStream::connect("127.0.0.1:37854").await?;
    stream.write_all(cmd.as_bytes()).await?;
    println!("Command sent to daemon: {}", cmd);
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    crate::logger::init_logger();
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Daemon) | None => {
            println!("Starting Wallpaper Manager Daemon...");
            daemon::run_daemon().await?;
        }
        Some(Commands::Start) => {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(std::env::current_exe().unwrap())
                .arg("daemon")
                .creation_flags(0x08000000) // CREATE_NO_WINDOW
                .spawn()
                .expect("Failed to start daemon in background");
            println!("Daemon started in background.");
        }
        Some(Commands::Stop) => {
            if send_ipc_command("QUIT").await.is_ok() {
                println!("Daemon stopped successfully.");
            } else {
                println!("Daemon is not running.");
            }
        }
        Some(Commands::Status) => {
            if send_ipc_command("PING").await.is_ok() {
                println!("Status: Running");
            } else {
                println!("Status: Stopped");
            }
        }
        Some(Commands::ListMonitors) => {
            let monitors = monitor::get_monitors();
            if monitors.is_empty() {
                println!("No monitors detected.");
            } else {
                println!("Detected {} monitor(s):", monitors.len());
                let mut sorted_monitors: Vec<_> = monitors.iter().collect();
                sorted_monitors.sort_by_key(|k| *k.0);
                
                for (id, info) in sorted_monitors {
                    let primary_tag = if info.is_primary { " [PRIMARY]" } else { "" };
                    println!(
                        "ID: {} | {} | {}x{} @ ({}, {}){}",
                        id, info.name, info.width, info.height, info.x, info.y, primary_tag
                    );
                }
            }
        }
        Some(Commands::Set { file, monitor_id }) => {
            let absolute_path = match std::fs::canonicalize(&file) {
                Ok(p) => p,
                Err(_) => std::env::current_dir().unwrap_or_default().join(&file)
            };
            let mut path_str = absolute_path.to_string_lossy().into_owned();
            if path_str.starts_with(r"\\?\") {
                path_str = path_str[4..].to_string();
            }
            
            let mut cfg = config::AppConfig::load();
            if let Some(id_str) = monitor_id.as_ref() {
                if let Ok(id) = id_str.parse::<u32>() {
                    cfg.media_paths.insert(id, path_str.clone());
                }
            } else {
                let monitors = monitor::get_monitors();
                for id in monitors.keys() {
                    cfg.media_paths.insert(*id, path_str.clone());
                }
            }
            cfg.save();

            let mon_str = monitor_id.map_or("ALL".to_string(), |id| id.to_string());
            let cmd = format!("SET|{}|{}", path_str, mon_str);
            let _ = send_ipc_command(&cmd).await;
        }
        Some(Commands::SetSpeed { speed, monitor_id }) => {
            let mon_str = monitor_id.unwrap_or_else(|| "ALL".to_string());
            let cmd = format!("SET_SPEED|{}|{}", speed, mon_str);
            let _ = send_ipc_command(&cmd).await;
        }
        Some(Commands::Shader) => {
            // TODO: implement egui UI in src/shader_ui.rs
            println!("Not implemented yet.");
        }
        Some(Commands::Clear { monitor_id }) => {
            let mon_str = monitor_id.unwrap_or_else(|| "ALL".to_string());
            let cmd = format!("CLEAR|{}", mon_str);
            let _ = send_ipc_command(&cmd).await;
        }
        Some(Commands::Startup { action }) => {
            use winreg::enums::*;
            use winreg::RegKey;
            
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let path = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
            if let Ok(key) = hkcu.open_subkey_with_flags(path, KEY_SET_VALUE | KEY_READ) {
                if action == "enable" {
                    let exe_path = std::env::current_exe().unwrap();
                    let _ = key.set_value("WallpaperManager", &exe_path.to_string_lossy().into_owned());
                    
                    let mut cfg = config::AppConfig::load();
                    cfg.run_on_startup = true;
                    cfg.save();
                    println!("Activated! Wallpaper Manager will start with Windows.");
                } else if action == "disable" {
                    let _ = key.delete_value("WallpaperManager");
                    
                    let mut cfg = config::AppConfig::load();
                    cfg.run_on_startup = false;
                    cfg.save();
                    println!("Deactivated. Wallpaper Manager will no longer start with Windows.");
                }
            } else {
                eprintln!("Error opening Windows Registry key.");
            }
        }
        Some(Commands::Config { key, value }) => {
            let mut cfg = config::AppConfig::load();
            if key == "unload-ram" {
                cfg.unload_on_occlusion = value == "true";
                println!("Config unload_on_occlusion changed to: {}", cfg.unload_on_occlusion);
            }
            cfg.save();
            // Notify daemon
            let cmd = format!("CONFIG|{}|{}", key, value);
            let _ = send_ipc_command(&cmd).await;
        }
        Some(Commands::Log) => {
            let mut exe_path = std::env::current_exe().unwrap_or_default();
            exe_path.set_file_name("wallpaper_manager.log");
            println!("Log file path: {}", exe_path.display());
            if let Ok(content) = std::fs::read_to_string(&exe_path) {
                let lines: Vec<&str> = content.lines().collect();
                let tail = lines.iter().rev().take(30).cloned().collect::<Vec<_>>();
                println!("--- Last 30 lines ---");
                for line in tail.iter().rev() {
                    println!("{}", line);
                }
            } else {
                println!("Log file not found or could not be read.");
            }
        }
    }

    Ok(())
}

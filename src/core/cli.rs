use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "wallpaper_manager",
    version = "1.0",
    about = "Manages animated and interactive desktop wallpapers on Windows"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Starts the background daemon (Usually run automatically by Windows)
    Daemon,

    /// Starts the background daemon detached (no terminal)
    Start,

    /// Stops the background daemon
    Stop,

    /// Checks if the daemon is currently running
    Status,

    /// Lists all available monitors
    ListMonitors,

    /// Sets a wallpaper (image, gif, video) on a monitor
    Set {
        /// The path to the media file (optional, opens file picker if not provided)
        file: Option<PathBuf>,
        /// The ID of the monitor to set the wallpaper on (optional, applies to all if missing)
        monitor_id: Option<String>,
    },

    /// Sets the playback speed for gifs and videos
    SetSpeed {
        /// Speed multiplier (e.g. 1.0 for normal, 2.0 for 2x speed)
        speed: f32,
        /// The ID of the monitor (optional)
        monitor_id: Option<String>,
    },

    /// Opens the wgpu shader generator GUI
    Shader,

    /// Restores the default Windows wallpaper and removes injections
    Clear {
        /// The ID of the monitor (optional)
        monitor_id: Option<String>,
    },

    /// Configure whether the app starts with Windows
    Startup {
        /// "enable" or "disable"
        action: String,
    },

    /// Configure internal settings
    Config {
        /// The setting to change (e.g., "unload-ram")
        key: String,
        /// The new value for the setting (e.g., "true" or "false")
        value: String,
    },

    /// Print the path to the log file or tail it
    Log,
}

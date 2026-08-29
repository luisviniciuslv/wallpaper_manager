pub mod core;
pub mod embedder;
pub mod gui;
pub mod renderer;

use std::sync::mpsc::channel as std_channel;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=======================================================");
    println!("🎨 Wall Character (Rust + WGPU + Win32 WorkerW)");
    println!("=======================================================");

    // Create bidirectional communication channels:
    // 1. GUI -> Core (Commands)
    let (cmd_tx, cmd_rx) = mpsc::channel::<core::WallCharacterCommand>(64);

    // 2. Core -> GUI (Status Updates)
    let (status_tx, status_rx) = std_channel::<core::EngineStatus>();

    // Spawn the Engine Core on a Tokio background task
    let core_handle = tokio::spawn(async move {
        let mut engine_core = core::EngineCore::new(cmd_rx, Some(status_tx));
        engine_core.run().await;
    });

    // Run the egui Dashboard on the main GUI thread
    gui::run_gui(cmd_tx, Some(status_rx));

    // When the GUI closes, wait gracefully for the Core task to finish
    let _ = core_handle.await;

    println!("Wall Character exited cleanly.");
    Ok(())
}

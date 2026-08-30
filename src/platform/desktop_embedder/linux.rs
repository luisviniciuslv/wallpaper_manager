#![cfg(target_os = "linux")]

use super::DesktopEmbedder;

pub struct LinuxEmbedder;

impl DesktopEmbedder for LinuxEmbedder {
    fn embed_window(&self, _window_handle: isize) -> Result<(), &'static str> {
        println!("LinuxEmbedder: [TODO] Desktop embedding for Linux is currently a stub.");
        Ok(())
    }

    fn adjust_to_screen(&self, _window_handle: isize) -> Result<(), &'static str> {
        Ok(())
    }
}

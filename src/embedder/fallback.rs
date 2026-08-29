#![cfg(not(any(target_os = "windows", target_os = "linux")))]

use super::DesktopEmbedder;

pub struct FallbackEmbedder;

impl DesktopEmbedder for FallbackEmbedder {
    fn embed_window(&self, _window_handle: isize) -> Result<(), &'static str> {
        println!("FallbackEmbedder: Embedding not supported on this OS.");
        Ok(())
    }

    fn adjust_to_screen(&self, _window_handle: isize) -> Result<(), &'static str> {
        Ok(())
    }
}

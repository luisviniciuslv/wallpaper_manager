use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum SourceType {
    Image(String),
    Shader { name: String, code: String },
    ShaderFile(PathBuf),
    Video(String),
    Preset(String),
}

#[derive(Debug, Clone)]
pub enum WallCharacterCommand {
    ChangeSource(SourceType),
    Pause,
    Resume,
    SetFps(u32),
    SetAutoPauseFullscreen(bool),
    ReloadShader,
    Quit,
}

#[derive(Debug, Clone)]
pub struct EngineStatus {
    pub is_running: bool,
    pub is_manually_paused: bool,
    pub is_fullscreen_paused: bool,
    pub target_fps: u32,
    pub auto_pause_fullscreen: bool,
    pub active_source_name: String,
}

impl Default for EngineStatus {
    fn default() -> Self {
        Self {
            is_running: true,
            is_manually_paused: false,
            is_fullscreen_paused: false,
            target_fps: 60,
            auto_pause_fullscreen: false,
            active_source_name: "Cyber Nebula (Preset)".to_string(),
        }
    }
}

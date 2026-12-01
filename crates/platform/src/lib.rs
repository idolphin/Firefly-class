pub mod fullscreen;
pub mod tts;

pub use fullscreen::{detect_fullscreen_app, FullscreenReport};
pub use tts::{TtsController, TtsVoiceStatus};

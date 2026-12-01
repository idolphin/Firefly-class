use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsVoiceStatus {
    pub available: bool,
    pub engine: String,
    pub voices: Vec<String>,
    pub selected_voice: Option<String>,
    pub platform_note: String,
}

#[derive(Clone, Default)]
pub struct TtsController {
    active_child: Arc<Mutex<Option<Child>>>,
    current_text: Arc<Mutex<Option<String>>>,
}

impl TtsController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn probe_voices(&self) -> TtsVoiceStatus {
        #[cfg(target_os = "macos")]
        {
            probe_macos_voices()
        }
        #[cfg(target_os = "windows")]
        {
            probe_windows_sapi_voices()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            TtsVoiceStatus {
                available: false,
                engine: "none".to_string(),
                voices: vec![],
                selected_voice: None,
                platform_note: "当前系统未配置离线中文语音引擎，请使用教师录音音频播放。".to_string(),
            }
        }
    }

    pub fn is_speaking(&self) -> bool {
        let mut guard = self.active_child.lock().unwrap();
        if let Some(child) = guard.as_mut() {
            match child.try_wait() {
                Ok(None) => return true,
                Ok(Some(_)) | Err(_) => {
                    *guard = None;
                    *self.current_text.lock().unwrap() = None;
                }
            }
        }
        false
    }

    pub fn current_text(&self) -> Option<String> {
        if self.is_speaking() {
            self.current_text.lock().unwrap().clone()
        } else {
            None
        }
    }

    /// Immediately stops any ongoing speech playback.
    pub fn stop(&self) -> bool {
        let mut guard = self.active_child.lock().unwrap();
        *self.current_text.lock().unwrap() = None;
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
            true
        } else {
            false
        }
    }

    /// Starts offline Chinese TTS asynchronously and returns immediately; call `stop()` to interrupt at any moment.
    pub fn speak(&self, text: &str, rate: Option<f32>, volume: Option<f32>) -> Result<String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(anyhow!("播报文本不能为空"));
        }

        // Stop any previous speech to avoid overlapping voices
        self.stop();

        let status = self.probe_voices();
        if !status.available {
            return Err(anyhow!(
                "未检测到可用的离线中文语音库（{}），请改用教师录音或安装系统中文语音包",
                status.engine
            ));
        }

        let voice = status
            .selected_voice
            .clone()
            .unwrap_or_else(|| "Tingting".to_string());

        let child = spawn_tts_child(trimmed, &voice, rate.unwrap_or(1.0), volume.unwrap_or(1.0))?;
        *self.active_child.lock().unwrap() = Some(child);
        *self.current_text.lock().unwrap() = Some(trimmed.to_string());
        Ok(voice)
    }
}

#[cfg(target_os = "macos")]
fn probe_macos_voices() -> TtsVoiceStatus {
    let out = Command::new("/usr/bin/say").args(["-v", "?"]).output();
    let mut voices = Vec::new();
    let mut preferred = None;

    if let Ok(o) = out {
        if o.status.success() {
            let text = String::from_utf8_lossy(&o.stdout);
            for line in text.lines() {
                if line.contains("zh_CN") || line.contains("zh_TW") || line.contains("zh_HK") {
                    if let Some(name) = line.split_whitespace().next() {
                        let name_s = name.to_string();
                        if line.contains("zh_CN") && preferred.is_none() {
                            preferred = Some(name_s.clone());
                        }
                        voices.push(format!("{name_s} ({})", if line.contains("zh_CN") { "zh_CN" } else { "zh" }));
                    }
                }
            }
        }
    }

    if preferred.is_none() && !voices.is_empty() {
        preferred = voices[0].split_whitespace().next().map(str::to_string);
    }

    TtsVoiceStatus {
        available: preferred.is_some(),
        engine: "macOS AVSpeech / say (离线开发预览)".to_string(),
        voices,
        selected_voice: preferred,
        platform_note: "macOS 本地中文语音可用；Windows 教室电脑将自动切换为 Windows SAPI 5 中文语音并校验已安装语音包。".to_string(),
    }
}

#[cfg(target_os = "windows")]
fn probe_windows_sapi_voices() -> TtsVoiceStatus {
    let ps_script = r#"
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$synth.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like 'zh*' } | ForEach-Object { $_.VoiceInfo.Name }
"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps_script])
        .output();

    let mut voices = Vec::new();
    if let Ok(o) = out {
        if o.status.success() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let name = line.trim();
                if !name.is_empty() {
                    voices.push(name.to_string());
                }
            }
        }
    }

    let selected = voices.first().cloned();
    TtsVoiceStatus {
        available: selected.is_some(),
        engine: "Windows SAPI 5 (System.Speech)".to_string(),
        voices,
        selected_voice: selected,
        platform_note: "使用 Windows 本地 SAPI 5 离线语音合成；如未检测到中文语音包，请在 Windows 设置中安装中文语音或改用教师录音。".to_string(),
    }
}

#[cfg(target_os = "macos")]
fn spawn_tts_child(text: &str, voice: &str, rate: f32, _volume: f32) -> Result<Child> {
    let wpm = (175.0 * rate.clamp(0.5, 2.0)).round() as u32;
    let child = Command::new("/usr/bin/say")
        .args(["-v", voice, "-r", &wpm.to_string(), text])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(child)
}

#[cfg(target_os = "windows")]
fn spawn_tts_child(text: &str, voice: &str, rate: f32, volume: f32) -> Result<Child> {
    // Map rate 0.5..2.0 to SAPI -5..5, volume 0..1 to 0..100
    let sapi_rate = ((rate.clamp(0.5, 2.0) - 1.0) * 5.0).round() as i32;
    let sapi_vol = (volume.clamp(0.1, 1.0) * 100.0).round() as i32;
    let safe_voice = voice.replace('\'', "''");
    let safe_text = text.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SelectVoice('{safe_voice}'); $s.Rate = {sapi_rate}; $s.Volume = {sapi_vol}; $s.Speak('{safe_text}')"
    );
    let child = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(child)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn spawn_tts_child(_text: &str, _voice: &str, _rate: f32, _volume: f32) -> Result<Child> {
    Err(anyhow!("TTS unsupported on this OS"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_local_tts_voices() {
        let tts = TtsController::new();
        let status = tts.probe_voices();
        // On our macOS dev machine, Tingting zh_CN should be discovered
        #[cfg(target_os = "macos")]
        assert!(status.available, "Expected macOS zh_CN voice to be available");
        assert!(!status.engine.is_empty());
    }
}

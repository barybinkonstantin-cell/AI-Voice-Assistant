use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
pub const MODEL_GPT_4O_TRANSCRIBE: &str = "gpt-4o-transcribe";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub selected_microphone: Option<String>,
    #[serde(default = "default_shortcut")]
    pub shortcut: String,
    #[serde(default = "default_processing_mode")]
    pub processing_mode: String,
    #[serde(default = "default_sound_enabled")]
    pub sound_enabled: bool,
    #[serde(default)]
    pub overlay_rx: Option<f64>,
    #[serde(default)]
    pub overlay_ry: Option<f64>,
}

fn default_model() -> String {
    MODEL_GPT_4O_TRANSCRIBE.to_string()
}
fn default_shortcut() -> String {
    String::new()
}
fn default_processing_mode() -> String {
    "as_spoken".to_string()
}
fn default_sound_enabled() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: default_model(),
            selected_microphone: None,
            shortcut: default_shortcut(),
            processing_mode: default_processing_mode(),
            sound_enabled: default_sound_enabled(),
            overlay_rx: None,
            overlay_ry: None,
        }
    }
}

impl AppSettings {
    pub fn active_api_key(&self) -> &str {
        &self.api_key
    }

    pub fn openai_base_url(&self) -> &str {
        DEFAULT_OPENAI_BASE_URL
    }
}

fn settings_path() -> PathBuf {
    crate::data_dir().join("settings.json")
}

pub fn get_settings() -> AppSettings {
    let path = settings_path();
    match std::fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str::<AppSettings>(&content).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    }
}

pub fn save_settings(settings: &AppSettings) {
    let dir = crate::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("settings.json");
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(&path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_openai_only_mvp_values() {
        let settings = AppSettings::default();

        assert_eq!(settings.api_key, "");
        assert_eq!(settings.model, MODEL_GPT_4O_TRANSCRIBE);
        assert_eq!(settings.selected_microphone, None);
        assert_eq!(settings.shortcut, "");
        assert_eq!(settings.processing_mode, "as_spoken");
        assert!(settings.sound_enabled);
        assert_eq!(settings.openai_base_url(), DEFAULT_OPENAI_BASE_URL);
    }

    #[test]
    fn active_api_key_uses_openai_api_key_field() {
        let settings = AppSettings {
            api_key: "sk-test".to_string(),
            ..Default::default()
        };

        assert_eq!(settings.active_api_key(), "sk-test");
    }
}

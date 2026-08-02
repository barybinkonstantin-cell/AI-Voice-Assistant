use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
pub const MODEL_GPT_4O_TRANSCRIBE: &str = "gpt-4o-transcribe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TranscriptionProvider {
    Openai,
    Local,
}

fn default_transcription_provider() -> TranscriptionProvider {
    TranscriptionProvider::Openai
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocalModelId {
    Small,
    Medium,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_transcription_provider")]
    pub transcription_provider: TranscriptionProvider,
    #[serde(default)]
    pub local_model: Option<LocalModelId>,
    #[serde(default)]
    pub onboarding_completed: bool,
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
            transcription_provider: TranscriptionProvider::Openai,
            local_model: None,
            onboarding_completed: false,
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

    pub fn effective_processing_mode(&self) -> &str {
        match self.transcription_provider {
            TranscriptionProvider::Local => "as_spoken",
            TranscriptionProvider::Openai => &self.processing_mode,
        }
    }
}

fn settings_path() -> PathBuf {
    crate::data_dir().join("settings.json")
}

fn parse_settings_json(content: &str) -> Result<AppSettings, serde_json::Error> {
    let value: serde_json::Value = serde_json::from_str(content)?;
    let onboarding_completed_was_saved = value.get("onboarding_completed").is_some();
    let mut settings: AppSettings = serde_json::from_value(value)?;

    if !onboarding_completed_was_saved && !settings.api_key.trim().is_empty() {
        settings.onboarding_completed = true;
    }

    Ok(settings)
}

pub fn get_settings() -> AppSettings {
    let path = settings_path();
    match std::fs::read_to_string(&path) {
        Ok(content) => parse_settings_json(&content).unwrap_or_default(),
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
        assert!(!settings.onboarding_completed);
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

    #[test]
    fn legacy_json_defaults_to_openai_provider() {
        let settings: AppSettings =
            serde_json::from_str(r#"{"api_key":"sk-test","model":"gpt-4o-transcribe"}"#).unwrap();

        assert_eq!(
            settings.transcription_provider,
            TranscriptionProvider::Openai
        );
        assert_eq!(settings.local_model, None);
    }

    #[test]
    fn existing_key_marks_legacy_onboarding_complete() {
        let settings =
            parse_settings_json(r#"{"api_key":"sk-existing","model":"gpt-4o-transcribe"}"#)
                .unwrap();

        assert!(settings.onboarding_completed);
    }

    #[test]
    fn local_provider_forces_as_spoken_processing() {
        let settings = AppSettings {
            transcription_provider: TranscriptionProvider::Local,
            processing_mode: "business".into(),
            ..Default::default()
        };

        assert_eq!(settings.effective_processing_mode(), "as_spoken");
    }
}

use crate::settings::AppSettings;
use anyhow::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingMode {
    AsSpoken,
    Punctuation,
    Business,
}

impl ProcessingMode {
    pub fn from_settings(value: &str) -> Self {
        match value {
            "punctuation" => Self::Punctuation,
            "business" => Self::Business,
            _ => Self::AsSpoken,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AsSpoken => "as_spoken",
            Self::Punctuation => "punctuation",
            Self::Business => "business",
        }
    }
}

pub fn processing_mode_for(settings: &AppSettings) -> ProcessingMode {
    ProcessingMode::from_settings(settings.effective_processing_mode())
}

pub async fn process_text(
    client: &reqwest::Client,
    api_key: &str,
    mode: ProcessingMode,
    text: &str,
) -> Result<String> {
    match mode {
        ProcessingMode::AsSpoken => Ok(clean_as_spoken(text)),
        ProcessingMode::Punctuation => {
            process_with_openai(client, api_key, punctuation_prompt(text)).await
        }
        ProcessingMode::Business => {
            process_with_openai(client, api_key, business_prompt(text)).await
        }
    }
}

fn clean_as_spoken(text: &str) -> String {
    text.trim().to_string()
}

fn punctuation_prompt(text: &str) -> String {
    format!(
        "Исправь пунктуацию и сделай текст читабельным. Не меняй смысл, не добавляй новые факты. Верни только готовый текст.\n\nТекст:\n{}",
        text
    )
}

fn business_prompt(text: &str) -> String {
    format!(
        "Преврати устную мысль в нормальное рабочее сообщение. Пиши естественно, по делу, без канцелярита и без добавления новых фактов. Верни только готовый текст.\n\nТекст:\n{}",
        text
    )
}

async fn process_with_openai(
    client: &reqwest::Client,
    api_key: &str,
    prompt: String,
) -> Result<String> {
    let body = serde_json::json!({
        "model": "gpt-4.1-mini",
        "input": prompt
    });

    let resp = client
        .post("https://api.openai.com/v1/responses")
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Text processing API error {}: {}", status, body);
    }

    let json: serde_json::Value = resp.json().await?;
    let text = json["output_text"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Missing output_text field in text processing response"))?;

    Ok(text.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{AppSettings, TranscriptionProvider};

    #[test]
    fn maps_settings_values_to_processing_modes() {
        assert_eq!(
            ProcessingMode::from_settings("as_spoken"),
            ProcessingMode::AsSpoken
        );
        assert_eq!(
            ProcessingMode::from_settings("punctuation"),
            ProcessingMode::Punctuation
        );
        assert_eq!(
            ProcessingMode::from_settings("business"),
            ProcessingMode::Business
        );
        assert_eq!(
            ProcessingMode::from_settings("unknown"),
            ProcessingMode::AsSpoken
        );
    }

    #[test]
    fn exposes_stable_settings_values() {
        assert_eq!(ProcessingMode::AsSpoken.as_str(), "as_spoken");
        assert_eq!(ProcessingMode::Punctuation.as_str(), "punctuation");
        assert_eq!(ProcessingMode::Business.as_str(), "business");
    }

    #[test]
    fn as_spoken_mode_trims_text_without_openai_call() {
        let client = reqwest::Client::new();
        let result = tauri::async_runtime::block_on(process_text(
            &client,
            "unused",
            ProcessingMode::AsSpoken,
            "  hello world  ",
        ))
        .unwrap();

        assert_eq!(result, "hello world");
    }

    #[test]
    fn local_provider_uses_as_spoken_processing_mode() {
        let settings = AppSettings {
            transcription_provider: TranscriptionProvider::Local,
            processing_mode: "business".into(),
            ..Default::default()
        };

        assert_eq!(processing_mode_for(&settings), ProcessingMode::AsSpoken);
    }
}

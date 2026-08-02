use anyhow::{Context, Result};
use reqwest::multipart;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiFailureKind {
    Network,
    Timeout,
    Http(u16),
    InvalidResponse,
}

impl ApiFailureKind {
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Network | Self::Timeout)
            || matches!(self, Self::Http(408 | 429 | 500..=599))
    }
}

#[derive(Debug)]
pub struct ApiTranscriptionError {
    pub kind: ApiFailureKind,
    pub user_message: String,
}

impl ApiTranscriptionError {
    fn new(kind: ApiFailureKind, user_message: impl Into<String>) -> Self {
        Self {
            kind,
            user_message: user_message.into(),
        }
    }
}

impl fmt::Display for ApiTranscriptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.user_message)
    }
}

impl std::error::Error for ApiTranscriptionError {}

/// Validate API key by sending a tiny silent WAV to the transcription endpoint.
pub async fn validate_api_key(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    base_url: &str,
) -> Result<()> {
    if model.trim().is_empty() {
        anyhow::bail!("Модель не указана");
    }

    let wav = generate_silent_wav();
    let file_part = multipart::Part::bytes(wav)
        .file_name("test.wav")
        .mime_str("audio/wav")?;
    let form = multipart::Form::new()
        .part("file", file_part)
        .text("model", model.to_string());

    let resp = client
        .post(openai_transcription_url(base_url)?)
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await
        .context("Ошибка сети")?;

    if resp.status() == 401 {
        anyhow::bail!("Неверный ключ OpenAI API");
    }
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("{}", body);
    }
    Ok(())
}

/// Generate a minimal valid WAV file (0.5s silence, 16kHz mono 16-bit).
fn generate_silent_wav() -> Vec<u8> {
    let sample_rate: u32 = 16000;
    let num_samples: u32 = sample_rate / 2; // 0.5 seconds
    let data_size = num_samples * 2; // 16-bit = 2 bytes per sample
    let file_size = 36 + data_size;

    let mut buf = Vec::with_capacity(file_size as usize + 8);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&file_size.to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());
    buf.resize(buf.len() + data_size as usize, 0); // silence
    buf
}

pub async fn transcribe_audio(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    base_url: &str,
    wav_data: Vec<u8>,
    language: Option<&str>,
) -> std::result::Result<String, ApiTranscriptionError> {
    if model.trim().is_empty() {
        return Err(ApiTranscriptionError::new(
            ApiFailureKind::InvalidResponse,
            "Модель не указана",
        ));
    }

    let file_part = multipart::Part::bytes(wav_data)
        .file_name("audio.wav")
        .mime_str("audio/wav")
        .map_err(|_| {
            ApiTranscriptionError::new(
                ApiFailureKind::InvalidResponse,
                "OpenAI вернул некорректный ответ",
            )
        })?;

    let mut form = multipart::Form::new()
        .part("file", file_part)
        .text("model", model.to_string());

    if let Some(lang) = language {
        if lang != "auto" {
            // OpenAI only accepts ISO 639-1 codes; map zh-Hans/zh-Hant to zh
            let code = match lang {
                "zh-Hans" | "zh-Hant" => "zh",
                other => other,
            };
            form = form.text("language", code.to_string());
        }
    }

    let resp = client
        .post(openai_transcription_url(base_url).map_err(|_| {
            ApiTranscriptionError::new(
                ApiFailureKind::InvalidResponse,
                "Некорректный OpenAI Base URL",
            )
        })?)
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await
        .map_err(|error| {
            let kind = if error.is_timeout() {
                ApiFailureKind::Timeout
            } else {
                ApiFailureKind::Network
            };
            ApiTranscriptionError::new(kind, "Не удалось подключиться к OpenAI")
        })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let user_message = match status.as_u16() {
            401 => "API-ключ не принят. Проверьте ключ в настройках",
            429 => "OpenAI временно ограничил запросы",
            500..=599 => "OpenAI временно недоступен",
            _ => "OpenAI отклонил запрос",
        };
        return Err(ApiTranscriptionError::new(
            ApiFailureKind::Http(status.as_u16()),
            user_message,
        ));
    }

    let json: serde_json::Value = resp.json().await.map_err(|_| {
        ApiTranscriptionError::new(
            ApiFailureKind::InvalidResponse,
            "OpenAI вернул некорректный ответ",
        )
    })?;
    let text = json["text"]
        .as_str()
        .ok_or_else(|| {
            ApiTranscriptionError::new(
                ApiFailureKind::InvalidResponse,
                "OpenAI вернул некорректный ответ",
            )
        })?
        .to_string();

    Ok(text)
}

fn openai_transcription_url(base_url: &str) -> Result<String> {
    let trimmed = base_url.trim();
    if trimmed.is_empty() {
        anyhow::bail!("Base URL не указан");
    }

    let base = trimmed.trim_end_matches('/');
    let url = if base.ends_with("/audio/transcriptions") {
        base.to_string()
    } else {
        format!("{}/audio/transcriptions", base)
    };

    let parsed = reqwest::Url::parse(&url).context("Некорректный OpenAI Base URL")?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed.to_string()),
        scheme => anyhow::bail!("Неподдерживаемая схема Base URL: {}", scheme),
    }
}

#[cfg(test)]
mod tests {
    use super::openai_transcription_url;

    #[test]
    fn builds_transcription_url_from_base_url() {
        let url = openai_transcription_url("https://api.example.com/v1").unwrap();
        assert_eq!(url, "https://api.example.com/v1/audio/transcriptions");
    }

    #[test]
    fn accepts_full_transcription_endpoint() {
        let url =
            openai_transcription_url("https://api.example.com/v1/audio/transcriptions/").unwrap();
        assert_eq!(url, "https://api.example.com/v1/audio/transcriptions");
    }

    #[test]
    fn rejects_empty_base_url() {
        let err = openai_transcription_url("  ").unwrap_err().to_string();
        assert!(err.contains("Base URL не указан"));
    }

    #[test]
    fn rejects_unsupported_base_url_scheme() {
        let err = openai_transcription_url("socks5://127.0.0.1:1080")
            .unwrap_err()
            .to_string();
        assert!(err.contains("Неподдерживаемая схема Base URL"));
    }
}

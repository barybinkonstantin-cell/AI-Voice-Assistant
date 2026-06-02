use anyhow::{Context, Result};
use reqwest::multipart;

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
) -> Result<String> {
    if model.trim().is_empty() {
        anyhow::bail!("Модель не указана");
    }

    let file_part = multipart::Part::bytes(wav_data)
        .file_name("audio.wav")
        .mime_str("audio/wav")?;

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
        .post(openai_transcription_url(base_url)?)
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await
        .context("Не удалось отправить аудио на распознавание")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Ошибка API {}: {}", status, body);
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .context("Не удалось прочитать ответ API")?;
    let text = json["text"]
        .as_str()
        .context("В ответе API нет поля 'text'")?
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

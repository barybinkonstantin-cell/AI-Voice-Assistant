use crate::history::HistoryManager;
use crate::pending_audio::PendingAudioManager;
use crate::settings::{AppSettings, LocalModelId, TranscriptionProvider};
use crate::text_processing;
use crate::transcribe::{self, ApiFailureKind, ApiTranscriptionError};
use crate::whisper_models::WhisperModelManager;
use async_trait::async_trait;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;
use tauri::Emitter;
use tauri_plugin_clipboard_manager::ClipboardExt;

const RETRY_DELAY: Duration = Duration::from_millis(700);

pub struct TranscriptionOutcome {
    pub text: String,
    pub model_label: String,
    pub used_local_fallback: bool,
}

#[derive(Debug, Clone)]
pub struct PipelineError(String);

impl PipelineError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for PipelineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for PipelineError {}

#[async_trait]
trait CloudBackend: Send + Sync {
    async fn transcribe(&self, wav_data: Vec<u8>) -> Result<String, ApiTranscriptionError>;
}

#[async_trait]
trait LocalBackend: Send + Sync {
    fn is_available(&self) -> bool;
    async fn transcribe(&self, samples_16khz: Vec<f32>) -> Result<String, PipelineError>;
}

struct OpenAiBackend<'a> {
    client: &'a reqwest::Client,
    api_key: &'a str,
    model: &'a str,
    base_url: &'a str,
}

#[async_trait]
impl CloudBackend for OpenAiBackend<'_> {
    async fn transcribe(&self, wav_data: Vec<u8>) -> Result<String, ApiTranscriptionError> {
        if self.api_key.trim().is_empty() {
            return Err(ApiTranscriptionError {
                kind: ApiFailureKind::InvalidResponse,
                user_message: "Ключ OpenAI API не указан".into(),
            });
        }
        transcribe::transcribe_audio(
            self.client,
            self.api_key,
            self.model,
            self.base_url,
            wav_data,
            None,
        )
        .await
    }
}

struct WhisperBackend<'a> {
    model_path: Option<std::path::PathBuf>,
    _models: &'a WhisperModelManager,
}

fn local_backend_error(error: anyhow::Error) -> PipelineError {
    PipelineError::new(error.to_string())
}

#[async_trait]
impl LocalBackend for WhisperBackend<'_> {
    fn is_available(&self) -> bool {
        self.model_path.is_some()
    }

    async fn transcribe(&self, samples_16khz: Vec<f32>) -> Result<String, PipelineError> {
        let Some(model_path) = self.model_path.clone() else {
            return Err(PipelineError::new("Локальная модель не установлена"));
        };
        tauri::async_runtime::spawn_blocking(move || {
            crate::local_whisper::transcribe_samples(&model_path, &samples_16khz)
                .map_err(local_backend_error)
        })
        .await
        .map_err(|_| PipelineError::new("Не удалось распознать запись локально"))?
    }
}

fn installed_active_model(
    settings: &AppSettings,
    models: &WhisperModelManager,
) -> Option<LocalModelId> {
    let id = settings.local_model?;
    models.status(id, Some(id)).installed.then_some(id)
}

pub async fn transcribe_recording(
    app: &tauri::AppHandle,
    settings: &AppSettings,
    samples_16khz: Vec<f32>,
    wav_data: Vec<u8>,
    http_client: &reqwest::Client,
    models: &WhisperModelManager,
) -> Result<TranscriptionOutcome, PipelineError> {
    let cloud = OpenAiBackend {
        client: http_client,
        api_key: settings.active_api_key(),
        model: &settings.model,
        base_url: settings.openai_base_url(),
    };
    let local = WhisperBackend {
        model_path: installed_active_model(settings, models).map(|id| models.model_path(id)),
        _models: models,
    };
    route_with_backends(settings, samples_16khz, wav_data, &cloud, &local, |stage| {
        let _ = app.emit("transcription-stage", stage);
    })
    .await
}

async fn route_with_backends<C, L, F>(
    settings: &AppSettings,
    samples_16khz: Vec<f32>,
    wav_data: Vec<u8>,
    cloud: &C,
    local: &L,
    mut emit_stage: F,
) -> Result<TranscriptionOutcome, PipelineError>
where
    C: CloudBackend,
    L: LocalBackend,
    F: FnMut(&'static str),
{
    if settings.transcription_provider == TranscriptionProvider::Local {
        emit_stage("local");
        return local
            .transcribe(samples_16khz)
            .await
            .map(|text| TranscriptionOutcome {
                text,
                model_label: "Whisper local".into(),
                used_local_fallback: false,
            });
    }

    for attempt in 0..=1 {
        emit_stage("api");
        match cloud.transcribe(wav_data.clone()).await {
            Ok(text) => {
                return Ok(TranscriptionOutcome {
                    text,
                    model_label: settings.model.clone(),
                    used_local_fallback: false,
                });
            }
            Err(error) if attempt == 0 && error.kind.is_retryable() => {
                emit_stage("retry");
                tokio::time::sleep(RETRY_DELAY).await;
            }
            Err(error) => {
                if !local.is_available() {
                    return Err(PipelineError::new(error.user_message));
                }
                emit_stage("fallback");
                emit_stage("local");
                return local
                    .transcribe(samples_16khz)
                    .await
                    .map(|text| TranscriptionOutcome {
                        text,
                        model_label: "Whisper local".into(),
                        used_local_fallback: true,
                    });
            }
        }
    }
    Err(PipelineError::new("Не удалось распознать запись"))
}

pub async fn finish_recording(
    app: tauri::AppHandle,
    settings: AppSettings,
    samples_16khz: Vec<f32>,
    wav_data: Vec<u8>,
    duration_ms: Option<i64>,
    http_client: reqwest::Client,
    models: Arc<WhisperModelManager>,
    history: Arc<HistoryManager>,
    pending_audio: Arc<PendingAudioManager>,
) {
    match transcribe_recording(
        &app,
        &settings,
        samples_16khz,
        wav_data.clone(),
        &http_client,
        &models,
    )
    .await
    {
        Ok(outcome) => {
            let processing_mode = text_processing::processing_mode_for(&settings);
            let final_text = match text_processing::process_text(
                &http_client,
                settings.active_api_key(),
                processing_mode,
                &outcome.text,
            )
            .await
            {
                Ok(text) => text,
                Err(error) => {
                    log::error!("Text processing failed: {error}");
                    outcome.text
                }
            };

            let _ = app.clipboard().write_text(&final_text);
            crate::close_overlay(&app);
            let paste_handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(crate::PASTE_DELAY_MS));
                crate::reactivate_paste_target();
                std::thread::sleep(Duration::from_millis(crate::PASTE_DELAY_MS));
                if let Err(error) = crate::paste::simulate_paste(&paste_handle) {
                    log::error!("Paste failed: {error}");
                    let _ = paste_handle.emit(crate::paste_failed_event_name(), ());
                }
            });
            let _ = history.add_entry(
                &final_text,
                &outcome.model_label,
                processing_mode.as_str(),
                duration_ms,
            );
            if outcome.used_local_fallback {
                let _ = app.emit(
                    "local-fallback-used",
                    "API был недоступен — текст распознан локально",
                );
            }
        }
        Err(error) => {
            let message = error.to_string();
            match pending_audio.save_wav(&wav_data) {
                Ok(path) => {
                    let _ =
                        history.add_failed_entry(&message, &path.to_string_lossy(), duration_ms);
                }
                Err(save_error) => log::error!("Failed to preserve pending audio: {save_error}"),
            }
            let _ = app.emit("transcription-error", message);
        }
    }
    crate::close_overlay(&app);
    let _ = app.emit("history-updated", ());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FakeCloud {
        calls: AtomicUsize,
        results: std::sync::Mutex<Vec<Result<String, ApiTranscriptionError>>>,
    }

    #[async_trait]
    impl CloudBackend for FakeCloud {
        async fn transcribe(&self, _wav_data: Vec<u8>) -> Result<String, ApiTranscriptionError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.results.lock().unwrap().remove(0)
        }
    }

    struct FakeLocal {
        calls: AtomicUsize,
        result: Result<String, PipelineError>,
    }

    #[async_trait]
    impl LocalBackend for FakeLocal {
        fn is_available(&self) -> bool {
            true
        }
        async fn transcribe(&self, _samples_16khz: Vec<f32>) -> Result<String, PipelineError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.result.clone()
        }
    }

    fn api_error(kind: ApiFailureKind) -> ApiTranscriptionError {
        ApiTranscriptionError {
            kind,
            user_message: "API временно недоступен".into(),
        }
    }

    #[test]
    fn local_provider_never_calls_cloud() {
        let cloud = FakeCloud {
            calls: AtomicUsize::new(0),
            results: std::sync::Mutex::new(vec![]),
        };
        let local = FakeLocal {
            calls: AtomicUsize::new(0),
            result: Ok("локальный текст".into()),
        };
        let settings = AppSettings {
            transcription_provider: TranscriptionProvider::Local,
            ..Default::default()
        };

        let outcome = tauri::async_runtime::block_on(route_with_backends(
            &settings,
            vec![0.0; 160],
            vec![1, 2],
            &cloud,
            &local,
            |_| {},
        ))
        .unwrap();

        assert_eq!(outcome.text, "локальный текст");
        assert!(!outcome.used_local_fallback);
        assert_eq!(cloud.calls.load(Ordering::SeqCst), 0);
        assert_eq!(local.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn two_server_errors_retry_cloud_once_then_use_local_fallback() {
        let cloud = FakeCloud {
            calls: AtomicUsize::new(0),
            results: std::sync::Mutex::new(vec![
                Err(api_error(ApiFailureKind::Http(500))),
                Err(api_error(ApiFailureKind::Http(500))),
            ]),
        };
        let local = FakeLocal {
            calls: AtomicUsize::new(0),
            result: Ok("резервный текст".into()),
        };
        let settings = AppSettings {
            transcription_provider: TranscriptionProvider::Openai,
            ..Default::default()
        };
        let stages = std::sync::Mutex::new(Vec::new());

        let outcome = tauri::async_runtime::block_on(route_with_backends(
            &settings,
            vec![0.0; 160],
            vec![1, 2],
            &cloud,
            &local,
            |stage| stages.lock().unwrap().push(stage),
        ))
        .unwrap();

        assert_eq!(outcome.text, "резервный текст");
        assert!(outcome.used_local_fallback);
        assert_eq!(cloud.calls.load(Ordering::SeqCst), 2);
        assert_eq!(local.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            *stages.lock().unwrap(),
            vec!["api", "retry", "api", "fallback", "local"]
        );
    }

    #[test]
    fn local_backend_preserves_the_actionable_whisper_error() {
        let error = local_backend_error(anyhow::anyhow!(
            "Vulkan GPU не найден. Обновите драйвер видеокарты"
        ));

        assert!(error.to_string().contains("Vulkan GPU не найден"));
    }
}

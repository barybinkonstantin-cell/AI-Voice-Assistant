use crate::history::{HistoryEntry, HistoryManager};
use crate::paste::EnigoState;
use crate::pending_audio::PendingAudioManager;
use crate::settings::{self, AppSettings, LocalModelId};
use crate::whisper_models::{ModelStatus, WhisperModelManager};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

#[derive(Default)]
pub struct SettingsMutationLock {
    lock: std::sync::Mutex<()>,
}

impl SettingsMutationLock {
    fn acquire(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[tauri::command]
pub fn get_history(history: State<'_, Arc<HistoryManager>>) -> Result<Vec<HistoryEntry>, String> {
    history.get_entries().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_history_entry(
    history: State<'_, Arc<HistoryManager>>,
    pending_audio: State<'_, Arc<PendingAudioManager>>,
    id: i64,
) -> Result<(), String> {
    if let Some(path) = history.pending_audio_path(id).map_err(|e| e.to_string())? {
        pending_audio
            .remove_if_managed(&path)
            .map_err(|e| e.to_string())?;
    }
    history.delete_entry(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_history(
    history: State<'_, Arc<HistoryManager>>,
    pending_audio: State<'_, Arc<PendingAudioManager>>,
) -> Result<(), String> {
    for (_, path) in history
        .failed_entries_with_paths()
        .map_err(|e| e.to_string())?
    {
        pending_audio
            .remove_if_managed(&path)
            .map_err(|e| e.to_string())?;
    }
    history.clear_all().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn retry_transcription(
    app: AppHandle,
    history: State<'_, Arc<HistoryManager>>,
    pending_audio: State<'_, Arc<PendingAudioManager>>,
    models: State<'_, Arc<WhisperModelManager>>,
    id: i64,
) -> Result<(), String> {
    let pending_path = history
        .pending_audio_path(id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Для этой записи нет аудио для повторного распознавания".to_string())?;
    let pending_path = canonical_managed_pending_path(&pending_path)?;
    let wav_data = std::fs::read(&pending_path).map_err(|error| error.to_string())?;
    let samples_16khz = decode_wav_to_mono_samples(&wav_data)?;
    let settings = settings::get_settings();
    let http_client =
        crate::http::client_for_settings(&settings).map_err(|error| error.to_string())?;

    match crate::transcription_pipeline::transcribe_recording(
        &app,
        &settings,
        samples_16khz,
        wav_data,
        &http_client,
        &models,
    )
    .await
    {
        Ok(outcome) => {
            let processing_mode = crate::text_processing::processing_mode_for(&settings);
            let final_text = match crate::text_processing::process_text(
                &http_client,
                settings.active_api_key(),
                processing_mode,
                &outcome.text,
            )
            .await
            {
                Ok(text) => text,
                Err(error) => {
                    log::error!("Text processing failed during retry: {error}");
                    outcome.text
                }
            };

            history
                .resolve_failed_entry(
                    id,
                    &final_text,
                    &outcome.model_label,
                    processing_mode.as_str(),
                )
                .map_err(|error| error.to_string())?;
            if let Err(error) = pending_audio.remove_if_managed(&pending_path) {
                log::error!("Failed to remove retried pending audio: {error}");
            }
            if outcome.used_local_fallback {
                let _ = app.emit(
                    "local-fallback-used",
                    "API был недоступен — текст распознан локально",
                );
            }
            let _ = app.emit("history-updated", ());
            Ok(())
        }
        Err(error) => {
            let message = error.to_string();
            history
                .update_failed_entry_error(id, &message)
                .map_err(|update_error| update_error.to_string())?;
            let _ = app.emit("history-updated", ());
            Err(message)
        }
    }
}

fn canonical_managed_pending_path(path: &Path) -> Result<PathBuf, String> {
    let pending_dir = crate::data_dir().join("pending-audio");
    let canonical_dir = pending_dir
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let canonical_path = path.canonicalize().map_err(|error| error.to_string())?;
    if canonical_path.starts_with(&canonical_dir) {
        Ok(canonical_path)
    } else {
        Err("Аудио для повторного распознавания находится вне защищённой папки".into())
    }
}

#[cfg(test)]
fn is_managed_pending_path(pending_dir: &Path, path: &Path) -> bool {
    path.starts_with(pending_dir)
}

fn decode_wav_to_mono_samples(wav_data: &[u8]) -> Result<Vec<f32>, String> {
    let mut reader =
        hound::WavReader::new(Cursor::new(wav_data)).map_err(|error| error.to_string())?;
    let spec = reader.spec();
    if spec.channels == 0 || spec.sample_rate != 16_000 {
        return Err("Не удалось прочитать сохранённую запись".into());
    }
    let samples = match spec.sample_format {
        hound::SampleFormat::Int => {
            let max = (1_i64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
            reader
                .samples::<i32>()
                .map(|sample| {
                    sample
                        .map(|value| value as f32 / max)
                        .map_err(|error| error.to_string())
                })
                .collect::<Result<Vec<_>, _>>()?
        }
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|sample| sample.map_err(|error| error.to_string()))
            .collect::<Result<Vec<_>, _>>()?,
    };
    let channels = usize::from(spec.channels);
    if samples.len() % channels != 0 {
        return Err("Не удалось прочитать сохранённую запись".into());
    }
    Ok(samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect())
}

#[tauri::command]
pub fn get_whisper_models(manager: State<'_, Arc<WhisperModelManager>>) -> Vec<ModelStatus> {
    let active_model = settings::get_settings().local_model;
    [LocalModelId::Small, LocalModelId::Medium]
        .into_iter()
        .map(|id| manager.status(id, active_model))
        .collect()
}

#[tauri::command]
pub async fn download_whisper_model(
    app: AppHandle,
    manager: State<'_, Arc<WhisperModelManager>>,
    id: LocalModelId,
) -> Result<(), String> {
    manager
        .download_model(&app, id)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn cancel_whisper_download(
    manager: State<'_, Arc<WhisperModelManager>>,
    id: LocalModelId,
) -> Result<(), String> {
    manager
        .cancel_download(id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn delete_whisper_model(
    manager: State<'_, Arc<WhisperModelManager>>,
    settings_mutation: State<'_, SettingsMutationLock>,
    id: LocalModelId,
) -> Result<(), String> {
    let _settings_guard = settings_mutation.acquire();
    if settings::get_settings().local_model == Some(id) {
        return Err(
            "Нельзя удалить активную модель. Сначала выберите другую модель или режим API"
                .to_string(),
        );
    }
    manager.delete_model(id).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_settings() -> AppSettings {
    settings::get_settings()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    settings_mutation: State<'_, SettingsMutationLock>,
    settings: AppSettings,
) {
    let _settings_guard = settings_mutation.acquire();
    let old_settings = settings::get_settings();
    settings::save_settings(&settings);

    // Hot-reload shortcut if changed
    if settings.shortcut != old_settings.shortcut {
        crate::re_register_shortcut(&app, &old_settings.shortcut, &settings);
    }
}

#[tauri::command]
pub fn check_accessibility() -> bool {
    crate::paste::is_accessibility_trusted()
}

#[tauri::command]
pub fn request_accessibility() -> bool {
    crate::paste::request_accessibility_with_prompt()
}

#[tauri::command]
pub fn check_microphone() -> bool {
    crate::permissions::check_microphone_permission()
}

#[tauri::command]
pub fn request_microphone() -> bool {
    crate::permissions::request_microphone_permission()
}

#[tauri::command]
pub fn list_microphones() -> Result<Vec<crate::recorder::MicrophoneDevice>, String> {
    crate::recorder::list_input_devices().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn validate_api_key(settings: AppSettings) -> Result<(), String> {
    let active_key = settings.active_api_key().trim().to_string();
    if active_key.is_empty() {
        return Err("Ключ OpenAI API не указан".into());
    }

    let client = crate::http::client_for_settings(&settings).map_err(|e| e.to_string())?;
    crate::transcribe::validate_api_key(
        &client,
        &active_key,
        &settings.model,
        settings.openai_base_url(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn pause_shortcut(app: AppHandle) {
    crate::hotkey::pause();
    let settings = settings::get_settings();
    if let Ok(shortcut) = settings.shortcut.parse::<Shortcut>() {
        let _ = app.global_shortcut().unregister(shortcut);
    }
    log::info!("Shortcuts paused for capture");
}

#[tauri::command]
pub fn resume_shortcut(app: AppHandle) {
    crate::hotkey::resume();
    let settings = settings::get_settings();
    crate::register_shortcut(&app, &settings);
    log::info!("Shortcuts resumed");
}

#[tauri::command]
pub fn save_overlay_position(app: AppHandle, x: f64, y: f64) {
    let (sx, sy, sw, sh) = crate::cursor_screen_bounds(&app);
    let mut s = settings::get_settings();
    s.overlay_rx = Some(((x - sx) / sw).clamp(0.0, 1.0));
    s.overlay_ry = Some(((y - sy) / sh).clamp(0.0, 1.0));
    settings::save_settings(&s);
}

#[tauri::command]
pub fn initialize_enigo(app: AppHandle) -> Result<(), String> {
    if !crate::paste::is_accessibility_trusted() {
        return Err("Разрешение универсального доступа не выдано".into());
    }
    if app.try_state::<EnigoState>().is_some() {
        return Ok(());
    }
    let state = EnigoState::new()?;
    app.manage(state);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn settings_mutation_lock_serializes_mutations() {
        let lock = Arc::new(SettingsMutationLock::default());
        let first_guard = lock.acquire();
        let second_lock = Arc::clone(&lock);
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let _second_guard = second_lock.acquire();
            done_tx.send(()).unwrap();
        });

        assert_eq!(
            done_rx.recv_timeout(std::time::Duration::from_millis(50)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        );
        drop(first_guard);
        done_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        thread.join().unwrap();
    }

    #[test]
    fn retry_path_must_stay_inside_pending_audio_directory() {
        let pending_dir = Path::new("/tmp/nanowhisper/pending-audio");

        assert!(is_managed_pending_path(
            pending_dir,
            Path::new("/tmp/nanowhisper/pending-audio/pending-1-0.wav")
        ));
        assert!(!is_managed_pending_path(
            pending_dir,
            Path::new("/tmp/nanowhisper/other.wav")
        ));
    }

    #[test]
    fn retry_decodes_interleaved_wav_to_mono_samples() {
        let path = std::env::temp_dir().join(format!(
            "nanowhisper-retry-test-{}.wav",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: 16_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        writer.write_sample::<i16>(1_000).unwrap();
        writer.write_sample::<i16>(-1_000).unwrap();
        writer.finalize().unwrap();
        let wav = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();

        assert_eq!(decode_wav_to_mono_samples(&wav).unwrap(), vec![0.0]);
    }
}

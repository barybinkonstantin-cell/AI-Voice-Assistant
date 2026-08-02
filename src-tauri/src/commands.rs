use crate::history::{HistoryEntry, HistoryManager};
use crate::paste::EnigoState;
use crate::pending_audio::PendingAudioManager;
use crate::settings::{self, AppSettings, LocalModelId};
use crate::whisper_models::{ModelStatus, WhisperModelManager};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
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
}

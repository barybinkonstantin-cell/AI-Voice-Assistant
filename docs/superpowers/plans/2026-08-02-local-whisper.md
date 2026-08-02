# Local Whisper and API Fallback Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Добавить локальное распознавание Whisper Small/Medium на Apple Silicon Mac, один повтор OpenAI API, автоматическую локальную подстраховку и восстановление полностью неудачных записей.

**Architecture:** Rust-часть получает отдельные компоненты для каталога и загрузки моделей, запуска `whisper.cpp`, маршрутизации транскрибации и временного хранения неудачного аудио. React остаётся с двумя постоянными экранами — историей и настройками — но получает выбор провайдера, карточки моделей и новый onboarding. Существующие запись, буфер обмена, автоподстановка и успешная история используются без переписывания.

**Tech Stack:** Tauri 2, Rust 2021, React 18, TypeScript, `whisper-rs`/`whisper.cpp`, Metal, `reqwest`, SQLite/`rusqlite`, SHA-256.

---

## Карта файлов

Новые Rust-файлы:

- `src-tauri/src/whisper_models.rs` — каталог Small/Medium, обнаружение файлов, загрузка, отмена, докачка, проверка и удаление.
- `src-tauri/src/local_whisper.rs` — запуск `whisper.cpp` над mono 16 кГц `f32` samples.
- `src-tauri/src/transcription_router.rs` — правила одного повтора API и перехода на локальный движок.
- `src-tauri/src/pending_audio.rs` — сохранение только неудачного WAV и очистка через семь дней.
- `src-tauri/src/transcription_pipeline.rs` — единый сценарий: распознать, обработать текст, вставить, записать историю или сохранить ошибку.

Новые frontend-файлы:

- `src/components/ProviderSelector.tsx` — выбор `Локально / OpenAI API`.
- `src/components/WhisperModelSettings.tsx` — карточки моделей и управление загрузкой.

Основные изменяемые файлы:

- `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` — зависимости Whisper, Metal, потоковой загрузки, хеша и проверки места.
- `src-tauri/src/settings.rs` — провайдер и локальная модель с безопасными значениями по умолчанию.
- `src-tauri/src/transcribe.rs` — типизированные ошибки API вместо сырого текста сервера.
- `src-tauri/src/history.rs` — успешное/неудачное состояние и внутренняя ссылка на временное аудио.
- `src-tauri/src/commands.rs` — команды моделей и повторного распознавания.
- `src-tauri/src/lib.rs` — регистрация новых состояний, команд и передача работы в pipeline.
- `src/types.ts`, `src/App.tsx`, `src/App.css` — типы, onboarding, настройки, прогресс, retry и уведомление fallback.
- `src/overlay/Overlay.tsx`, `src/overlay/Overlay.css` — текстовые статусы обработки.
- `README.md`, `docs/TECHNICAL_SPEC.md`, `docs/DEVELOPMENT_NOTES.md` — запуск, поведение и результат проверок.

## Task 1: Расширить настройки без поломки существующих пользователей

**Files:**
- Modify: `src-tauri/src/settings.rs`
- Modify: `src/types.ts`

- [ ] **Step 1: Написать падающие Rust-тесты новых настроек**

Добавить в `settings.rs` тесты:

```rust
#[test]
fn legacy_json_defaults_to_openai_provider() {
    let settings: AppSettings = serde_json::from_str(
        r#"{"api_key":"sk-test","model":"gpt-4o-transcribe"}"#,
    )
    .unwrap();

    assert_eq!(settings.transcription_provider, TranscriptionProvider::Openai);
    assert_eq!(settings.local_model, None);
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
```

- [ ] **Step 2: Запустить тест и подтвердить ожидаемое падение**

Run: `cd src-tauri && cargo test settings::tests --lib`  
Expected: FAIL — типы `TranscriptionProvider`, `local_model` и метод `effective_processing_mode` ещё отсутствуют.

- [ ] **Step 3: Добавить типы и значения по умолчанию**

Добавить в `settings.rs`:

```rust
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
```

Добавить в `AppSettings`:

```rust
#[serde(default = "default_transcription_provider")]
pub transcription_provider: TranscriptionProvider,
#[serde(default)]
pub local_model: Option<LocalModelId>,
```

Добавить в `Default` значения `Openai` и `None`, а в `impl AppSettings`:

```rust
pub fn effective_processing_mode(&self) -> &str {
    match self.transcription_provider {
        TranscriptionProvider::Local => "as_spoken",
        TranscriptionProvider::Openai => &self.processing_mode,
    }
}
```

- [ ] **Step 4: Обновить TypeScript-типы**

В `src/types.ts` добавить:

```ts
export type TranscriptionProvider = "openai" | "local";
export type LocalModelId = "small" | "medium";

export interface AppSettings {
  api_key: string;
  model: string;
  transcription_provider: TranscriptionProvider;
  local_model: LocalModelId | null;
  selected_microphone: string | null;
  shortcut: string;
  processing_mode: ProcessingMode;
  sound_enabled: boolean;
  overlay_rx: number | null;
  overlay_ry: number | null;
}
```

- [ ] **Step 5: Запустить проверки**

Run: `cd src-tauri && cargo test settings::tests --lib && cd .. && npm run build`  
Expected: Rust settings tests PASS; TypeScript/Vite build PASS.

- [ ] **Step 6: Закоммитить изменение**

```bash
git add src-tauri/src/settings.rs src/types.ts
git commit -m "feat: add transcription provider settings"
```

## Task 2: Подключить Whisper и зафиксировать каталог моделей

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/Cargo.lock`
- Create: `src-tauri/src/whisper_models.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Добавить минимальные зависимости**

В общие зависимости `Cargo.toml` добавить:

```toml
futures-util = "0.3"
sha2 = "0.10"
fs2 = "0.4"
async-trait = "0.1"
whisper-rs = "0.16"
```

В macOS Apple Silicon target добавить Metal:

```toml
[target.'cfg(all(target_os = "macos", target_arch = "aarch64"))'.dependencies]
whisper-rs = { version = "0.16", features = ["metal", "log_backend"] }
```

Сохранить существующие macOS-зависимости в отдельном текущем target-блоке без удаления.

- [ ] **Step 2: Создать падающий тест каталога моделей**

Создать `whisper_models.rs` с тестом:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_multilingual_small_and_medium() {
        let small = model_spec(LocalModelId::Small);
        let medium = model_spec(LocalModelId::Medium);

        assert_eq!(small.file_name, "ggml-small.bin");
        assert_eq!(small.expected_bytes, 487_601_967);
        assert_eq!(medium.file_name, "ggml-medium.bin");
        assert_eq!(medium.expected_bytes, 1_533_763_059);
        assert!(!small.file_name.contains(".en"));
        assert!(!medium.file_name.contains(".en"));
    }
}
```

Подключить `mod whisper_models;` в `lib.rs`.

- [ ] **Step 3: Запустить тест и подтвердить падение**

Run: `cd src-tauri && cargo test whisper_models::tests --lib`  
Expected: FAIL — `model_spec` и `WhisperModelSpec` ещё не определены.

- [ ] **Step 4: Реализовать закреплённый каталог**

В `whisper_models.rs` добавить:

```rust
use crate::settings::LocalModelId;

pub struct WhisperModelSpec {
    pub id: LocalModelId,
    pub file_name: &'static str,
    pub download_url: &'static str,
    pub expected_bytes: u64,
    pub sha256: &'static str,
}

pub fn model_spec(id: LocalModelId) -> WhisperModelSpec {
    match id {
        LocalModelId::Small => WhisperModelSpec {
            id,
            file_name: "ggml-small.bin",
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
            expected_bytes: 487_601_967,
            sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        },
        LocalModelId::Medium => WhisperModelSpec {
            id,
            file_name: "ggml-medium.bin",
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
            expected_bytes: 1_533_763_059,
            sha256: "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208",
        },
    }
}

pub fn local_whisper_supported() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}
```

- [ ] **Step 5: Проверить сборку Metal и тесты**

Run: `cd src-tauri && cargo test whisper_models::tests --lib && cargo build`  
Expected: catalog test PASS; debug build PASS на Apple Silicon.

- [ ] **Step 6: Закоммитить изменение**

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/whisper_models.rs src-tauri/src/lib.rs
git commit -m "feat: add local whisper model catalog"
```

## Task 3: Обнаруживать, проверять и удалять модели

**Files:**
- Modify: `src-tauri/src/whisper_models.rs`

- [ ] **Step 1: Написать падающие тесты статуса и хеша**

Добавить тесты с временной директорией:

```rust
#[test]
fn missing_model_is_not_installed() {
    let dir = temp_model_dir("missing");
    let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
    assert!(!manager.status(LocalModelId::Small).installed);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn verify_file_rejects_wrong_size_before_hashing() {
    let dir = temp_model_dir("wrong-size");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("ggml-small.bin");
    std::fs::write(&path, b"broken").unwrap();
    let error = verify_model_file(&path, &model_spec(LocalModelId::Small)).unwrap_err();
    assert!(error.to_string().contains("размер"));
    let _ = std::fs::remove_dir_all(dir);
}
```

- [ ] **Step 2: Запустить тесты и подтвердить падение**

Run: `cd src-tauri && cargo test whisper_models::tests --lib`  
Expected: FAIL — менеджер, статус и проверка отсутствуют.

- [ ] **Step 3: Реализовать менеджер и публичный статус**

Добавить:

```rust
#[derive(Debug, Clone, serde::Serialize)]
pub struct ModelStatus {
    pub id: LocalModelId,
    pub installed: bool,
    pub active: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub supported: bool,
}

pub struct WhisperModelManager {
    models_dir: std::path::PathBuf,
    cancellations: std::sync::Mutex<
        std::collections::HashMap<LocalModelId, std::sync::Arc<std::sync::atomic::AtomicBool>>,
    >,
}

impl WhisperModelManager {
    pub fn new() -> anyhow::Result<Self> {
        Self::new_in_dir(crate::data_dir().join("models"))
    }

    fn new_in_dir(models_dir: std::path::PathBuf) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&models_dir)?;
        Ok(Self {
            models_dir,
            cancellations: std::sync::Mutex::new(std::collections::HashMap::new()),
        })
    }

    pub fn model_path(&self, id: LocalModelId) -> std::path::PathBuf {
        self.models_dir.join(model_spec(id).file_name)
    }

    pub fn partial_path(&self, id: LocalModelId) -> std::path::PathBuf {
        self.models_dir.join(format!("{}.partial", model_spec(id).file_name))
    }
}
```

`status` должен считать модель установленной только после успешной проверки. После SHA-256 проверки рядом создаётся маленький receipt-файл с ожидаемым хешем, размером и временем изменения модели. При следующем запуске receipt используется только при полном совпадении этих метаданных; иначе модель снова проверяется потоково. `verify_model_file` сначала проверяет размер, затем SHA-256, не загружая гигабайтный файл в RAM.

- [ ] **Step 4: Реализовать безопасное удаление**

Добавить метод:

```rust
pub fn delete_model(&self, id: LocalModelId) -> anyhow::Result<()> {
    let path = self.model_path(id);
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    let partial = self.partial_path(id);
    if partial.exists() {
        std::fs::remove_file(partial)?;
    }
    let receipt = self.models_dir.join(format!("{}.verified.json", model_spec(id).file_name));
    if receipt.exists() {
        std::fs::remove_file(receipt)?;
    }
    Ok(())
}
```

Переключение active model выполняется командой настроек, а не самим файловым менеджером.

- [ ] **Step 5: Запустить тесты**

Run: `cd src-tauri && cargo test whisper_models::tests --lib`  
Expected: PASS, без загрузки настоящих моделей.

- [ ] **Step 6: Закоммитить изменение**

```bash
git add src-tauri/src/whisper_models.rs
git commit -m "feat: manage installed whisper models"
```

## Task 4: Скачать, отменить и продолжить загрузку модели

**Files:**
- Modify: `src-tauri/src/whisper_models.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Написать падающие тесты правил докачки**

Вынести чистую функцию и сначала проверить её:

```rust
#[test]
fn resume_uses_existing_partial_length() {
    assert_eq!(resume_offset(0, 487_601_967).unwrap(), 0);
    assert_eq!(resume_offset(12_345, 487_601_967).unwrap(), 12_345);
}

#[test]
fn resume_rejects_partial_larger_than_model() {
    assert!(resume_offset(500_000_000, 487_601_967).is_err());
}
```

- [ ] **Step 2: Запустить тест и подтвердить падение**

Run: `cd src-tauri && cargo test whisper_models::tests::resume --lib`  
Expected: FAIL — `resume_offset` отсутствует.

- [ ] **Step 3: Реализовать потоковую загрузку**

Добавить `download_model(&self, app: &tauri::AppHandle, id: LocalModelId)`. Алгоритм должен быть выражен явно:

```rust
let spec = model_spec(id);
let partial = self.partial_path(id);
let existing = partial.metadata().map(|m| m.len()).unwrap_or(0);
let offset = resume_offset(existing, spec.expected_bytes)?;
let free = fs2::available_space(&self.models_dir)?;
let remaining = spec.expected_bytes - offset;
if free < remaining + 100 * 1024 * 1024 {
    anyhow::bail!("Недостаточно места для загрузки модели");
}

let mut request = reqwest::Client::new().get(spec.download_url);
if offset > 0 {
    request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
}
let response = request.send().await?;
let append = offset > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
if !append && !response.status().is_success() {
    anyhow::bail!("Не удалось скачать модель: HTTP {}", response.status());
}
```

Если сервер проигнорировал `Range` и вернул `200`, временный файл открывается с truncate и загрузка честно начинается заново. Каждый chunk пишется через `tokio::io::AsyncWriteExt`, после чего эмитится:

```rust
#[derive(Clone, serde::Serialize)]
pub struct ModelDownloadProgress {
    pub id: LocalModelId,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}
```

Событие: `model-download-progress`. После каждого chunk проверяется `AtomicBool` отмены. После окончания вызывается `verify_model_file`, затем `std::fs::rename(partial, final_path)` и записывается verification receipt из Task 3.

Добавить `tokio` features `fs` и `io-util`, а в существующий `reqwest` feature list добавить `stream` в `Cargo.toml`.

- [ ] **Step 4: Добавить Tauri-команды**

В `commands.rs` добавить:

```rust
#[tauri::command]
pub fn get_whisper_models(
    manager: State<'_, Arc<WhisperModelManager>>,
) -> Vec<ModelStatus>;

#[tauri::command]
pub async fn download_whisper_model(
    app: AppHandle,
    manager: State<'_, Arc<WhisperModelManager>>,
    id: LocalModelId,
) -> Result<(), String>;

#[tauri::command]
pub fn cancel_whisper_download(
    manager: State<'_, Arc<WhisperModelManager>>,
    id: LocalModelId,
) -> Result<(), String>;

#[tauri::command]
pub fn delete_whisper_model(
    manager: State<'_, Arc<WhisperModelManager>>,
    id: LocalModelId,
) -> Result<(), String>;
```

`delete_whisper_model` должен отказать при активной модели; frontend сначала меняет настройки или просит выбрать другую модель.

- [ ] **Step 5: Зарегистрировать состояние и команды**

В `setup` создать `Arc<WhisperModelManager>` и вызвать `app.manage`. Добавить четыре команды в `generate_handler!`.

- [ ] **Step 6: Проверить тесты и компиляцию**

Run: `cd src-tauri && cargo test whisper_models::tests --lib && cargo build`  
Expected: tests PASS; Tauri backend builds.

- [ ] **Step 7: Закоммитить изменение**

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/whisper_models.rs src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat: download whisper models with resume"
```

## Task 5: Добавить локальный движок распознавания

**Files:**
- Create: `src-tauri/src/local_whisper.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Написать падающие тесты предварительной проверки**

```rust
#[test]
fn rejects_missing_model_before_loading_whisper() {
    let error = transcribe_samples(
        std::path::Path::new("/missing/ggml-small.bin"),
        &[0.0; 1600],
    )
    .unwrap_err();
    assert!(error.to_string().contains("не установлена"));
}

#[test]
fn rejects_empty_audio() {
    let error = validate_audio(&[]).unwrap_err();
    assert!(error.to_string().contains("пустая"));
}
```

- [ ] **Step 2: Запустить тест и подтвердить падение**

Run: `cd src-tauri && cargo test local_whisper::tests --lib`  
Expected: FAIL — модуль и функции отсутствуют.

- [ ] **Step 3: Реализовать вызов `whisper-rs`**

Создать синхронную функцию, которую pipeline будет запускать через `spawn_blocking`:

```rust
pub fn transcribe_samples(model_path: &std::path::Path, samples: &[f32]) -> anyhow::Result<String> {
    validate_audio(samples)?;
    if !model_path.is_file() {
        anyhow::bail!("Локальная модель не установлена");
    }

    let path = model_path.to_string_lossy();
    let context = whisper_rs::WhisperContext::new_with_params(
        path.as_ref(),
        whisper_rs::WhisperContextParameters::default(),
    )?;
    let mut state = context.create_state()?;
    let mut params = whisper_rs::FullParams::new(
        whisper_rs::SamplingStrategy::BeamSearch {
            beam_size: 5,
            patience: -1.0,
        },
    );
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_suppress_blank(true);
    params.set_language(None);
    state.full(params, samples)?;

    let text = state
        .as_iter()
        .map(|segment| segment.to_string())
        .collect::<String>()
        .trim()
        .to_string();
    if text.is_empty() {
        anyhow::bail!("Whisper не распознал речь");
    }
    Ok(text)
}
```

Не логировать распознанный текст. В `lib.rs` подключить `mod local_whisper;`.

- [ ] **Step 4: Проверить unit tests и сборку**

Run: `cd src-tauri && cargo test local_whisper::tests --lib && cargo build`  
Expected: validation tests PASS; Metal-enabled backend builds.

- [ ] **Step 5: Закоммитить изменение**

```bash
git add src-tauri/src/local_whisper.rs src-tauri/src/lib.rs
git commit -m "feat: transcribe audio with local whisper"
```

## Task 6: Вернуть безопасное хранение только для полностью неудачных записей

**Files:**
- Create: `src-tauri/src/pending_audio.rs`
- Modify: `src-tauri/src/history.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/types.ts`

- [ ] **Step 1: Написать падающие тесты миграции и cleanup**

Добавить проверки:

```rust
#[test]
fn failed_entry_exposes_retry_without_exposing_audio_path() {
    let history = HistoryManager::new_in_dir(temp_history_dir("failed")).unwrap();
    let entry = history
        .add_failed_entry("OpenAI временно недоступен", "/safe/pending/1.wav", Some(1000))
        .unwrap();
    assert_eq!(entry.status, "failed");
    assert!(entry.can_retry);
}

#[test]
fn cleanup_removes_only_files_older_than_seven_days() {
    let dir = temp_pending_dir("cleanup");
    let manager = PendingAudioManager::new_in_dir(dir.clone()).unwrap();
    let now_ms = 1_800_000_000_000_u64;
    let old = dir.join(format!("pending-{}-1.wav", now_ms - 8 * 24 * 60 * 60 * 1000));
    let fresh = dir.join(format!("pending-{now_ms}-2.wav"));
    std::fs::write(&old, b"old").unwrap();
    std::fs::write(&fresh, b"fresh").unwrap();
    let removed = manager.cleanup_before(now_ms - 7 * 24 * 60 * 60 * 1000).unwrap();
    assert_eq!(removed, vec![old]);
    assert!(fresh.exists());
}
```

- [ ] **Step 2: Запустить тесты и подтвердить падение**

Run: `cd src-tauri && cargo test history::tests --lib && cargo test pending_audio::tests --lib`  
Expected: FAIL — новые поля, методы и модуль отсутствуют.

- [ ] **Step 3: Добавить миграцию истории**

Добавить следующую `M::up` миграцию:

```sql
ALTER TABLE transcriptions ADD COLUMN status TEXT NOT NULL DEFAULT 'success';
ALTER TABLE transcriptions ADD COLUMN error_message TEXT;
ALTER TABLE transcriptions ADD COLUMN pending_audio_path TEXT;
```

Расширить сериализуемый `HistoryEntry` только безопасными полями:

```rust
pub status: String,
pub error_message: Option<String>,
pub can_retry: bool,
```

`pending_audio_path` не сериализовать во frontend. Добавить `add_failed_entry`, `pending_audio_path(id)`, `resolve_failed_entry(id, text, model, processing_mode)` и `failed_entries_with_paths()`.

- [ ] **Step 4: Реализовать `PendingAudioManager`**

Папка: `crate::data_dir().join("pending-audio")`. Метод `save_wav` использует имя `pending-{unix_millis}-{counter}.wav`, пишет во временный файл и переименовывает после успешной записи. `cleanup_before(cutoff_unix_millis)` разбирает только имена собственного строгого формата и игнорирует посторонние файлы; production wrapper вычисляет cutoff как текущее время минус семь суток.

При удалении одной записи и при очистке всей истории `commands.rs` сначала получает внутренние пути из history, удаляет только файлы внутри канонической `pending-audio` директории, затем удаляет строки БД.

- [ ] **Step 5: Обновить frontend type**

```ts
export interface HistoryEntry {
  id: number;
  text: string;
  transcription_model: string;
  processing_mode: ProcessingMode;
  timestamp: number;
  duration_ms: number | null;
  status: "success" | "failed";
  error_message: string | null;
  can_retry: boolean;
}
```

- [ ] **Step 6: Запускать cleanup при старте**

В `setup` зарегистрировать `Arc<PendingAudioManager>`, вызвать cleanup для семи суток, затем удалить/очистить ссылки history на реально удалённые пути. После startup cleanup запустить фоновую задачу с `tokio::time::interval(Duration::from_secs(24 * 60 * 60))`, которая повторяет ту же очистку раз в сутки. Ошибка cleanup логируется и не блокирует запуск.

- [ ] **Step 7: Запустить проверки**

Run: `cd src-tauri && cargo test history::tests --lib && cargo test pending_audio::tests --lib && cd .. && npm run build`  
Expected: Rust tests PASS; frontend build PASS.

- [ ] **Step 8: Закоммитить изменение**

```bash
git add src-tauri/src/pending_audio.rs src-tauri/src/history.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src/types.ts
git commit -m "feat: preserve failed recordings for retry"
```

## Task 7: Типизировать ошибки API и реализовать ровно один повтор

**Files:**
- Modify: `src-tauri/src/transcribe.rs`
- Create: `src-tauri/src/transcription_router.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Написать падающие тесты классификации**

```rust
#[test]
fn retries_network_timeout_408_429_and_5xx() {
    assert!(ApiFailureKind::Network.is_retryable());
    assert!(ApiFailureKind::Timeout.is_retryable());
    assert!(ApiFailureKind::Http(408).is_retryable());
    assert!(ApiFailureKind::Http(429).is_retryable());
    assert!(ApiFailureKind::Http(500).is_retryable());
}

#[test]
fn does_not_retry_auth_or_bad_request() {
    assert!(!ApiFailureKind::Http(400).is_retryable());
    assert!(!ApiFailureKind::Http(401).is_retryable());
}

#[test]
fn router_allows_only_one_cloud_retry() {
    assert_eq!(next_action(0, true, true), RouteAction::RetryCloud);
    assert_eq!(next_action(1, true, true), RouteAction::UseLocal);
    assert_eq!(next_action(1, true, false), RouteAction::PersistFailure);
}
```

- [ ] **Step 2: Запустить тесты и подтвердить падение**

Run: `cd src-tauri && cargo test transcribe::tests --lib && cargo test transcription_router::tests --lib`  
Expected: FAIL — типы ошибок и router отсутствуют.

- [ ] **Step 3: Заменить сырой `anyhow` API error на безопасный тип**

Добавить:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiFailureKind {
    Network,
    Timeout,
    Http(u16),
    InvalidResponse,
}

#[derive(Debug)]
pub struct ApiTranscriptionError {
    pub kind: ApiFailureKind,
    pub user_message: String,
}
```

Для `reqwest::Error` использовать `is_timeout()` и `is_connect()`. Для HTTP не переносить response body в `user_message`; логировать только status и ограниченный технический request id, если он есть. Сообщения пользователю:

- 401 — `API-ключ не принят. Проверьте ключ в настройках`;
- 429 — `OpenAI временно ограничил запросы`;
- 5xx — `OpenAI временно недоступен`;
- сеть/тайм-аут — `Не удалось подключиться к OpenAI`;
- некорректный JSON — `OpenAI вернул некорректный ответ`.

- [ ] **Step 4: Реализовать router state**

В `transcription_router.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteAction {
    RetryCloud,
    UseLocal,
    PersistFailure,
}

pub fn next_action(attempt: u8, retryable: bool, local_available: bool) -> RouteAction {
    if retryable && attempt == 0 {
        RouteAction::RetryCloud
    } else if local_available {
        RouteAction::UseLocal
    } else {
        RouteAction::PersistFailure
    }
}
```

Пауза перед единственным повтором: `tokio::time::sleep(Duration::from_millis(700))`.

- [ ] **Step 5: Запустить тесты**

Run: `cd src-tauri && cargo test transcribe::tests --lib && cargo test transcription_router::tests --lib`  
Expected: PASS.

- [ ] **Step 6: Закоммитить изменение**

```bash
git add src-tauri/src/transcribe.rs src-tauri/src/transcription_router.rs src-tauri/src/lib.rs
git commit -m "feat: classify and retry transcription errors"
```

## Task 8: Собрать единый pipeline API/local/fallback

**Files:**
- Create: `src-tauri/src/transcription_pipeline.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/text_processing.rs`

- [ ] **Step 1: Написать падающие тесты решений pipeline**

Вынести результат маршрута в тестируемый тип:

```rust
#[derive(Debug, PartialEq, Eq)]
pub struct TranscriptionOutcome {
    pub text: String,
    pub model_label: String,
    pub used_local_fallback: bool,
}
```

Определить внутренние интерфейсы, чтобы маршрут тестировался без настоящей сети и гигабайтной модели:

```rust
#[async_trait::async_trait]
trait CloudBackend {
    async fn transcribe(&self, wav: Vec<u8>) -> Result<String, ApiTranscriptionError>;
}

#[async_trait::async_trait]
trait LocalBackend {
    async fn transcribe(&self, samples: Vec<f32>) -> anyhow::Result<String>;
    fn model_label(&self) -> String;
}
```

Production-обёртки вызывают существующий `transcribe::transcribe_audio` и `spawn_blocking(local_whisper::transcribe_samples)`. Под `#[cfg(test)]` создать fakes с очередью ответов:

```rust
struct FakeCloud {
    replies: std::sync::Mutex<
        std::collections::VecDeque<Result<String, ApiTranscriptionError>>,
    >,
    calls: std::sync::atomic::AtomicUsize,
}

struct FakeLocal {
    reply: std::sync::Mutex<Option<anyhow::Result<String>>>,
    calls: std::sync::atomic::AtomicUsize,
}

impl FakeCloud {
    fn panic_if_called() -> Self {
        Self {
            replies: std::sync::Mutex::new(std::collections::VecDeque::new()),
            calls: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn http_failures(statuses: &[u16]) -> Self {
        let replies = statuses.iter().map(|status| Err(ApiTranscriptionError {
            kind: ApiFailureKind::Http(*status),
            user_message: "OpenAI временно недоступен".into(),
        })).collect();
        Self {
            replies: std::sync::Mutex::new(replies),
            calls: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

#[async_trait::async_trait]
impl CloudBackend for FakeCloud {
    async fn transcribe(&self, _wav: Vec<u8>) -> Result<String, ApiTranscriptionError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.replies.lock().unwrap().pop_front().expect("unexpected cloud call")
    }
}

impl FakeLocal {
    fn success(text: &str) -> Self {
        Self {
            reply: std::sync::Mutex::new(Some(Ok(text.into()))),
            calls: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

#[async_trait::async_trait]
impl LocalBackend for FakeLocal {
    async fn transcribe(&self, _samples: Vec<f32>) -> anyhow::Result<String> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.reply.lock().unwrap().take().expect("unexpected local call")
    }

    fn model_label(&self) -> String {
        "Whisper test".into()
    }
}
```

Тесты вызывают внутреннюю `transcribe_with_backends(provider, cloud, local, local_available, wav, samples)`:

```rust
#[test]
fn local_provider_never_calls_cloud() {
    let cloud = FakeCloud::panic_if_called();
    let local = FakeLocal::success("локально");
    let result = tauri::async_runtime::block_on(transcribe_with_backends(
        TranscriptionProvider::Local,
        &cloud,
        &local,
        true,
        vec![1, 2, 3],
        vec![0.0; 1600],
    )).unwrap();
    assert_eq!(result.text, "локально");
    assert!(!result.used_local_fallback);
    assert_eq!(cloud.calls.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[test]
fn second_cloud_failure_uses_local_model() {
    let cloud = FakeCloud::http_failures(&[500, 500]);
    let local = FakeLocal::success("спасено");
    let result = tauri::async_runtime::block_on(transcribe_with_backends(
        TranscriptionProvider::Openai,
        &cloud,
        &local,
        true,
        vec![1, 2, 3],
        vec![0.0; 1600],
    )).unwrap();
    assert_eq!(result.text, "спасено");
    assert!(result.used_local_fallback);
    assert_eq!(cloud.calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(local.calls.load(std::sync::atomic::Ordering::SeqCst), 1);
}
```

- [ ] **Step 2: Запустить тесты и подтвердить падение**

Run: `cd src-tauri && cargo test transcription_pipeline::tests --lib`  
Expected: FAIL — pipeline отсутствует.

- [ ] **Step 3: Реализовать `transcribe_recording`**

Сигнатура pipeline:

```rust
pub async fn transcribe_recording(
    app: &tauri::AppHandle,
    settings: &AppSettings,
    samples_16khz: Vec<f32>,
    wav_data: Vec<u8>,
    http_client: &reqwest::Client,
    models: &WhisperModelManager,
) -> Result<TranscriptionOutcome, PipelineError>
```

Правила:

1. `Local` сразу эмитит `transcription-stage` со значением `local`, проверяет active model и запускает `local_whisper::transcribe_samples` через `spawn_blocking`.
2. `Openai` эмитит `api`, вызывает API.
3. Первый retryable failure эмитит `retry`, ждёт 700 мс и повторяет с клоном того же WAV.
4. После итоговой API-ошибки при установленной active model эмитит `fallback`, затем `local`, и запускает локальный движок над теми же samples.
5. `used_local_fallback` равен `true` только для резервного пути из OpenAI.
6. API-ключ не проверяется и не требуется в чистом Local-сценарии.

- [ ] **Step 4: Сохранить правила обработки текста**

После raw transcription:

```rust
let processing_mode = ProcessingMode::from_settings(settings.effective_processing_mode());
let final_text = match text_processing::process_text(
    http_client,
    settings.active_api_key(),
    processing_mode,
    &outcome.text,
).await {
    Ok(text) => text,
    Err(error) => {
        log::error!("Text processing failed: {}", error);
        outcome.text.clone()
    }
};
```

В чистом Local режим всегда `AsSpoken`, поэтому сеть не вызывается. В API fallback выбранный расширенный режим делает одну существующую попытку обработки; при ошибке возвращается raw Whisper text.

- [ ] **Step 5: Упростить `stop_and_transcribe`**

Оставить в `lib.rs` запись, downsample, WAV encode и вычисление duration. Всё от выбора провайдера до history/paste передать в `transcription_pipeline::finish_recording`. Удалить старый inline API-only блок, не меняя существующую функцию `simulate_paste`.

При полной неудаче pipeline вызывает `PendingAudioManager::save_wav`, затем `history.add_failed_entry`. При успехе добавляет обычную запись и не пишет WAV на диск.

- [ ] **Step 6: Добавить fallback-уведомление**

После успешного локального fallback эмитить событие `local-fallback-used` с текстом:

```text
API был недоступен — текст распознан локально
```

- [ ] **Step 7: Запустить проверки**

Run: `cd src-tauri && cargo test transcription_pipeline::tests --lib && cargo test && cargo build`  
Expected: pipeline tests PASS; все Rust tests PASS; build PASS.

- [ ] **Step 8: Закоммитить изменение**

```bash
git add src-tauri/src/transcription_pipeline.rs src-tauri/src/lib.rs src-tauri/src/text_processing.rs
git commit -m "feat: route transcription between api and whisper"
```

## Task 9: Добавить выбор провайдера и управление моделями в UI

**Files:**
- Create: `src/components/ProviderSelector.tsx`
- Create: `src/components/WhisperModelSettings.tsx`
- Modify: `src/App.tsx`
- Modify: `src/App.css`
- Modify: `src/types.ts`

- [ ] **Step 1: Добавить frontend-типы статуса моделей**

```ts
export interface WhisperModelStatus {
  id: LocalModelId;
  installed: boolean;
  active: boolean;
  downloaded_bytes: number;
  total_bytes: number;
  supported: boolean;
}

export interface ModelDownloadProgress {
  id: LocalModelId;
  downloaded_bytes: number;
  total_bytes: number;
}
```

- [ ] **Step 2: Создать `ProviderSelector`**

Компонент принимает `value`, `localAvailable`, `onChange` и рендерит две кнопки `Локально` и `OpenAI API`. Кнопка Local disabled, если ни одна модель не установлена, с подписью `Сначала скачайте модель`.

Ключевая проверяемая разметка:

```tsx
<button
  type="button"
  aria-pressed={value === "local"}
  disabled={!localAvailable}
  onClick={() => onChange("local")}
>
  Локально
</button>
```

- [ ] **Step 3: Создать карточки `WhisperModelSettings`**

Тексты должны совпадать со спецификацией:

```ts
const MODEL_COPY = {
  small: {
    title: "Small",
    description: "Быстрее и легче. Хорошее качество для обычной диктовки. Около 466 МБ.",
  },
  medium: {
    title: "Medium · рекомендуется",
    description: "Точнее распознаёт русскую и сложную речь. Требует больше памяти. Около 1,5 ГБ.",
  },
} as const;
```

Компонент вызывает `download_whisper_model`, `cancel_whisper_download`, `delete_whisper_model`, слушает `model-download-progress` и показывает `42% · 630 МБ из 1,5 ГБ`. Перед удалением вызывает `window.confirm`. Если удаляется active model, сначала выбирает другую установленную; если другой нет — сообщает пользователю, что локальный режим станет недоступен, сохраняет provider `openai`, затем удаляет.

- [ ] **Step 4: Встроить блоки в Settings**

Порядок:

1. Способ распознавания.
2. Local model cards или OpenAI connection settings.
3. Режим текста.
4. Остальные текущие настройки.

`ProcessingModeSelect` получает prop `disabled`. Для Local передавать `true`, value визуально показывать `as_spoken`, ниже текст:

```tsx
<p className="text-xs mt-1" style={{ color: "var(--text-secondary)" }}>
  Расширенная обработка доступна только при распознавании через API.
</p>
```

- [ ] **Step 5: Реализовать продолжение загрузок после запуска**

После `get_whisper_models` любая модель с `downloaded_bytes > 0 && !installed` показывает `Продолжить загрузку`. Никакой автоматической сетевой загрузки без нажатия пользователя не начинать.

- [ ] **Step 6: Запустить frontend build**

Run: `npm run build`  
Expected: TypeScript and Vite PASS.

- [ ] **Step 7: Закоммитить изменение**

```bash
git add src/components/ProviderSelector.tsx src/components/WhisperModelSettings.tsx src/App.tsx src/App.css src/types.ts
git commit -m "feat: add local whisper settings ui"
```

## Task 10: Переделать onboarding на два понятных пути

**Files:**
- Modify: `src/App.tsx`
- Modify: `src/App.css`
- Modify: `src/types.ts`
- Modify: `src-tauri/src/settings.rs`

- [ ] **Step 1: Изменить условие показа onboarding**

Нельзя больше использовать отсутствие API key как единственный признак. Сначала добавить тест совместимости:

```rust
#[test]
fn existing_key_marks_legacy_onboarding_complete() {
    let settings = parse_settings_json(
        r#"{"api_key":"sk-existing","model":"gpt-4o-transcribe"}"#,
    );
    assert!(settings.onboarding_completed);
}
```

Run: `cd src-tauri && cargo test settings::tests::existing_key_marks_legacy_onboarding_complete --lib`  
Expected: FAIL — поле и нормализация отсутствуют.

Добавить сохраняемый признак завершения:

```rust
#[serde(default)]
pub onboarding_completed: bool,
```

и соответствующее поле TypeScript. Вынести чтение в `parse_settings_json`: сначала разобрать `serde_json::Value`, запомнить наличие ключа `onboarding_completed`, затем десериализовать `AppSettings`. Если ключ отсутствовал, но старый `api_key` непустой, установить `onboarding_completed = true`. Для новых default settings значение остаётся `false`.

- [ ] **Step 2: Добавить выбор пути**

Первый шаг onboarding использует отдельное локальное React-состояние `onboardingPath`, чтобы не сохранять Local provider до установки модели:

```tsx
<button onClick={() => setOnboardingPath("local")}>
  Работать локально
</button>
<button onClick={() => setOnboardingPath("openai")}>
  Подключить OpenAI API
</button>
```

Local путь показывает `WhisperModelSettings`; после успешной установки/выбора модели обновляет settings на `transcription_provider: "local"`. API путь сразу обновляет provider на `openai` и показывает существующий `ConnectionSettings`.

- [ ] **Step 3: Исправить `canProceed`**

```ts
const providerReady = settings.transcription_provider === "local"
  ? models.some((model) => model.installed && model.active)
  : apiKeyStatus === "ok";
const canProceed = providerReady && microphoneOk && (isMac ? accessibilityOk : true);
```

При `Начать пользоваться` установить `onboarding_completed: true`, сохранить настройки и открыть историю.

- [ ] **Step 4: Проверить оба пути вручную в dev UI**

Run: `npm run tauri dev`  
Expected:

- Local path не просит API key и не разрешает продолжить без модели.
- OpenAI path требует успешной проверки key как сейчас.
- Existing settings with key do not unexpectedly reopen onboarding.

- [ ] **Step 5: Запустить build и tests**

Run: `npm run build && cd src-tauri && cargo test settings::tests --lib`  
Expected: PASS.

- [ ] **Step 6: Закоммитить изменение**

```bash
git add src/App.tsx src/App.css src/types.ts src-tauri/src/settings.rs
git commit -m "feat: offer local or api onboarding"
```

## Task 11: Добавить статусы overlay, fallback toast и retry в истории

**Files:**
- Modify: `src/overlay/Overlay.tsx`
- Modify: `src/overlay/Overlay.css`
- Modify: `src/App.tsx`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/transcription_pipeline.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Заменить бинарное состояние overlay на текстовый stage**

```ts
type TranscriptionStage = "api" | "retry" | "fallback" | "local";

const STAGE_LABELS: Record<TranscriptionStage, string> = {
  api: "Распознаю через API…",
  retry: "Повторяю запрос…",
  fallback: "Перехожу на локальный режим…",
  local: "Распознаю локально…",
};
```

Overlay слушает `transcription-stage` и после остановки показывает компактный spinner и label. Событие `transcribing` оставить на один релиз как совместимое начальное состояние или удалить одновременно после поиска всех emit/listen usages.

- [ ] **Step 2: Добавить fallback toast в основном окне**

Слушать `local-fallback-used`, показывать зелёное уведомление пять секунд и очищать timer при unmount:

```ts
setPasteFallbackMsg("API был недоступен — текст распознан локально");
```

Использовать отдельное состояние `fallbackMsg`, чтобы оно не конфликтовало с ошибкой автоподстановки.

- [ ] **Step 3: Добавить команду retry**

```rust
#[tauri::command]
pub async fn retry_transcription(
    app: AppHandle,
    history: State<'_, Arc<HistoryManager>>,
    pending: State<'_, Arc<PendingAudioManager>>,
    models: State<'_, Arc<WhisperModelManager>>,
    id: i64,
) -> Result<(), String>
```

Команда получает внутренний pending path только по `id`, проверяет, что canonical path находится внутри pending directory, читает WAV через `hound`, восстанавливает mono `f32` samples, запускает текущий provider pipeline и при успехе вызывает `resolve_failed_entry`. При повторной ошибке обновляет `error_message`, но не создаёт вторую строку истории и не удаляет WAV.

- [ ] **Step 4: Добавить кнопку в failed history card**

```tsx
{entry.status === "failed" && entry.can_retry && (
  <button onClick={() => retryEntry(entry.id)} disabled={retryingId === entry.id}>
    {retryingId === entry.id ? "Повторяю…" : "Повторить"}
  </button>
)}
```

После команды вызвать `loadHistory`. Удаление failed entry должно удалить связанный WAV через backend command.

- [ ] **Step 5: Запустить проверки**

Run: `npm run build && cd src-tauri && cargo test && cargo build`  
Expected: all checks PASS.

- [ ] **Step 6: Закоммитить изменение**

```bash
git add src/overlay/Overlay.tsx src/overlay/Overlay.css src/App.tsx src-tauri/src/commands.rs src-tauri/src/transcription_pipeline.rs src-tauri/src/lib.rs
git commit -m "feat: show transcription progress and retry failures"
```

## Task 12: Провести полную приёмку и обновить документацию

**Files:**
- Modify: `README.md`
- Modify: `docs/TECHNICAL_SPEC.md`
- Modify: `docs/DEVELOPMENT_NOTES.md`

- [ ] **Step 1: Выполнить статические проверки безопасности**

Run:

```bash
rg -n "api_key.*(info|debug|error)|Transcription:" src-tauri/src
rg -n "pending_audio_path" src src-tauri/src
rg -n "ggml-(small|medium)\.bin" src-tauri/src/whisper_models.rs
```

Expected:

- API key value and transcription text are not logged.
- `pending_audio_path` does not appear in TypeScript or serialized frontend structs.
- exactly two production model files are present in the catalog.

- [ ] **Step 2: Запустить полный набор автоматических проверок**

Run:

```bash
npm run build
cd src-tauri && cargo fmt --check
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Expected: all commands exit 0; every test PASS.

- [ ] **Step 3: Выполнить ручную проверку Small**

Run: `npm run tauri dev`

Проверить:

- новый onboarding Local;
- загрузку Small с процентом и объёмом;
- отмену и продолжение;
- диктовку без интернета;
- вставку в Notes и browser input;
- отсутствие WAV после успеха.

- [ ] **Step 4: Выполнить ручную проверку Medium**

Скачать Medium, выбрать её, продиктовать одну и ту же русскую фразу Small и Medium, записать примерное время и визуально проверить качество. Удалить и повторно скачать одну модель, не ломая вторую.

- [ ] **Step 5: Проверить API retry/fallback**

В dev-сборке временно направить transcription base URL на локальный тестовый endpoint, который дважды отвечает 500; не коммитить этот dev override. Проверить stages `api → retry → fallback → local`, вставку текста и toast. Затем вернуть официальный URL и подтвердить `git diff --check` и отсутствие override в diff.

- [ ] **Step 6: Проверить полностью неудачную запись**

Сделать API недоступным и временно переименовать active model вне приложения, выполнить запись, убедиться в failed card и Retry. Вернуть модель, нажать Retry, проверить замену ошибки текстом и удаление pending WAV.

- [ ] **Step 7: Проверить сборку установленного приложения**

Run:

```bash
npm run tauri build -- --target aarch64-apple-darwin --bundles app,dmg
```

Expected: `.app` и `.dmg` созданы; модельные файлы Small/Medium не входят внутрь bundle. Установить `.app`, скачать Small из настроек и выполнить одну локальную диктовку.

- [ ] **Step 8: Обновить документацию**

В `README.md` описать Local/API режимы, размеры моделей, Apple Silicon requirement и отсутствие Terminal. В `TECHNICAL_SPEC.md` обновить потоки транскрибации, настройки, историю и правило семи дней. В `DEVELOPMENT_NOTES.md` записать команды и фактический результат тестов без заявления о ручной проверке, если она не выполнена.

- [ ] **Step 9: Закоммитить документацию**

```bash
git add README.md docs/TECHNICAL_SPEC.md docs/DEVELOPMENT_NOTES.md
git commit -m "docs: document local whisper mode"
```

- [ ] **Step 10: Зафиксировать итоговый verification commit только при необходимости**

Если проверки потребовали исправления кода, повторить Step 2 и закоммитить конкретные файлы сообщением:

```bash
git commit -m "fix: stabilize local whisper release"
```

Не создавать пустой коммит, если исправлений не было.

## Итоговая последовательность пользовательского результата

После Task 5 backend умеет запускать Whisper. После Task 8 запись уже проходит через Local/API/fallback. После Task 10 пользователь может настроить оба пути без API-ключа. После Task 11 видны статусы и доступен Retry. Task 12 подтверждает работу на настоящем Mac и в установленном `.app`.

## Выбранный способ выполнения

Пользователь выбрал вариант 1: в следующем чате выполнять план через subagent-driven development — отдельный агент на каждую задачу и проверка результата основным агентом перед переходом к следующей задаче.

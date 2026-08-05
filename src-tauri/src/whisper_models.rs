use crate::settings::LocalModelId;
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use tauri::Emitter;
use tokio::io::AsyncWriteExt;

#[derive(serde::Deserialize, serde::Serialize)]
struct VerificationReceipt {
    sha256: String,
    expected_bytes: u64,
    modified_unix_seconds: u64,
    modified_subsec_nanos: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ModelFileMetadata {
    bytes: u64,
    modified_unix_seconds: u64,
    modified_subsec_nanos: u32,
}

fn metadata_snapshot(metadata: std::fs::Metadata) -> anyhow::Result<ModelFileMetadata> {
    let modified = metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| anyhow::anyhow!("время изменения модели раньше UNIX epoch"))?;
    Ok(ModelFileMetadata {
        bytes: metadata.len(),
        modified_unix_seconds: modified.as_secs(),
        modified_subsec_nanos: modified.subsec_nanos(),
    })
}

fn model_file_metadata(file: &std::fs::File) -> anyhow::Result<ModelFileMetadata> {
    metadata_snapshot(file.metadata()?)
}

fn ensure_model_file_unchanged(
    before: ModelFileMetadata,
    after: ModelFileMetadata,
) -> anyhow::Result<()> {
    anyhow::ensure!(before == after, "файл модели изменен во время проверки");
    Ok(())
}

fn ensure_model_path_matches(
    path: &std::path::Path,
    verified: ModelFileMetadata,
) -> anyhow::Result<()> {
    let current = metadata_snapshot(std::fs::metadata(path)?)?;
    anyhow::ensure!(current == verified, "путь модели заменен после проверки");
    Ok(())
}

fn receipt_path(model_path: &std::path::Path) -> std::path::PathBuf {
    let mut path = model_path.as_os_str().to_os_string();
    path.push(".verified.json");
    path.into()
}

fn write_file_atomically(path: &std::path::Path, bytes: &[u8]) -> anyhow::Result<()> {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| anyhow::anyhow!("текущее время раньше UNIX epoch"))?
        .as_nanos();
    let mut temporary_name = path.as_os_str().to_os_string();
    temporary_name.push(format!(".tmp-{}-{unique}", std::process::id()));
    let temporary_path = std::path::PathBuf::from(temporary_name);

    let result = (|| -> anyhow::Result<()> {
        let mut temporary = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary_path)?;
        temporary.write_all(bytes)?;
        temporary.sync_all()?;
        drop(temporary);
        std::fs::rename(&temporary_path, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary_path);
    }
    result
}

fn write_verification_receipt(
    path: &std::path::Path,
    spec: &WhisperModelSpec,
    verified: ModelFileMetadata,
) -> anyhow::Result<()> {
    ensure_model_path_matches(path, verified)?;
    let receipt = VerificationReceipt {
        sha256: spec.sha256.to_string(),
        expected_bytes: verified.bytes,
        modified_unix_seconds: verified.modified_unix_seconds,
        modified_subsec_nanos: verified.modified_subsec_nanos,
    };
    let receipt_file = receipt_path(path);
    write_file_atomically(&receipt_file, &serde_json::to_vec(&receipt)?)?;

    if let Err(error) = ensure_model_path_matches(path, verified) {
        let _ = std::fs::remove_file(receipt_file);
        return Err(error);
    }
    Ok(())
}

fn receipt_matches(path: &std::path::Path, spec: &WhisperModelSpec) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(metadata) = model_file_metadata(&file) else {
        return false;
    };
    if ensure_model_path_matches(path, metadata).is_err() {
        return false;
    }
    let Ok(receipt_bytes) = std::fs::read(receipt_path(path)) else {
        return false;
    };
    let Ok(receipt) = serde_json::from_slice::<VerificationReceipt>(&receipt_bytes) else {
        return false;
    };

    receipt.sha256 == spec.sha256
        && receipt.expected_bytes == spec.expected_bytes
        && metadata.bytes == spec.expected_bytes
        && receipt.modified_unix_seconds == metadata.modified_unix_seconds
        && receipt.modified_subsec_nanos == metadata.modified_subsec_nanos
        && ensure_model_path_matches(path, metadata).is_ok()
}

fn model_downloaded_bytes(
    installed: bool,
    total_bytes: u64,
    model_path: &std::path::Path,
    partial_path: &std::path::Path,
) -> u64 {
    if installed {
        return total_bytes;
    }

    std::fs::metadata(partial_path)
        .or_else(|_| std::fs::metadata(model_path))
        .map(|metadata| metadata.len())
        .unwrap_or(0)
}

fn resume_offset(existing_bytes: u64, expected_bytes: u64) -> anyhow::Result<u64> {
    anyhow::ensure!(
        existing_bytes <= expected_bytes,
        "частичная загрузка больше ожидаемого размера модели"
    );
    Ok(existing_bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DownloadResponseMode {
    Append,
    Restart,
}

const DOWNLOAD_SPACE_RESERVE_BYTES: u64 = 100 * 1024 * 1024;

fn required_free_space(mode: DownloadResponseMode, expected_bytes: u64, offset: u64) -> u64 {
    let download_bytes = match mode {
        DownloadResponseMode::Append => expected_bytes - offset,
        DownloadResponseMode::Restart => expected_bytes,
    };
    download_bytes.saturating_add(DOWNLOAD_SPACE_RESERVE_BYTES)
}

fn download_target_path<'a>(
    mode: DownloadResponseMode,
    offset: u64,
    partial_path: &'a std::path::Path,
    restart_path: &'a std::path::Path,
) -> &'a std::path::Path {
    match mode {
        DownloadResponseMode::Append => partial_path,
        DownloadResponseMode::Restart if offset == 0 => partial_path,
        DownloadResponseMode::Restart => restart_path,
    }
}

struct RestartFileCleanup {
    path: std::path::PathBuf,
    armed: bool,
}

impl RestartFileCleanup {
    fn new(path: std::path::PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for RestartFileCleanup {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[derive(Debug)]
struct DownloadCancelled;

impl std::fmt::Display for DownloadCancelled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Загрузка модели отменена")
    }
}

impl std::error::Error for DownloadCancelled {}

#[derive(Debug)]
struct ModelIntegrityError(String);

impl std::fmt::Display for ModelIntegrityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ModelIntegrityError {}

fn ensure_download_not_cancelled(
    cancellation: &std::sync::atomic::AtomicBool,
) -> anyhow::Result<()> {
    if cancellation.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(DownloadCancelled.into());
    }
    Ok(())
}

async fn wait_for_download_cancellation(cancellation: &std::sync::atomic::AtomicBool) {
    loop {
        if cancellation.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
}

async fn await_or_cancel<F>(
    future: F,
    cancellation: &std::sync::atomic::AtomicBool,
) -> anyhow::Result<F::Output>
where
    F: std::future::Future,
{
    let cancellation_future = wait_for_download_cancellation(cancellation);
    futures_util::pin_mut!(future);
    futures_util::pin_mut!(cancellation_future);
    match futures_util::future::select(future, cancellation_future).await {
        futures_util::future::Either::Left((output, _)) => Ok(output),
        futures_util::future::Either::Right(((), _)) => Err(DownloadCancelled.into()),
    }
}

fn ensure_local_whisper_supported(supported: bool) -> anyhow::Result<()> {
    anyhow::ensure!(
        supported,
        "Локальный Whisper поддерживается на Mac с Apple Silicon и Windows 10/11 x64"
    );
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompletePartialOutcome {
    Installed,
    RetryFromStart,
}

fn download_response_mode(
    offset: u64,
    expected_bytes: u64,
    status: reqwest::StatusCode,
    content_range: Option<&str>,
    content_length: Option<u64>,
) -> anyhow::Result<DownloadResponseMode> {
    if status == reqwest::StatusCode::OK {
        return Ok(DownloadResponseMode::Restart);
    }

    anyhow::ensure!(
        status == reqwest::StatusCode::PARTIAL_CONTENT,
        "Не удалось скачать модель: HTTP {status}"
    );
    let content_range = content_range
        .ok_or_else(|| anyhow::anyhow!("Ответ 206 не содержит заголовок Content-Range"))?;
    let range_and_total = content_range
        .strip_prefix("bytes ")
        .ok_or_else(|| anyhow::anyhow!("Некорректный заголовок Content-Range"))?;
    let (range, total) = range_and_total
        .split_once('/')
        .ok_or_else(|| anyhow::anyhow!("Некорректный заголовок Content-Range"))?;
    let (start, end) = range
        .split_once('-')
        .ok_or_else(|| anyhow::anyhow!("Некорректный заголовок Content-Range"))?;
    let start = start
        .parse::<u64>()
        .map_err(|_| anyhow::anyhow!("Некорректный заголовок Content-Range"))?;
    let end = end
        .parse::<u64>()
        .map_err(|_| anyhow::anyhow!("Некорректный заголовок Content-Range"))?;
    let total = total
        .parse::<u64>()
        .map_err(|_| anyhow::anyhow!("Некорректный заголовок Content-Range"))?;

    anyhow::ensure!(
        start == offset,
        "Content-Range начинается с {start}, ожидалось {offset}"
    );
    anyhow::ensure!(
        total == expected_bytes,
        "Content-Range содержит размер {total}, ожидалось {expected_bytes}"
    );
    anyhow::ensure!(
        end >= start && end < total,
        "Content-Range содержит некорректные границы {start}-{end}/{total}"
    );
    if let Some(content_length) = content_length {
        let range_length = end - start + 1;
        anyhow::ensure!(
            content_length == range_length,
            "Content-Length равен {content_length}, ожидалось {range_length}"
        );
    }

    Ok(if offset == 0 {
        DownloadResponseMode::Restart
    } else {
        DownloadResponseMode::Append
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ModelStatus {
    pub id: LocalModelId,
    pub installed: bool,
    pub active: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub supported: bool,
}

#[derive(Clone, serde::Serialize)]
pub struct ModelDownloadProgress {
    pub id: LocalModelId,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

pub struct WhisperModelManager {
    models_dir: std::path::PathBuf,
    operation_locks: std::collections::HashMap<LocalModelId, std::sync::Mutex<()>>,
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
            operation_locks: std::collections::HashMap::from([
                (LocalModelId::Small, std::sync::Mutex::new(())),
                (LocalModelId::Medium, std::sync::Mutex::new(())),
            ]),
            cancellations: std::sync::Mutex::new(std::collections::HashMap::new()),
        })
    }

    fn model_operation_lock(&self, id: LocalModelId) -> std::sync::MutexGuard<'_, ()> {
        self.operation_locks
            .get(&id)
            .expect("operation lock exists for every local model")
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn begin_download(
        &self,
        id: LocalModelId,
    ) -> anyhow::Result<std::sync::Arc<std::sync::atomic::AtomicBool>> {
        let mut cancellations = self
            .cancellations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        anyhow::ensure!(
            !cancellations.contains_key(&id),
            "Загрузка этой модели уже выполняется"
        );

        let token = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        cancellations.insert(id, std::sync::Arc::clone(&token));
        Ok(token)
    }

    fn finish_download(
        &self,
        id: LocalModelId,
        token: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) {
        let mut cancellations = self
            .cancellations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let token_is_current = cancellations
            .get(&id)
            .is_some_and(|current| std::sync::Arc::ptr_eq(current, token));
        if token_is_current {
            cancellations.remove(&id);
        }
    }

    pub fn cancel_download(&self, id: LocalModelId) -> anyhow::Result<()> {
        let cancellations = self
            .cancellations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(token) = cancellations.get(&id) {
            token.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        Ok(())
    }

    fn finalize_downloaded_file(
        &self,
        id: LocalModelId,
        spec: &WhisperModelSpec,
        cancellation: &std::sync::atomic::AtomicBool,
        restart_path: Option<&std::path::Path>,
    ) -> anyhow::Result<()> {
        let _operation_guard = self.model_operation_lock(id);
        let partial_path = self.partial_path(id);
        let model_path = self.model_path(id);
        ensure_download_not_cancelled(cancellation)?;
        let source_path = restart_path.unwrap_or(&partial_path);
        let source_file = std::fs::File::open(source_path)?;
        let verified = verify_open_model_file_cancellable(source_file, spec, Some(cancellation))?;
        ensure_model_path_matches(source_path, verified)?;
        ensure_download_not_cancelled(cancellation)?;

        if let Some(restart_path) = restart_path {
            std::fs::rename(restart_path, &model_path)?;
            ensure_model_path_matches(&model_path, verified)?;
            let _ = std::fs::remove_file(&partial_path);
        } else {
            std::fs::rename(&partial_path, &model_path)?;
        }

        if !cancellation.load(std::sync::atomic::Ordering::SeqCst) {
            cache_verification_receipt(&model_path, spec, verified);
        }
        Ok(())
    }

    fn finalize_existing_complete_partial(
        &self,
        id: LocalModelId,
        spec: &WhisperModelSpec,
        cancellation: &std::sync::atomic::AtomicBool,
    ) -> anyhow::Result<CompletePartialOutcome> {
        match self.finalize_downloaded_file(id, spec, cancellation, None) {
            Ok(()) => Ok(CompletePartialOutcome::Installed),
            Err(error) if error.downcast_ref::<ModelIntegrityError>().is_some() => {
                let _operation_guard = self.model_operation_lock(id);
                ensure_download_not_cancelled(cancellation)?;
                match std::fs::remove_file(self.partial_path(id)) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
                Ok(CompletePartialOutcome::RetryFromStart)
            }
            Err(error) => Err(error),
        }
    }

    pub async fn download_model(
        &self,
        app: &tauri::AppHandle,
        id: LocalModelId,
    ) -> anyhow::Result<()> {
        ensure_local_whisper_supported(local_whisper_supported())?;
        let cancellation = self.begin_download(id)?;
        let result = self.download_registered_model(app, id, &cancellation).await;
        self.finish_download(id, &cancellation);
        result
    }

    async fn download_registered_model(
        &self,
        app: &tauri::AppHandle,
        id: LocalModelId,
        cancellation: &std::sync::atomic::AtomicBool,
    ) -> anyhow::Result<()> {
        let spec = model_spec(id);
        if self.status(id, None).installed {
            return Ok(());
        }

        let partial = self.partial_path(id);
        let existing = partial
            .metadata()
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let mut offset = resume_offset(existing, spec.expected_bytes)?;
        ensure_download_not_cancelled(cancellation)?;
        if offset == spec.expected_bytes {
            match self.finalize_existing_complete_partial(id, &spec, cancellation)? {
                CompletePartialOutcome::Installed => return Ok(()),
                CompletePartialOutcome::RetryFromStart => offset = 0,
            }
        }

        let free = fs2::available_space(&self.models_dir)?;
        if free < required_free_space(DownloadResponseMode::Append, spec.expected_bytes, offset) {
            anyhow::bail!("Недостаточно места для загрузки модели");
        }

        let mut request = reqwest::Client::new().get(spec.download_url);
        if offset > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let response = await_or_cancel(request.send(), cancellation).await??;
        let content_range = response
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .map(|value| {
                value
                    .to_str()
                    .map_err(|_| anyhow::anyhow!("Некорректный заголовок Content-Range"))
            })
            .transpose()?;
        let content_length = response
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .map(|value| {
                value
                    .to_str()
                    .map_err(|_| anyhow::anyhow!("Некорректный заголовок Content-Length"))?
                    .parse::<u64>()
                    .map_err(|_| anyhow::anyhow!("Некорректный заголовок Content-Length"))
            })
            .transpose()?;
        let response_mode = download_response_mode(
            offset,
            spec.expected_bytes,
            response.status(),
            content_range,
            content_length,
        )?;
        ensure_download_not_cancelled(cancellation)?;

        if response_mode == DownloadResponseMode::Restart {
            let free = fs2::available_space(&self.models_dir)?;
            if free < required_free_space(response_mode, spec.expected_bytes, offset) {
                anyhow::bail!("Недостаточно места для повторной загрузки модели");
            }
        }

        let restart_path = self.restart_path(id);
        let target_path = download_target_path(response_mode, offset, &partial, &restart_path);
        let mut restart_cleanup =
            (target_path == restart_path).then(|| RestartFileCleanup::new(restart_path.clone()));
        let mut open_options = tokio::fs::OpenOptions::new();
        open_options.create(true).write(true);
        let mut downloaded_bytes = match response_mode {
            DownloadResponseMode::Append => {
                open_options.append(true);
                offset
            }
            DownloadResponseMode::Restart => {
                open_options.truncate(true);
                0
            }
        };
        ensure_download_not_cancelled(cancellation)?;
        let mut download_file =
            await_or_cancel(open_options.open(target_path), cancellation).await??;
        let mut chunks = response.bytes_stream();

        loop {
            let next_chunk = await_or_cancel(chunks.next(), cancellation).await?;
            let Some(chunk) = next_chunk else {
                break;
            };
            let chunk = chunk?;
            ensure_download_not_cancelled(cancellation)?;
            let next_downloaded = downloaded_bytes
                .checked_add(chunk.len() as u64)
                .ok_or_else(|| anyhow::anyhow!("Размер загружаемой модели переполнен"))?;
            anyhow::ensure!(
                next_downloaded <= spec.expected_bytes,
                "Сервер вернул больше данных, чем ожидаемый размер модели"
            );

            await_or_cancel(download_file.write_all(&chunk), cancellation).await??;
            downloaded_bytes = next_downloaded;
            app.emit(
                "model-download-progress",
                ModelDownloadProgress {
                    id,
                    downloaded_bytes,
                    total_bytes: spec.expected_bytes,
                },
            )?;

            ensure_download_not_cancelled(cancellation)?;
        }

        await_or_cancel(download_file.flush(), cancellation).await??;
        await_or_cancel(download_file.sync_all(), cancellation).await??;
        drop(download_file);
        ensure_download_not_cancelled(cancellation)?;
        self.finalize_downloaded_file(
            id,
            &spec,
            cancellation,
            restart_cleanup.as_ref().map(RestartFileCleanup::path),
        )?;
        if let Some(cleanup) = &mut restart_cleanup {
            cleanup.disarm();
        }
        Ok(())
    }

    pub fn model_path(&self, id: LocalModelId) -> std::path::PathBuf {
        self.models_dir.join(model_spec(id).file_name)
    }

    pub fn partial_path(&self, id: LocalModelId) -> std::path::PathBuf {
        self.models_dir
            .join(format!("{}.partial", model_spec(id).file_name))
    }

    fn restart_path(&self, id: LocalModelId) -> std::path::PathBuf {
        self.models_dir
            .join(format!("{}.restart", model_spec(id).file_name))
    }

    pub fn status(&self, id: LocalModelId, active_model: Option<LocalModelId>) -> ModelStatus {
        let _operation_guard = self.model_operation_lock(id);
        let spec = model_spec(id);
        let model_path = self.model_path(id);
        let partial_path = self.partial_path(id);
        let installed = verify_model_file_with_receipt(&model_path, &spec).is_ok();
        let downloaded_bytes =
            model_downloaded_bytes(installed, spec.expected_bytes, &model_path, &partial_path);

        ModelStatus {
            id,
            installed,
            active: active_model == Some(id),
            downloaded_bytes,
            total_bytes: spec.expected_bytes,
            supported: local_whisper_supported(),
        }
    }

    pub fn delete_model(&self, id: LocalModelId) -> anyhow::Result<()> {
        let _cancellations_guard = self
            .cancellations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        anyhow::ensure!(
            !_cancellations_guard.contains_key(&id),
            "Нельзя удалить модель, пока идёт загрузка"
        );
        let _operation_guard = self.model_operation_lock(id);
        for path in [
            self.model_path(id),
            self.partial_path(id),
            self.restart_path(id),
            receipt_path(&self.model_path(id)),
        ] {
            match std::fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

fn verify_open_model_file(
    file: std::fs::File,
    spec: &WhisperModelSpec,
) -> anyhow::Result<ModelFileMetadata> {
    verify_open_model_file_cancellable(file, spec, None)
}

fn verify_open_model_file_cancellable(
    file: std::fs::File,
    spec: &WhisperModelSpec,
    cancellation: Option<&std::sync::atomic::AtomicBool>,
) -> anyhow::Result<ModelFileMetadata> {
    if let Some(cancellation) = cancellation {
        ensure_download_not_cancelled(cancellation)?;
    }
    let before = model_file_metadata(&file)?;
    if before.bytes != spec.expected_bytes {
        return Err(ModelIntegrityError(format!(
            "неверный размер модели: ожидалось {} байт, получено {}",
            spec.expected_bytes, before.bytes,
        ))
        .into());
    }

    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        if let Some(cancellation) = cancellation {
            ensure_download_not_cancelled(cancellation)?;
        }
        let bytes_read = reader.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }
    let after = model_file_metadata(reader.get_ref())?;
    ensure_model_file_unchanged(before, after)?;
    if let Some(cancellation) = cancellation {
        ensure_download_not_cancelled(cancellation)?;
    }

    let actual_sha256 = format!("{:x}", hasher.finalize());
    if actual_sha256 != spec.sha256 {
        return Err(ModelIntegrityError(format!(
            "неверный SHA-256 модели: ожидалось {}, получено {actual_sha256}",
            spec.sha256
        ))
        .into());
    }

    Ok(after)
}

pub fn verify_model_file(path: &std::path::Path, spec: &WhisperModelSpec) -> anyhow::Result<()> {
    let file = std::fs::File::open(path)?;
    verify_open_model_file(file, spec).map(|_| ())
}

fn verify_model_file_with_receipt(
    path: &std::path::Path,
    spec: &WhisperModelSpec,
) -> anyhow::Result<()> {
    if receipt_matches(path, spec) {
        return Ok(());
    }

    let file = std::fs::File::open(path)?;
    let verified = verify_open_model_file(file, spec)?;
    cache_verification_receipt(path, spec, verified);
    Ok(())
}

fn cache_verification_receipt(
    path: &std::path::Path,
    spec: &WhisperModelSpec,
    verified: ModelFileMetadata,
) {
    if let Err(error) = write_verification_receipt(path, spec, verified) {
        log::warn!("Не удалось сохранить кэш проверки Whisper-модели: {error}");
    }
}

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
            download_url:
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
            expected_bytes: 487_601_967,
            sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        },
        LocalModelId::Medium => WhisperModelSpec {
            id,
            file_name: "ggml-medium.bin",
            download_url:
                "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
            expected_bytes: 1_533_763_059,
            sha256: "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208",
        },
    }
}

fn local_whisper_supported_for(target_os: &str, target_arch: &str) -> bool {
    matches!(
        (target_os, target_arch),
        ("macos", "aarch64") | ("windows", "x86_64")
    )
}

pub fn local_whisper_supported() -> bool {
    local_whisper_supported_for(std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_model_dir(label: &str) -> std::path::PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "voice-dictation-whisper-models-{label}-{}-{unique}",
            std::process::id()
        ))
    }

    fn tiny_model_spec(sha256: &'static str) -> WhisperModelSpec {
        WhisperModelSpec {
            id: LocalModelId::Small,
            file_name: "tiny-model.bin",
            download_url: "https://example.invalid/tiny-model.bin",
            expected_bytes: 5,
            sha256,
        }
    }

    #[test]
    fn local_whisper_supports_apple_silicon_and_windows_x64() {
        assert!(local_whisper_supported_for("macos", "aarch64"));
        assert!(local_whisper_supported_for("windows", "x86_64"));
        assert!(!local_whisper_supported_for("macos", "x86_64"));
        assert!(!local_whisper_supported_for("windows", "aarch64"));
        assert!(!local_whisper_supported_for("linux", "x86_64"));
    }

    #[test]
    fn resume_uses_existing_partial_length() {
        assert_eq!(resume_offset(0, 487_601_967).unwrap(), 0);
        assert_eq!(resume_offset(12_345, 487_601_967).unwrap(), 12_345);
    }

    #[test]
    fn resume_rejects_partial_larger_than_model() {
        assert!(resume_offset(500_000_000, 487_601_967).is_err());
    }

    #[test]
    fn response_mode_appends_matching_partial_content() {
        assert_eq!(
            download_response_mode(
                12_345,
                487_601_967,
                reqwest::StatusCode::PARTIAL_CONTENT,
                Some("bytes 12345-487601966/487601967"),
                Some(487_589_622),
            )
            .unwrap(),
            DownloadResponseMode::Append
        );
    }

    #[test]
    fn response_mode_restarts_when_server_ignores_range() {
        assert_eq!(
            download_response_mode(12_345, 487_601_967, reqwest::StatusCode::OK, None, None)
                .unwrap(),
            DownloadResponseMode::Restart
        );
    }

    #[test]
    fn response_mode_rejects_wrong_content_range_start() {
        let error = download_response_mode(
            12_345,
            487_601_967,
            reqwest::StatusCode::PARTIAL_CONTENT,
            Some("bytes 0-487601966/487601967"),
            Some(487_601_967),
        )
        .unwrap_err();

        assert!(error.to_string().contains("Content-Range"));
    }

    #[test]
    fn response_mode_rejects_partial_content_without_range() {
        let error = download_response_mode(
            12_345,
            487_601_967,
            reqwest::StatusCode::PARTIAL_CONTENT,
            None,
            None,
        )
        .unwrap_err();

        assert!(error.to_string().contains("Content-Range"));
    }

    #[test]
    fn response_mode_rejects_malformed_content_range() {
        for content_range in [
            "items 12345-487601966/487601967",
            "bytes nope-487601966/487601967",
            "bytes 12345-nope/487601967",
            "bytes 12345-487601966/nope",
        ] {
            assert!(download_response_mode(
                12_345,
                487_601_967,
                reqwest::StatusCode::PARTIAL_CONTENT,
                Some(content_range),
                None,
            )
            .is_err());
        }
    }

    #[test]
    fn response_mode_rejects_invalid_content_range_bounds_and_total() {
        for content_range in [
            "bytes 12345-12344/487601967",
            "bytes 12345-487601967/487601967",
            "bytes 12345-487601966/999999999",
        ] {
            assert!(download_response_mode(
                12_345,
                487_601_967,
                reqwest::StatusCode::PARTIAL_CONTENT,
                Some(content_range),
                None,
            )
            .is_err());
        }
    }

    #[test]
    fn response_mode_rejects_wrong_partial_content_length() {
        let error = download_response_mode(
            12_345,
            487_601_967,
            reqwest::StatusCode::PARTIAL_CONTENT,
            Some("bytes 12345-487601966/487601967"),
            Some(1),
        )
        .unwrap_err();

        assert!(error.to_string().contains("Content-Length"));
    }

    #[test]
    fn response_mode_restarts_for_valid_partial_content_from_zero() {
        assert_eq!(
            download_response_mode(
                0,
                487_601_967,
                reqwest::StatusCode::PARTIAL_CONTENT,
                Some("bytes 0-487601966/487601967"),
                Some(487_601_967),
            )
            .unwrap(),
            DownloadResponseMode::Restart
        );
    }

    #[test]
    fn response_mode_rejects_other_success_statuses() {
        assert!(download_response_mode(
            0,
            487_601_967,
            reqwest::StatusCode::NO_CONTENT,
            None,
            None,
        )
        .is_err());
    }

    #[test]
    fn quality_restart_uses_temporary_target_and_cleanup_preserves_partial() {
        let dir = temp_model_dir("restart-target");
        std::fs::create_dir_all(&dir).unwrap();
        let partial_path = dir.join("model.partial");
        let restart_path = dir.join("model.restart");
        std::fs::write(&partial_path, b"old partial").unwrap();
        std::fs::write(&restart_path, b"new restart").unwrap();

        assert_eq!(
            download_target_path(
                DownloadResponseMode::Restart,
                12_345,
                &partial_path,
                &restart_path
            ),
            restart_path
        );
        assert_eq!(
            download_target_path(
                DownloadResponseMode::Append,
                12_345,
                &partial_path,
                &restart_path
            ),
            partial_path
        );

        {
            let _cleanup = RestartFileCleanup::new(restart_path.clone());
        }
        assert_eq!(std::fs::read(&partial_path).unwrap(), b"old partial");
        assert!(!restart_path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn initial_download_uses_partial_target_so_cancellation_preserves_bytes() {
        let partial_path = std::path::Path::new("model.bin.partial");
        let restart_path = std::path::Path::new("model.bin.restart");

        assert_eq!(
            download_target_path(DownloadResponseMode::Restart, 0, partial_path, restart_path),
            partial_path
        );
    }

    #[test]
    fn quality_restart_requires_space_for_full_second_file() {
        assert_eq!(
            required_free_space(DownloadResponseMode::Append, 1_000, 400),
            600 + DOWNLOAD_SPACE_RESERVE_BYTES
        );
        assert_eq!(
            required_free_space(DownloadResponseMode::Restart, 1_000, 400),
            1_000 + DOWNLOAD_SPACE_RESERVE_BYTES
        );
    }

    #[test]
    fn quality_corrupt_complete_partial_is_removed_for_clean_retry() {
        let dir = temp_model_dir("corrupt-complete-retry");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        let partial_path = manager.partial_path(LocalModelId::Small);
        std::fs::write(&partial_path, b"bad!!").unwrap();
        let cancellation = std::sync::atomic::AtomicBool::new(false);

        let outcome = manager
            .finalize_existing_complete_partial(LocalModelId::Small, &spec, &cancellation)
            .unwrap();

        assert_eq!(outcome, CompletePartialOutcome::RetryFromStart);
        assert!(!partial_path.exists());
        assert!(!manager.model_path(LocalModelId::Small).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn quality_cancelled_complete_partial_is_preserved() {
        let dir = temp_model_dir("cancelled-complete");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        let partial_path = manager.partial_path(LocalModelId::Small);
        std::fs::write(&partial_path, b"valid").unwrap();
        let cancellation = std::sync::atomic::AtomicBool::new(true);

        let error = manager
            .finalize_existing_complete_partial(LocalModelId::Small, &spec, &cancellation)
            .unwrap_err();

        assert!(error.to_string().contains("отменена"));
        assert!(partial_path.exists());
        assert!(!manager.model_path(LocalModelId::Small).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn quality_platform_guard_rejects_unsupported_host() {
        let error = ensure_local_whisper_supported(false).unwrap_err();
        assert!(error.to_string().contains("Apple Silicon"));
    }

    #[test]
    fn quality_receipt_cache_failure_does_not_invalidate_model() {
        let dir = temp_model_dir("receipt-cache-failure");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        std::fs::create_dir(receipt_path(&path)).unwrap();

        verify_model_file_with_receipt(&path, &spec).unwrap();
        verify_model_file_with_receipt(&path, &spec).unwrap();

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn quality_finalize_succeeds_when_receipt_cache_cannot_be_written() {
        let dir = temp_model_dir("finalize-receipt-cache-failure");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        let partial_path = manager.partial_path(LocalModelId::Small);
        let model_path = manager.model_path(LocalModelId::Small);
        std::fs::write(&partial_path, b"valid").unwrap();
        std::fs::create_dir(receipt_path(&model_path)).unwrap();
        let cancellation = std::sync::atomic::AtomicBool::new(false);

        manager
            .finalize_downloaded_file(LocalModelId::Small, &spec, &cancellation, None)
            .unwrap();

        assert_eq!(std::fs::read(model_path).unwrap(), b"valid");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn download_state_rejects_duplicate_registration_and_cleans_up() {
        let dir = temp_model_dir("duplicate-download");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let token = manager.begin_download(LocalModelId::Small).unwrap();

        let error = manager.begin_download(LocalModelId::Small).unwrap_err();
        assert!(error.to_string().contains("уже выполняется"));

        manager.finish_download(LocalModelId::Small, &token);
        let next_token = manager.begin_download(LocalModelId::Small).unwrap();
        manager.finish_download(LocalModelId::Small, &next_token);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn download_state_cancel_is_idempotent() {
        let dir = temp_model_dir("cancel-download");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let token = manager.begin_download(LocalModelId::Small).unwrap();

        manager.cancel_download(LocalModelId::Small).unwrap();
        manager.cancel_download(LocalModelId::Small).unwrap();

        assert!(token.load(std::sync::atomic::Ordering::SeqCst));
        manager.finish_download(LocalModelId::Small, &token);
        manager.cancel_download(LocalModelId::Small).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn download_state_blocks_delete_while_active() {
        let dir = temp_model_dir("delete-active-download");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let partial_path = manager.partial_path(LocalModelId::Small);
        std::fs::write(&partial_path, b"partial").unwrap();
        let token = manager.begin_download(LocalModelId::Small).unwrap();

        let error = manager.delete_model(LocalModelId::Small).unwrap_err();

        assert!(error.to_string().contains("идёт загрузка"));
        assert!(partial_path.exists());
        manager.finish_download(LocalModelId::Small, &token);
        manager.delete_model(LocalModelId::Small).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn finalize_complete_partial_moves_file_and_writes_receipt() {
        let dir = temp_model_dir("finalize-partial");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        let partial_path = manager.partial_path(LocalModelId::Small);
        let model_path = manager.model_path(LocalModelId::Small);
        std::fs::write(&partial_path, b"valid").unwrap();
        let cancellation = std::sync::atomic::AtomicBool::new(false);

        manager
            .finalize_downloaded_file(LocalModelId::Small, &spec, &cancellation, None)
            .unwrap();

        assert!(!partial_path.exists());
        assert_eq!(std::fs::read(&model_path).unwrap(), b"valid");
        assert!(receipt_path(&model_path).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn catalog_contains_multilingual_small_and_medium() {
        let small = model_spec(LocalModelId::Small);
        let medium = model_spec(LocalModelId::Medium);

        assert_eq!(small.id, LocalModelId::Small);
        assert_eq!(small.file_name, "ggml-small.bin");
        assert_eq!(
            small.download_url,
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin"
        );
        assert_eq!(small.expected_bytes, 487_601_967);
        assert_eq!(
            small.sha256,
            "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"
        );
        assert_eq!(medium.id, LocalModelId::Medium);
        assert_eq!(medium.file_name, "ggml-medium.bin");
        assert_eq!(
            medium.download_url,
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin"
        );
        assert_eq!(medium.expected_bytes, 1_533_763_059);
        assert_eq!(
            medium.sha256,
            "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208"
        );
        assert!(!small.file_name.contains(".en"));
        assert!(!medium.file_name.contains(".en"));

        for sha256 in [small.sha256, medium.sha256] {
            assert_eq!(sha256.len(), 64);
            assert!(sha256
                .chars()
                .all(|character| character.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn missing_model_is_not_installed() {
        let dir = temp_model_dir("missing");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();

        assert!(!manager.status(LocalModelId::Small, None).installed);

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

    #[test]
    fn verify_file_accepts_matching_sha256() {
        let dir = temp_model_dir("valid-sha");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");

        verify_model_file(&path, &spec).unwrap();

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn changed_open_file_metadata_is_rejected() {
        let dir = temp_model_dir("changed-handle");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let before = model_file_metadata(&file).unwrap();

        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"!")
            .unwrap();
        let after = model_file_metadata(&file).unwrap();

        let error = ensure_model_file_unchanged(before, after).unwrap_err();
        assert!(error.to_string().contains("изменен"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn successful_verification_writes_receipt() {
        let dir = temp_model_dir("receipt");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");

        verify_model_file_with_receipt(&path, &spec).unwrap();

        let receipt_path = dir.join("tiny-model.bin.verified.json");
        let receipt: serde_json::Value =
            serde_json::from_slice(&std::fs::read(receipt_path).unwrap()).unwrap();
        assert_eq!(receipt["sha256"], spec.sha256);
        assert_eq!(receipt["expected_bytes"], spec.expected_bytes);
        assert!(receipt["modified_unix_seconds"].is_number());
        assert!(receipt["modified_subsec_nanos"].is_number());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn replaced_model_path_is_rejected_before_receipt_write() {
        let dir = temp_model_dir("replaced-before-receipt");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let verified_file = std::fs::File::open(&path).unwrap();
        let verified_metadata = model_file_metadata(&verified_file).unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");

        std::fs::rename(&path, dir.join("original.bin")).unwrap();
        std::fs::write(&path, b"bad!!").unwrap();
        let replacement_modified = std::time::UNIX_EPOCH
            + std::time::Duration::new(
                verified_metadata.modified_unix_seconds + 1,
                verified_metadata.modified_subsec_nanos,
            );
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(replacement_modified))
            .unwrap();

        let error = write_verification_receipt(&path, &spec, verified_metadata).unwrap_err();

        assert!(error.to_string().contains("заменен"));
        assert!(!receipt_path(&path).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn matching_receipt_avoids_rehashing_model() {
        let dir = temp_model_dir("receipt-cache");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        verify_model_file_with_receipt(&path, &spec).unwrap();
        let verified_modified = std::fs::metadata(&path).unwrap().modified().unwrap();

        std::fs::write(&path, b"bad!!").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(verified_modified))
            .unwrap();

        verify_model_file_with_receipt(&path, &spec).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupted_receipt_does_not_prove_model_is_valid() {
        let dir = temp_model_dir("corrupted-receipt");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        verify_model_file_with_receipt(&path, &spec).unwrap();

        std::fs::write(receipt_path(&path), b"not-json").unwrap();
        std::fs::write(&path, b"bad!!").unwrap();

        let error = verify_model_file_with_receipt(&path, &spec).unwrap_err();
        assert!(error.to_string().contains("SHA-256"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn stale_receipt_does_not_prove_model_is_valid() {
        let dir = temp_model_dir("stale-receipt");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tiny-model.bin");
        std::fs::write(&path, b"valid").unwrap();
        let spec =
            tiny_model_spec("ec654fac9599f62e79e2706abef23dfb7c07c08185aa86db4d8695f0b718d1b3");
        verify_model_file_with_receipt(&path, &spec).unwrap();
        let verified_modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        let receipt_file = receipt_path(&path);
        let mut receipt: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&receipt_file).unwrap()).unwrap();

        receipt["sha256"] = serde_json::Value::String("outdated".to_string());
        std::fs::write(&receipt_file, serde_json::to_vec(&receipt).unwrap()).unwrap();
        std::fs::write(&path, b"bad!!").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(verified_modified))
            .unwrap();

        let error = verify_model_file_with_receipt(&path, &spec).unwrap_err();
        assert!(error.to_string().contains("SHA-256"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn partial_download_is_reported_but_not_installed() {
        let dir = temp_model_dir("partial-status");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        std::fs::write(manager.partial_path(LocalModelId::Small), b"partial").unwrap();

        let status = manager.status(LocalModelId::Small, None);

        assert_eq!(status.id, LocalModelId::Small);
        assert!(!status.installed);
        assert_eq!(status.downloaded_bytes, 7);
        assert_eq!(
            status.total_bytes,
            model_spec(LocalModelId::Small).expected_bytes
        );
        assert_eq!(status.supported, local_whisper_supported());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn installed_model_reports_total_bytes_with_stale_partial() {
        let dir = temp_model_dir("installed-progress");
        std::fs::create_dir_all(&dir).unwrap();
        let model_path = dir.join("model.bin");
        let partial_path = dir.join("model.bin.partial");
        std::fs::write(&model_path, b"complete").unwrap();
        std::fs::write(&partial_path, b"stale").unwrap();

        let downloaded = model_downloaded_bytes(true, 123, &model_path, &partial_path);

        assert_eq!(downloaded, 123);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn status_active_is_determined_by_argument() {
        let dir = temp_model_dir("active-status");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();

        assert!(!manager.status(LocalModelId::Small, None).active);
        assert!(
            manager
                .status(LocalModelId::Small, Some(LocalModelId::Small))
                .active
        );
        assert!(
            !manager
                .status(LocalModelId::Medium, Some(LocalModelId::Small))
                .active
        );
        assert!(
            manager
                .status(LocalModelId::Medium, Some(LocalModelId::Medium))
                .active
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn delete_model_removes_model_partial_and_receipt() {
        let dir = temp_model_dir("delete");
        let manager = WhisperModelManager::new_in_dir(dir.clone()).unwrap();
        let model_path = manager.model_path(LocalModelId::Small);
        let partial_path = manager.partial_path(LocalModelId::Small);
        let receipt_path = receipt_path(&model_path);
        std::fs::write(&model_path, b"model").unwrap();
        std::fs::write(&partial_path, b"partial").unwrap();
        std::fs::write(&receipt_path, b"receipt").unwrap();

        manager.delete_model(LocalModelId::Small).unwrap();
        manager.delete_model(LocalModelId::Small).unwrap();

        assert!(!model_path.exists());
        assert!(!partial_path.exists());
        assert!(!receipt_path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn status_and_delete_share_per_model_operation_lock() {
        let dir = temp_model_dir("operation-lock");
        let manager = std::sync::Arc::new(WhisperModelManager::new_in_dir(dir.clone()).unwrap());

        let status_manager = std::sync::Arc::clone(&manager);
        let status_guard = manager.model_operation_lock(LocalModelId::Small);
        let (status_started_tx, status_started_rx) = std::sync::mpsc::channel();
        let (status_done_tx, status_done_rx) = std::sync::mpsc::channel();
        let status_thread = std::thread::spawn(move || {
            status_started_tx.send(()).unwrap();
            status_manager.status(LocalModelId::Small, None);
            status_done_tx.send(()).unwrap();
        });
        status_started_rx.recv().unwrap();
        assert_eq!(
            status_done_rx.recv_timeout(std::time::Duration::from_millis(50)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        );
        drop(status_guard);
        status_done_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        status_thread.join().unwrap();

        let delete_manager = std::sync::Arc::clone(&manager);
        let delete_guard = manager.model_operation_lock(LocalModelId::Small);
        let (delete_started_tx, delete_started_rx) = std::sync::mpsc::channel();
        let (delete_done_tx, delete_done_rx) = std::sync::mpsc::channel();
        let delete_thread = std::thread::spawn(move || {
            delete_started_tx.send(()).unwrap();
            delete_manager.delete_model(LocalModelId::Small).unwrap();
            delete_done_tx.send(()).unwrap();
        });
        delete_started_rx.recv().unwrap();
        assert_eq!(
            delete_done_rx.recv_timeout(std::time::Duration::from_millis(50)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        );
        drop(delete_guard);
        delete_done_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        delete_thread.join().unwrap();

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn different_models_have_independent_operation_locks() {
        let dir = temp_model_dir("independent-locks");
        let manager = std::sync::Arc::new(WhisperModelManager::new_in_dir(dir.clone()).unwrap());
        let small_guard = manager.model_operation_lock(LocalModelId::Small);
        let medium_manager = std::sync::Arc::clone(&manager);
        let (done_tx, done_rx) = std::sync::mpsc::channel();

        let medium_thread = std::thread::spawn(move || {
            medium_manager.delete_model(LocalModelId::Medium).unwrap();
            done_tx.send(()).unwrap();
        });

        done_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        medium_thread.join().unwrap();
        drop(small_guard);
        let _ = std::fs::remove_dir_all(dir);
    }
}

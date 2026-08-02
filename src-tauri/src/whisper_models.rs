use crate::settings::LocalModelId;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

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

    pub(crate) fn model_operation_lock(&self, id: LocalModelId) -> std::sync::MutexGuard<'_, ()> {
        self.operation_locks
            .get(&id)
            .expect("operation lock exists for every local model")
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn model_path(&self, id: LocalModelId) -> std::path::PathBuf {
        self.models_dir.join(model_spec(id).file_name)
    }

    pub fn partial_path(&self, id: LocalModelId) -> std::path::PathBuf {
        self.models_dir
            .join(format!("{}.partial", model_spec(id).file_name))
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
        let _operation_guard = self.model_operation_lock(id);
        for path in [
            self.model_path(id),
            self.partial_path(id),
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
    let before = model_file_metadata(&file)?;
    anyhow::ensure!(
        before.bytes == spec.expected_bytes,
        "неверный размер модели: ожидалось {} байт, получено {}",
        spec.expected_bytes,
        before.bytes,
    );

    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let bytes_read = reader.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }
    let after = model_file_metadata(reader.get_ref())?;
    ensure_model_file_unchanged(before, after)?;

    let actual_sha256 = format!("{:x}", hasher.finalize());
    anyhow::ensure!(
        actual_sha256 == spec.sha256,
        "неверный SHA-256 модели: ожидалось {}, получено {actual_sha256}",
        spec.sha256
    );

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
    write_verification_receipt(path, spec, verified)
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

pub fn local_whisper_supported() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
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

use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const SEVEN_DAYS_MS: u64 = 7 * 24 * 60 * 60 * 1000;

pub struct PendingAudioManager {
    dir: PathBuf,
    counter: AtomicU64,
}

impl PendingAudioManager {
    pub fn new() -> Result<Self> {
        Self::new_in_dir(crate::data_dir().join("pending-audio"))
    }

    pub fn new_in_dir(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            counter: AtomicU64::new(0),
        })
    }

    pub fn save_wav(&self, wav_data: &[u8]) -> Result<PathBuf> {
        let timestamp = current_unix_millis()?;
        let counter = self.counter.fetch_add(1, Ordering::Relaxed);
        let filename = format!("pending-{timestamp}-{counter}.wav");
        let path = self.dir.join(filename);
        let temporary_path = path.with_extension("wav.tmp");

        std::fs::write(&temporary_path, wav_data)?;
        std::fs::rename(&temporary_path, &path)?;
        Ok(path)
    }

    pub fn cleanup_expired(&self) -> Result<Vec<PathBuf>> {
        let cutoff = current_unix_millis()?.saturating_sub(SEVEN_DAYS_MS);
        self.cleanup_before(cutoff)
    }

    pub fn cleanup_before(&self, cutoff_unix_millis: u64) -> Result<Vec<PathBuf>> {
        let mut removed = Vec::new();
        for entry in std::fs::read_dir(&self.dir)? {
            let path = entry?.path();
            let Some(timestamp) = pending_timestamp(&path) else {
                continue;
            };
            if timestamp < cutoff_unix_millis && self.remove_if_managed(&path)? {
                removed.push(path);
            }
        }
        Ok(removed)
    }

    pub fn remove_if_managed(&self, path: &Path) -> Result<bool> {
        let canonical_dir = self.dir.canonicalize()?;
        let canonical_path = match path.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        if !canonical_path.starts_with(&canonical_dir) {
            return Ok(false);
        }
        std::fs::remove_file(canonical_path)?;
        Ok(true)
    }
}

fn current_unix_millis() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64)
}

fn pending_timestamp(path: &Path) -> Option<u64> {
    let name = path.file_name()?.to_str()?;
    let stem = name.strip_prefix("pending-")?.strip_suffix(".wav")?;
    let (timestamp, counter) = stem.split_once('-')?;
    if timestamp.is_empty()
        || counter.is_empty()
        || timestamp.contains('-')
        || counter.contains('-')
        || !timestamp.bytes().all(|byte| byte.is_ascii_digit())
        || !counter.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    timestamp.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_pending_dir(test_name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "voice-dictation-pending-audio-{}-{}",
            test_name,
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ))
    }

    #[test]
    fn cleanup_removes_only_files_older_than_seven_days() {
        let dir = temp_pending_dir("cleanup");
        let manager = PendingAudioManager::new_in_dir(dir.clone()).unwrap();
        let now_ms = 1_800_000_000_000_u64;
        let old = dir.join(format!(
            "pending-{}-1.wav",
            now_ms - 8 * 24 * 60 * 60 * 1000
        ));
        let fresh = dir.join(format!("pending-{now_ms}-2.wav"));
        std::fs::write(&old, b"old").unwrap();
        std::fs::write(&fresh, b"fresh").unwrap();

        let removed = manager
            .cleanup_before(now_ms - 7 * 24 * 60 * 60 * 1000)
            .unwrap();

        assert_eq!(removed, vec![old]);
        assert!(fresh.exists());
    }
}

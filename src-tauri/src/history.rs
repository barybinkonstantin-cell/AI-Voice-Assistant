use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use rusqlite_migration::{Migrations, M};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;

static MIGRATIONS: &[M] = &[
    M::up(
        "CREATE TABLE IF NOT EXISTS transcriptions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            text TEXT NOT NULL,
            model TEXT NOT NULL,
            timestamp INTEGER NOT NULL,
            duration_ms INTEGER
        );",
    ),
    M::up("ALTER TABLE transcriptions ADD COLUMN audio_path TEXT;"),
    M::up(
        "ALTER TABLE transcriptions ADD COLUMN processing_mode TEXT NOT NULL DEFAULT 'as_spoken';",
    ),
    M::up(
        "CREATE TABLE transcriptions_new (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            text TEXT NOT NULL,
            transcription_model TEXT NOT NULL,
            processing_mode TEXT NOT NULL,
            timestamp INTEGER NOT NULL,
            duration_ms INTEGER
        );
        INSERT INTO transcriptions_new (id, text, transcription_model, processing_mode, timestamp, duration_ms)
        SELECT id, text, model, processing_mode, timestamp, duration_ms FROM transcriptions;
        DROP TABLE transcriptions;
        ALTER TABLE transcriptions_new RENAME TO transcriptions;",
    ),
    M::up(
        "ALTER TABLE transcriptions ADD COLUMN status TEXT NOT NULL DEFAULT 'success';
        ALTER TABLE transcriptions ADD COLUMN error_message TEXT;
        ALTER TABLE transcriptions ADD COLUMN pending_audio_path TEXT;",
    ),
];

#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub text: String,
    pub transcription_model: String,
    pub processing_mode: String,
    pub timestamp: i64,
    pub duration_ms: Option<i64>,
    pub status: String,
    pub error_message: Option<String>,
    pub can_retry: bool,
}

pub struct HistoryManager {
    conn: Mutex<Connection>,
}

impl HistoryManager {
    pub fn new() -> Result<Self> {
        Self::new_in_dir(crate::data_dir())
    }

    fn new_in_dir(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;

        let db_path = data_dir.join("history.db");

        let mut conn = Connection::open(&db_path)?;
        let migrations = Migrations::new(MIGRATIONS.to_vec());
        migrations.to_latest(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn add_entry(
        &self,
        text: &str,
        transcription_model: &str,
        processing_mode: &str,
        duration_ms: Option<i64>,
    ) -> Result<HistoryEntry> {
        let conn = self.conn.lock().unwrap();
        let timestamp = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT INTO transcriptions (text, transcription_model, processing_mode, timestamp, duration_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![text, transcription_model, processing_mode, timestamp, duration_ms],
        )?;
        let id = conn.last_insert_rowid();
        Ok(HistoryEntry {
            id,
            text: text.to_string(),
            transcription_model: transcription_model.to_string(),
            processing_mode: processing_mode.to_string(),
            timestamp,
            duration_ms,
            status: "success".to_string(),
            error_message: None,
            can_retry: false,
        })
    }

    pub fn add_failed_entry(
        &self,
        error_message: &str,
        pending_audio_path: &str,
        duration_ms: Option<i64>,
    ) -> Result<HistoryEntry> {
        let conn = self.conn.lock().unwrap();
        let timestamp = chrono::Utc::now().timestamp();
        let text = format!("[Error: {error_message}]");
        conn.execute(
            "INSERT INTO transcriptions (
                text, transcription_model, processing_mode, timestamp, duration_ms,
                status, error_message, pending_audio_path
            ) VALUES (?1, ?2, ?3, ?4, ?5, 'failed', ?6, ?7)",
            rusqlite::params![
                text,
                "",
                "as_spoken",
                timestamp,
                duration_ms,
                error_message,
                pending_audio_path,
            ],
        )?;
        let id = conn.last_insert_rowid();
        Ok(HistoryEntry {
            id,
            text,
            transcription_model: String::new(),
            processing_mode: "as_spoken".to_string(),
            timestamp,
            duration_ms,
            status: "failed".to_string(),
            error_message: Some(error_message.to_string()),
            can_retry: true,
        })
    }

    pub fn get_entries(&self) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, text, transcription_model, processing_mode, timestamp, duration_ms,
                    status, error_message, pending_audio_path
             FROM transcriptions ORDER BY timestamp DESC",
        )?;
        let entries = stmt
            .query_map([], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    transcription_model: row.get(2)?,
                    processing_mode: row.get(3)?,
                    timestamp: row.get(4)?,
                    duration_ms: row.get(5)?,
                    status: row.get(6)?,
                    error_message: row.get(7)?,
                    can_retry: row.get::<_, Option<String>>(8)?.is_some(),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    pub fn delete_entry(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM transcriptions WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn pending_audio_path(&self, id: i64) -> Result<Option<PathBuf>> {
        let conn = self.conn.lock().unwrap();
        let path = conn
            .query_row(
                "SELECT pending_audio_path FROM transcriptions WHERE id = ?1",
                [id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
        Ok(path.map(PathBuf::from))
    }

    pub fn failed_entries_with_paths(&self) -> Result<Vec<(i64, PathBuf)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, pending_audio_path FROM transcriptions
             WHERE status = 'failed' AND pending_audio_path IS NOT NULL",
        )?;
        let entries = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, PathBuf::from(row.get::<_, String>(1)?)))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    #[allow(dead_code)] // Будет вызвано командой повторного распознавания в следующем этапе.
    pub fn resolve_failed_entry(
        &self,
        id: i64,
        text: &str,
        transcription_model: &str,
        processing_mode: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE transcriptions SET text = ?1, transcription_model = ?2, processing_mode = ?3,
             status = 'success', error_message = NULL, pending_audio_path = NULL WHERE id = ?4",
            rusqlite::params![text, transcription_model, processing_mode, id],
        )?;
        Ok(())
    }

    pub fn update_failed_entry_error(&self, id: i64, error_message: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let text = format!("[Error: {error_message}]");
        let changed = conn.execute(
            "UPDATE transcriptions SET text = ?1, error_message = ?2
             WHERE id = ?3 AND status = 'failed'",
            rusqlite::params![text, error_message, id],
        )?;
        if changed == 0 {
            anyhow::bail!("Не найдена неудачная запись для повторного распознавания");
        }
        Ok(())
    }

    pub fn clear_pending_audio_paths(&self, paths: &[PathBuf]) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        for path in paths {
            conn.execute(
                "UPDATE transcriptions SET pending_audio_path = NULL WHERE pending_audio_path = ?1",
                [path.to_string_lossy().as_ref()],
            )?;
        }
        Ok(())
    }

    pub fn clear_all(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM transcriptions", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static LEGACY_MIGRATIONS: &[M] = &[
        M::up(
            "CREATE TABLE IF NOT EXISTS transcriptions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                text TEXT NOT NULL,
                model TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                duration_ms INTEGER
            );",
        ),
        M::up("ALTER TABLE transcriptions ADD COLUMN audio_path TEXT;"),
        M::up(
            "ALTER TABLE transcriptions ADD COLUMN processing_mode TEXT NOT NULL DEFAULT 'as_spoken';",
        ),
    ];

    fn temp_history_dir(test_name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "voice-dictation-history-{}-{}",
            test_name,
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ))
    }

    #[test]
    fn add_entry_stores_transcription_model_and_processing_mode() {
        let data_dir = temp_history_dir("add-entry");
        let history = HistoryManager::new_in_dir(data_dir.clone()).unwrap();

        let entry = history
            .add_entry("hello", "gpt-4o-transcribe", "business", Some(1234))
            .unwrap();

        assert_eq!(entry.text, "hello");
        assert_eq!(entry.transcription_model, "gpt-4o-transcribe");
        assert_eq!(entry.processing_mode, "business");
        assert_eq!(entry.duration_ms, Some(1234));

        let _ = std::fs::remove_dir_all(data_dir);
    }

    #[test]
    fn migrates_legacy_history_without_losing_text() {
        let data_dir = temp_history_dir("legacy-migration");
        std::fs::create_dir_all(&data_dir).unwrap();
        let db_path = data_dir.join("history.db");

        let mut conn = Connection::open(&db_path).unwrap();
        let legacy_migrations = Migrations::new(LEGACY_MIGRATIONS.to_vec());
        legacy_migrations.to_latest(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO transcriptions (text, model, processing_mode, timestamp, duration_ms, audio_path)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                "legacy text",
                "gpt-4o-transcribe",
                "punctuation",
                1_700_000_000_i64,
                2500_i64,
                "/tmp/old.wav"
            ],
        )
        .unwrap();
        drop(conn);

        let history = HistoryManager::new_in_dir(data_dir.clone()).unwrap();
        let entries = history.get_entries().unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].text, "legacy text");
        assert_eq!(entries[0].transcription_model, "gpt-4o-transcribe");
        assert_eq!(entries[0].processing_mode, "punctuation");
        assert_eq!(entries[0].duration_ms, Some(2500));

        let _ = std::fs::remove_dir_all(data_dir);
    }

    #[test]
    fn failed_entry_exposes_retry_without_exposing_audio_path() {
        let history = HistoryManager::new_in_dir(temp_history_dir("failed")).unwrap();
        let entry = history
            .add_failed_entry(
                "OpenAI временно недоступен",
                "/safe/pending/1.wav",
                Some(1000),
            )
            .unwrap();

        assert_eq!(entry.status, "failed");
        assert!(entry.can_retry);
    }

    #[test]
    fn retry_failure_updates_only_existing_failed_entry_error() {
        let history = HistoryManager::new_in_dir(temp_history_dir("retry-error")).unwrap();
        let entry = history
            .add_failed_entry("Первая ошибка", "/safe/pending/1.wav", Some(1000))
            .unwrap();

        history
            .update_failed_entry_error(entry.id, "Повторная ошибка")
            .unwrap();

        let updated = history.get_entries().unwrap();
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].status, "failed");
        assert_eq!(
            updated[0].error_message.as_deref(),
            Some("Повторная ошибка")
        );
        assert!(updated[0].can_retry);
    }
}

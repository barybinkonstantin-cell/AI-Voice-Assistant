use anyhow::Result;
use rusqlite::Connection;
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
];

#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub text: String,
    pub transcription_model: String,
    pub processing_mode: String,
    pub timestamp: i64,
    pub duration_ms: Option<i64>,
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
        })
    }

    pub fn get_entries(&self) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, text, transcription_model, processing_mode, timestamp, duration_ms FROM transcriptions ORDER BY timestamp DESC",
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
}

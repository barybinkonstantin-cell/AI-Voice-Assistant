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
];

#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub text: String,
    pub model: String,
    pub processing_mode: String,
    pub timestamp: i64,
    pub duration_ms: Option<i64>,
    pub audio_path: Option<String>,
}

pub struct HistoryManager {
    conn: Mutex<Connection>,
    data_dir: PathBuf,
}

impl HistoryManager {
    pub fn new() -> Result<Self> {
        Self::new_in_dir(crate::data_dir())
    }

    fn new_in_dir(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;

        // Also create audio dir
        let audio_dir = data_dir.join("audio");
        std::fs::create_dir_all(&audio_dir)?;

        let db_path = data_dir.join("history.db");

        let mut conn = Connection::open(&db_path)?;
        let migrations = Migrations::new(MIGRATIONS.to_vec());
        migrations.to_latest(&mut conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            data_dir,
        })
    }

    pub fn audio_dir(&self) -> PathBuf {
        self.data_dir.join("audio")
    }

    pub fn add_entry(
        &self,
        text: &str,
        model: &str,
        processing_mode: &str,
        duration_ms: Option<i64>,
        audio_path: Option<&str>,
    ) -> Result<HistoryEntry> {
        let conn = self.conn.lock().unwrap();
        let timestamp = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT INTO transcriptions (text, model, processing_mode, timestamp, duration_ms, audio_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![text, model, processing_mode, timestamp, duration_ms, audio_path],
        )?;
        let id = conn.last_insert_rowid();
        Ok(HistoryEntry {
            id,
            text: text.to_string(),
            model: model.to_string(),
            processing_mode: processing_mode.to_string(),
            timestamp,
            duration_ms,
            audio_path: audio_path.map(|s| s.to_string()),
        })
    }

    pub fn get_entry_by_id(&self, id: i64) -> Result<Option<HistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, text, model, processing_mode, timestamp, duration_ms, audio_path FROM transcriptions WHERE id = ?1",
        )?;
        let entry = stmt
            .query_row([id], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    model: row.get(2)?,
                    processing_mode: row.get(3)?,
                    timestamp: row.get(4)?,
                    duration_ms: row.get(5)?,
                    audio_path: row.get(6)?,
                })
            })
            .ok();
        Ok(entry)
    }

    pub fn update_entry(
        &self,
        id: i64,
        text: &str,
        model: &str,
        processing_mode: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let timestamp = chrono::Utc::now().timestamp();
        conn.execute(
            "UPDATE transcriptions SET text = ?1, model = ?2, processing_mode = ?3, timestamp = ?4 WHERE id = ?5",
            rusqlite::params![text, model, processing_mode, timestamp, id],
        )?;
        Ok(())
    }

    pub fn get_entries(&self) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, text, model, processing_mode, timestamp, duration_ms, audio_path FROM transcriptions ORDER BY timestamp DESC",
        )?;
        let entries = stmt
            .query_map([], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    model: row.get(2)?,
                    processing_mode: row.get(3)?,
                    timestamp: row.get(4)?,
                    duration_ms: row.get(5)?,
                    audio_path: row.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    pub fn delete_entry(&self, id: i64) -> Result<()> {
        // Also delete audio file if exists
        let conn = self.conn.lock().unwrap();
        let audio_path: Option<String> = conn
            .query_row(
                "SELECT audio_path FROM transcriptions WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .ok()
            .flatten();
        if let Some(path) = audio_path {
            let _ = std::fs::remove_file(&path);
        }
        conn.execute("DELETE FROM transcriptions WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_all(&self) -> Result<()> {
        // Delete all audio files
        let audio_dir = self.audio_dir();
        if audio_dir.exists() {
            let _ = std::fs::remove_dir_all(&audio_dir);
            let _ = std::fs::create_dir_all(&audio_dir);
        }
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM transcriptions", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_entry_stores_processing_mode() {
        let data_dir = std::env::temp_dir().join(format!(
            "voice-dictation-history-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        let history = HistoryManager::new_in_dir(data_dir.clone()).unwrap();

        let entry = history
            .add_entry("hello", "gpt-4o-transcribe", "business", Some(1234), None)
            .unwrap();

        assert_eq!(entry.text, "hello");
        assert_eq!(entry.model, "gpt-4o-transcribe");
        assert_eq!(entry.processing_mode, "business");
        assert_eq!(entry.duration_ms, Some(1234));

        let _ = std::fs::remove_dir_all(data_dir);
    }
}

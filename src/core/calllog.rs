//! Call history, stored in SQLite with MicroSIP's `call_log` schema.

use std::path::Path;

use rusqlite::{Connection, params};
use serde::Serialize;

pub const CALL_OUTGOING: i32 = 0;
pub const CALL_INCOMING: i32 = 1;
pub const CALL_MISSED: i32 = 2;
/// Answered elsewhere (pickup, other device).
pub const CALL_ANSWERED_ELSEWHERE: i32 = 3;

const MAX_ENTRIES: i64 = 1000;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CallRecord {
    pub id: i64,
    pub call_id: String,
    pub number: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: i32,
    /// Unix time.
    pub time: i64,
    /// Seconds.
    pub duration: i64,
    pub info: String,
}

pub struct CallLog {
    db: Connection,
}

impl CallLog {
    pub fn open(path: &Path) -> rusqlite::Result<CallLog> {
        let db = Connection::open(path)?;
        Self::init(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<CallLog> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(db: Connection) -> rusqlite::Result<CallLog> {
        db.execute_batch(
            "PRAGMA busy_timeout=5000;
             CREATE TABLE IF NOT EXISTS call_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                callId TEXT NOT NULL,
                number TEXT NOT NULL,
                name TEXT NOT NULL,
                type INTEGER,
                time INTEGER,
                duration INTEGER,
                info TEXT NOT NULL);
             CREATE UNIQUE INDEX IF NOT EXISTS idx_call_log_callId_unique ON call_log(callId);",
        )?;
        let log = CallLog { db };
        log.trim()?;
        Ok(log)
    }

    fn trim(&self) -> rusqlite::Result<()> {
        self.db.execute(
            "DELETE FROM call_log WHERE (SELECT COUNT(*) FROM call_log) > ?1
             AND id <= (SELECT id FROM call_log ORDER BY id DESC LIMIT 1 OFFSET ?1)",
            params![MAX_ENTRIES],
        )?;
        Ok(())
    }

    /// Inserts a call or updates the one with the same SIP Call-ID.
    pub fn upsert(&self, rec: &CallRecord) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO call_log (callId, number, name, type, time, duration, info)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(callId) DO UPDATE SET
                number=excluded.number, name=excluded.name, type=excluded.type,
                duration=excluded.duration, info=excluded.info",
            params![rec.call_id, rec.number, rec.name, rec.kind, rec.time, rec.duration, rec.info],
        )?;
        Ok(())
    }

    pub fn all(&self) -> rusqlite::Result<Vec<CallRecord>> {
        let mut stmt = self.db.prepare(
            "SELECT id, callId, number, name, type, time, duration, info
             FROM call_log ORDER BY time DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CallRecord {
                id: r.get(0)?,
                call_id: r.get(1)?,
                number: r.get(2)?,
                name: r.get(3)?,
                kind: r.get::<_, Option<i32>>(4)?.unwrap_or(0),
                time: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                duration: r.get::<_, Option<i64>>(6)?.unwrap_or(0),
                info: r.get(7)?,
            })
        })?;
        rows.collect()
    }

    pub fn delete(&self, id: i64) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM call_log WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn clear(&self) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM call_log", [])?;
        Ok(())
    }

    /// Copies all rows from another database with the same schema (e.g. MicroSIP's).
    pub fn import_from(&self, other: &Path) -> rusqlite::Result<usize> {
        let src = CallLog::open(other)?;
        let rows = src.all()?;
        for r in &rows {
            self.upsert(r)?;
        }
        Ok(rows.len())
    }

    /// CSV export: number,name,type,time,duration,info
    pub fn export_csv(&self, path: &Path) -> std::io::Result<()> {
        let rows = self.all().map_err(std::io::Error::other)?;
        let mut out = String::from("Number,Name,Type,Time,Duration,Info\n");
        for r in rows {
            let kind = match r.kind {
                CALL_OUTGOING => "outgoing",
                CALL_INCOMING => "incoming",
                CALL_MISSED => "missed",
                _ => "elsewhere",
            };
            out.push_str(&csv_row(&[
                &r.number,
                &r.name,
                kind,
                &r.time.to_string(),
                &r.duration.to_string(),
                &r.info,
            ]));
        }
        std::fs::write(path, out)
    }
}

pub fn csv_row(fields: &[&str]) -> String {
    let mut line: Vec<String> = Vec::with_capacity(fields.len());
    for f in fields {
        if f.contains([',', '"', '\n']) {
            line.push(format!("\"{}\"", f.replace('"', "\"\"")));
        } else {
            line.push(f.to_string());
        }
    }
    line.join(",") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_and_list() {
        let log = CallLog::open_in_memory().unwrap();
        let mut r = CallRecord {
            call_id: "abc".into(),
            number: "100".into(),
            name: "Alice".into(),
            kind: CALL_INCOMING,
            time: 10,
            ..Default::default()
        };
        log.upsert(&r).unwrap();
        r.duration = 42;
        log.upsert(&r).unwrap();
        let all = log.all().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].duration, 42);
        log.delete(all[0].id).unwrap();
        assert!(log.all().unwrap().is_empty());
    }

    #[test]
    fn csv_quoting() {
        assert_eq!(csv_row(&["a,b", "c\"d", "e"]), "\"a,b\",\"c\"\"d\",e\n");
    }
}

//! Append-only audit log of tool executions and privileged operations,
//! stored in SQLite. Entries are never updated or deleted by the services.

use anyhow::Result;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AuditEntry {
    pub id: i64,
    pub ts: String,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub decision: String,
    pub outcome: String,
}

pub struct AuditLog {
    conn: Mutex<Connection>,
}

impl AuditLog {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::with_conn(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::with_conn(Connection::open_in_memory()?)
    }

    fn with_conn(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS audit (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts TEXT NOT NULL,
                actor TEXT NOT NULL,
                action TEXT NOT NULL,
                detail TEXT NOT NULL,
                decision TEXT NOT NULL,
                outcome TEXT NOT NULL
            );
            CREATE TRIGGER IF NOT EXISTS audit_no_update BEFORE UPDATE ON audit
                BEGIN SELECT RAISE(ABORT, 'audit log is append-only'); END;
            CREATE TRIGGER IF NOT EXISTS audit_no_delete BEFORE DELETE ON audit
                BEGIN SELECT RAISE(ABORT, 'audit log is append-only'); END;",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn record(
        &self,
        actor: &str,
        action: &str,
        detail: &str,
        decision: &str,
        outcome: &str,
    ) -> Result<i64> {
        let ts = chrono::Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("audit lock poisoned");
        conn.execute(
            "INSERT INTO audit (ts, actor, action, detail, decision, outcome) VALUES (?1,?2,?3,?4,?5,?6)",
            params![ts, actor, action, detail, decision, outcome],
        )?;
        tracing::info!(target: "audit", actor, action, decision, outcome, "audit");
        Ok(conn.last_insert_rowid())
    }

    pub fn recent(&self, limit: usize) -> Result<Vec<AuditEntry>> {
        let conn = self.conn.lock().expect("audit lock poisoned");
        let mut st = conn.prepare(
            "SELECT id, ts, actor, action, detail, decision, outcome FROM audit ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = st.query_map([limit as i64], |r| {
            Ok(AuditEntry {
                id: r.get(0)?,
                ts: r.get(1)?,
                actor: r.get(2)?,
                action: r.get(3)?,
                detail: r.get(4)?,
                decision: r.get(5)?,
                outcome: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_is_append_only() {
        let log = AuditLog::in_memory().unwrap();
        log.record("ai", "read_file", "/home/x", "allow", "ok")
            .unwrap();
        log.record("ai", "delete_file", "/home/y", "ask", "pending")
            .unwrap();
        let r = log.recent(10).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].action, "delete_file");
        let conn = log.conn.lock().unwrap();
        assert!(conn.execute("DELETE FROM audit", []).is_err());
        assert!(conn.execute("UPDATE audit SET outcome='x'", []).is_err());
    }
}

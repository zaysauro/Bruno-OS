//! Persistent memory: conversations, user facts and a document index with
//! full-text (FTS5/BM25) and vector (cosine) search, all in one SQLite file.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

pub struct Memory {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StoredMessage {
    pub role: String,
    pub content: String,
    pub created: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Fact {
    pub id: i64,
    pub content: String,
    pub created: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hit {
    pub path: String,
    pub chunk: i64,
    pub text: String,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct IndexedDoc {
    pub path: String,
    pub chunks: i64,
    pub embedded: bool,
    pub indexed_at: String,
}

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS conversations (
    id TEXT PRIMARY KEY, title TEXT NOT NULL, created TEXT NOT NULL, updated TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    role TEXT NOT NULL, content TEXT NOT NULL, created TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS messages_conv ON messages(conversation_id, id);
CREATE TABLE IF NOT EXISTS facts (
    id INTEGER PRIMARY KEY AUTOINCREMENT, content TEXT NOT NULL UNIQUE, created TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE,
    mtime INTEGER NOT NULL, indexed_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS chunks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL, text TEXT NOT NULL, embedding BLOB, embed_model TEXT);
CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(text, content='chunks', content_rowid='id');
CREATE TRIGGER IF NOT EXISTS chunks_ai AFTER INSERT ON chunks BEGIN
    INSERT INTO chunks_fts(rowid, text) VALUES (new.id, new.text); END;
CREATE TRIGGER IF NOT EXISTS chunks_ad AFTER DELETE ON chunks BEGIN
    INSERT INTO chunks_fts(chunks_fts, rowid, text) VALUES ('delete', old.id, old.text); END;
";

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

pub fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

pub fn from_blob(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

/// Turns free text into a safe FTS5 query: each word quoted, OR-ed.
pub fn fts_query(q: &str) -> Option<String> {
    let words: Vec<String> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2)
        .take(16)
        .map(|w| format!("\"{}\"", w.to_lowercase()))
        .collect();
    (!words.is_empty()).then(|| words.join(" OR "))
}

impl Memory {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("memory lock poisoned")
    }

    // ---- conversations -------------------------------------------------

    pub fn create_conversation(&self, title: &str) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let t = now();
        self.c().execute(
            "INSERT INTO conversations VALUES (?1,?2,?3,?3)",
            params![id, title, t],
        )?;
        Ok(id)
    }

    pub fn conversation_exists(&self, id: &str) -> Result<bool> {
        Ok(self
            .c()
            .query_row("SELECT 1 FROM conversations WHERE id=?1", [id], |_| Ok(()))
            .optional()?
            .is_some())
    }

    pub fn add_message(&self, conv: &str, role: &str, content: &str) -> Result<()> {
        let c = self.c();
        let t = now();
        c.execute(
            "INSERT INTO messages (conversation_id, role, content, created) VALUES (?1,?2,?3,?4)",
            params![conv, role, content, t],
        )?;
        c.execute(
            "UPDATE conversations SET updated=?2 WHERE id=?1",
            params![conv, t],
        )?;
        Ok(())
    }

    /// Last `limit` messages of a conversation, oldest first.
    pub fn history(&self, conv: &str, limit: usize) -> Result<Vec<StoredMessage>> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT role, content, created FROM (SELECT * FROM messages WHERE conversation_id=?1 ORDER BY id DESC LIMIT ?2) ORDER BY id ASC",
        )?;
        let rows = st.query_map(params![conv, limit as i64], |r| {
            Ok(StoredMessage {
                role: r.get(0)?,
                content: r.get(1)?,
                created: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn list_conversations(&self, limit: usize) -> Result<Vec<Conversation>> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, title, created, updated FROM conversations ORDER BY updated DESC LIMIT ?1",
        )?;
        let rows = st.query_map([limit as i64], |r| {
            Ok(Conversation {
                id: r.get(0)?,
                title: r.get(1)?,
                created: r.get(2)?,
                updated: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn delete_conversation(&self, id: &str) -> Result<bool> {
        Ok(self
            .c()
            .execute("DELETE FROM conversations WHERE id=?1", [id])?
            > 0)
    }

    // ---- facts ---------------------------------------------------------

    pub fn add_fact(&self, content: &str) -> Result<i64> {
        let c = self.c();
        c.execute(
            "INSERT OR IGNORE INTO facts (content, created) VALUES (?1, ?2)",
            params![content.trim(), now()],
        )?;
        Ok(c.query_row(
            "SELECT id FROM facts WHERE content=?1",
            [content.trim()],
            |r| r.get(0),
        )?)
    }

    pub fn facts(&self) -> Result<Vec<Fact>> {
        let c = self.c();
        let mut st = c.prepare("SELECT id, content, created FROM facts ORDER BY id")?;
        let rows = st.query_map([], |r| {
            Ok(Fact {
                id: r.get(0)?,
                content: r.get(1)?,
                created: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn delete_fact(&self, id: i64) -> Result<bool> {
        Ok(self.c().execute("DELETE FROM facts WHERE id=?1", [id])? > 0)
    }

    // ---- documents -----------------------------------------------------

    /// True if `path` is not indexed or was modified since.
    pub fn needs_index(&self, path: &str, mtime: i64) -> Result<bool> {
        let m: Option<i64> = self
            .c()
            .query_row("SELECT mtime FROM documents WHERE path=?1", [path], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(m != Some(mtime))
    }

    /// Replaces the chunks of a document.
    pub fn index_document(
        &self,
        path: &str,
        mtime: i64,
        chunks: &[(String, Option<Vec<f32>>)],
        model: Option<&str>,
    ) -> Result<()> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM documents WHERE path=?1", [path])?;
        tx.execute(
            "INSERT INTO documents (path, mtime, indexed_at) VALUES (?1,?2,?3)",
            params![path, mtime, now()],
        )?;
        let doc = tx.last_insert_rowid();
        {
            let mut st = tx.prepare("INSERT INTO chunks (document_id, ord, text, embedding, embed_model) VALUES (?1,?2,?3,?4,?5)")?;
            for (i, (text, emb)) in chunks.iter().enumerate() {
                st.execute(params![
                    doc,
                    i as i64,
                    text,
                    emb.as_ref().map(|e| to_blob(e)),
                    emb.as_ref().and(model)
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_document(&self, path: &str) -> Result<bool> {
        Ok(self
            .c()
            .execute("DELETE FROM documents WHERE path=?1", [path])?
            > 0)
    }

    pub fn documents(&self) -> Result<Vec<IndexedDoc>> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT d.path, COUNT(c.id), MAX(c.embedding IS NOT NULL), d.indexed_at FROM documents d
             LEFT JOIN chunks c ON c.document_id=d.id GROUP BY d.id ORDER BY d.path",
        )?;
        let rows = st.query_map([], |r| {
            Ok(IndexedDoc {
                path: r.get(0)?,
                chunks: r.get(1)?,
                embedded: r.get::<_, Option<i64>>(2)?.unwrap_or(0) == 1,
                indexed_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn search_keyword(&self, query: &str, k: usize) -> Result<Vec<Hit>> {
        let Some(q) = fts_query(query) else {
            return Ok(vec![]);
        };
        let c = self.c();
        let mut st = c.prepare(
            "SELECT d.path, c.ord, c.text, bm25(chunks_fts) FROM chunks_fts
             JOIN chunks c ON c.id = chunks_fts.rowid JOIN documents d ON d.id = c.document_id
             WHERE chunks_fts MATCH ?1 ORDER BY bm25(chunks_fts) LIMIT ?2",
        )?;
        let rows = st.query_map(params![q, k as i64], |r| {
            Ok(Hit {
                path: r.get(0)?,
                chunk: r.get(1)?,
                text: r.get(2)?,
                score: -(r.get::<_, f64>(3)? as f32),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn search_vector(&self, query: &[f32], model: &str, k: usize) -> Result<Vec<Hit>> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT d.path, c.ord, c.text, c.embedding FROM chunks c JOIN documents d ON d.id=c.document_id
             WHERE c.embedding IS NOT NULL AND c.embed_model=?1",
        )?;
        let mut hits: Vec<Hit> = st
            .query_map([model], |r| {
                let emb: Vec<u8> = r.get(3)?;
                Ok(Hit {
                    path: r.get(0)?,
                    chunk: r.get(1)?,
                    text: r.get(2)?,
                    score: cosine(query, &from_blob(&emb)),
                })
            })?
            .collect::<Result<_, _>>()?;
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(k);
        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversations_and_history() {
        let m = Memory::in_memory().unwrap();
        let id = m.create_conversation("Teste").unwrap();
        assert!(m.conversation_exists(&id).unwrap());
        for i in 0..5 {
            m.add_message(
                &id,
                if i % 2 == 0 { "user" } else { "assistant" },
                &format!("m{i}"),
            )
            .unwrap();
        }
        let h = m.history(&id, 3).unwrap();
        assert_eq!(
            h.iter().map(|x| x.content.as_str()).collect::<Vec<_>>(),
            vec!["m2", "m3", "m4"]
        );
        assert_eq!(m.list_conversations(10).unwrap().len(), 1);
        assert!(m.delete_conversation(&id).unwrap());
        assert!(m.history(&id, 10).unwrap().is_empty());
    }

    #[test]
    fn facts_are_unique() {
        let m = Memory::in_memory().unwrap();
        let a = m.add_fact("Meu nome é Bruno").unwrap();
        let b = m.add_fact(" Meu nome é Bruno ").unwrap();
        assert_eq!(a, b);
        m.add_fact("Prefiro respostas curtas").unwrap();
        assert_eq!(m.facts().unwrap().len(), 2);
        assert!(m.delete_fact(a).unwrap());
        assert_eq!(m.facts().unwrap().len(), 1);
    }

    #[test]
    fn keyword_and_vector_search() {
        let m = Memory::in_memory().unwrap();
        m.index_document(
            "/d/a.md",
            1,
            &[
                (
                    "O orçamento de marketing é de dez mil reais".into(),
                    Some(vec![1.0, 0.0]),
                ),
                ("Receita de bolo de cenoura".into(), Some(vec![0.0, 1.0])),
            ],
            Some("emb"),
        )
        .unwrap();
        let k = m.search_keyword("qual o orçamento?", 5).unwrap();
        assert_eq!(k.len(), 1);
        assert!(k[0].text.contains("orçamento"));
        let v = m.search_vector(&[0.1, 0.9], "emb", 1).unwrap();
        assert!(v[0].text.contains("bolo"));
        assert!(m
            .search_vector(&[0.1, 0.9], "other-model", 1)
            .unwrap()
            .is_empty());
        // Reindexing replaces chunks (and keeps FTS consistent).
        assert!(!m.needs_index("/d/a.md", 1).unwrap());
        assert!(m.needs_index("/d/a.md", 2).unwrap());
        m.index_document("/d/a.md", 2, &[("texto novo".into(), None)], None)
            .unwrap();
        assert!(m.search_keyword("orçamento", 5).unwrap().is_empty());
        assert_eq!(m.documents().unwrap()[0].chunks, 1);
        assert!(m.remove_document("/d/a.md").unwrap());
        assert!(m.search_keyword("texto", 5).unwrap().is_empty());
    }

    #[test]
    fn fts_query_is_sanitized() {
        assert_eq!(fts_query("a\" OR 1=1; --").as_deref(), Some("\"or\""));
        assert_eq!(fts_query("!!").as_deref(), None);
        assert_eq!(cosine(&[1.0, 0.0], &[1.0, 0.0]), 1.0);
        assert_eq!(from_blob(&to_blob(&[1.5, -2.0])), vec![1.5, -2.0]);
    }
}

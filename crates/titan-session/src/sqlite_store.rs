//! SQLite-based persistent session storage.

use async_trait::async_trait;
use rusqlite::{Connection, params, OptionalExtension};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::session::{Message, MessageRole, Session, SessionError, SessionResult};
use crate::manager::SessionManager;

/// SQLite-based session manager for persistent storage.
pub struct SQLiteSessionStore {
    conn: Mutex<Connection>,
    db_path: Option<PathBuf>,
}

impl SQLiteSessionStore {
    /// Create a new SQLite session store with an in-memory database.
    pub fn in_memory() -> SessionResult<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        let store = Self { 
            conn: Mutex::new(conn),
            db_path: None,
        };
        store.initialize_tables()?;
        Ok(store)
    }

    /// Create a new SQLite session store with a file-based database.
    pub fn open<P: Into<PathBuf>>(path: P) -> SessionResult<Self> {
        let path = path.into();
        let conn = Connection::open(&path)
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        let store = Self { 
            conn: Mutex::new(conn),
            db_path: Some(path),
        };
        store.initialize_tables()?;
        Ok(store)
    }

    /// Get the database path (None for in-memory databases).
    pub fn db_path(&self) -> Option<&PathBuf> {
        self.db_path.as_ref()
    }

    /// Initialize database tables.
    fn initialize_tables(&self) -> SessionResult<()> {
        let conn = self.conn.lock()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS sessions (
                session_id TEXT PRIMARY KEY,
                user_id TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                metadata TEXT
            );
            
            CREATE TABLE IF NOT EXISTS messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                metadata TEXT,
                FOREIGN KEY (session_id) REFERENCES sessions(session_id) ON DELETE CASCADE
            );
            
            CREATE INDEX IF NOT EXISTS idx_messages_session_id ON messages(session_id);
            CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions(user_id);
            "#,
        ).map_err(|e| SessionError::Storage(e.to_string()))?;
        
        Ok(())
    }

    /// Serialize metadata HashMap to JSON string.
    fn serialize_metadata(metadata: &HashMap<String, String>) -> SessionResult<String> {
        serde_json::to_string(metadata)
            .map_err(|e| SessionError::Storage(e.to_string()))
    }

    /// Deserialize JSON string to metadata HashMap.
    fn deserialize_metadata(json: &str) -> SessionResult<HashMap<String, String>> {
        serde_json::from_str(json)
            .map_err(|e| SessionError::Storage(e.to_string()))
    }

    /// Parse message role from string.
    fn parse_role(role: &str) -> SessionResult<MessageRole> {
        match role {
            "user" => Ok(MessageRole::User),
            "assistant" => Ok(MessageRole::Assistant),
            "system" => Ok(MessageRole::System),
            "tool" => Ok(MessageRole::Tool),
            _ => Err(SessionError::Storage(format!("Invalid role: {}", role))),
        }
    }

    /// Convert message role to string.
    fn role_to_string(role: MessageRole) -> &'static str {
        match role {
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::System => "system",
            MessageRole::Tool => "tool",
        }
    }

    /// Load messages for a session from the database (synchronous helper).
    fn load_messages_sync(conn: &Connection, session_id: &str) -> SessionResult<Vec<Message>> {
        let mut stmt = conn.prepare(
            "SELECT role, content, timestamp, metadata FROM messages WHERE session_id = ? ORDER BY timestamp ASC"
        ).map_err(|e| SessionError::Storage(e.to_string()))?;
        
        let messages = stmt.query_map(params![session_id], |row| {
            let role: String = row.get(0)?;
            let content: String = row.get(1)?;
            let timestamp: u64 = row.get::<_, i64>(2)? as u64;
            let metadata_json: Option<String> = row.get(3)?;
            
            let metadata = metadata_json
                .as_deref()
                .map(|s| Self::deserialize_metadata(s).unwrap_or_default())
                .unwrap_or_default();
            
            let role = Self::parse_role(&role)
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            
            Ok(Message {
                role,
                content,
                timestamp,
                metadata,
            })
        })
        .map_err(|e| SessionError::Storage(e.to_string()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        Ok(messages)
    }

    /// Get list of session IDs (synchronous helper).
    fn list_session_ids_sync(conn: &Connection, user_id: Option<&str>) -> SessionResult<Vec<String>> {
        match user_id {
            Some(uid) => {
                let mut stmt = conn.prepare(
                    "SELECT session_id FROM sessions WHERE user_id = ?1 ORDER BY updated_at DESC"
                ).map_err(|e| SessionError::Storage(e.to_string()))?;
                
                let session_ids: Vec<String> = stmt.query_map(params![uid], |row| row.get(0))
                    .map_err(|e| SessionError::Storage(e.to_string()))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| SessionError::Storage(e.to_string()))?;
                
                Ok(session_ids)
            }
            None => {
                let mut stmt = conn.prepare(
                    "SELECT session_id FROM sessions ORDER BY updated_at DESC"
                ).map_err(|e| SessionError::Storage(e.to_string()))?;
                
                let session_ids: Vec<String> = stmt.query_map([], |row| row.get(0))
                    .map_err(|e| SessionError::Storage(e.to_string()))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| SessionError::Storage(e.to_string()))?;
                
                Ok(session_ids)
            }
        }
    }

    /// Check if session exists (synchronous helper).
    fn exists_sync(conn: &Connection, session_id: &str) -> bool {
        conn.query_row(
            "SELECT 1 FROM sessions WHERE session_id = ?1",
            params![session_id],
            |_| Ok(()),
        ).optional().unwrap_or(None).is_some()
    }
}

#[async_trait]
impl SessionManager for SQLiteSessionStore {
    async fn create(&self, user_id: Option<String>) -> SessionResult<Session> {
        let session = Session::new(user_id);
        
        let conn = self.conn.lock()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        let metadata_json = if session.metadata.is_empty() {
            None
        } else {
            Some(Self::serialize_metadata(&session.metadata)?)
        };
        
        conn.execute(
            r#"
            INSERT INTO sessions (session_id, user_id, created_at, updated_at, metadata)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            params![
                session.session_id,
                session.user_id,
                session.created_at as i64,
                session.updated_at as i64,
                metadata_json,
            ],
        ).map_err(|e| SessionError::Storage(e.to_string()))?;
        
        Ok(session)
    }
    
    async fn get(&self, session_id: &str) -> SessionResult<Session> {
        let conn = self.conn.lock()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        let result = conn.query_row(
            "SELECT session_id, user_id, created_at, updated_at, metadata FROM sessions WHERE session_id = ?1",
            params![session_id],
            |row| {
                let session_id: String = row.get(0)?;
                let user_id: Option<String> = row.get(1)?;
                let created_at: i64 = row.get(2)?;
                let updated_at: i64 = row.get(3)?;
                let metadata_json: Option<String> = row.get(4)?;
                
                let metadata = metadata_json
                    .as_deref()
                    .map(|s| Self::deserialize_metadata(s).unwrap_or_default())
                    .unwrap_or_default();
                
                Ok(Session {
                    session_id,
                    user_id,
                    messages: Vec::new(),
                    created_at: created_at as u64,
                    updated_at: updated_at as u64,
                    metadata,
                })
            },
        ).optional().map_err(|e| SessionError::Storage(e.to_string()))?;
        
        let mut session = result.ok_or_else(|| SessionError::NotFound(session_id.to_string()))?;
        session.messages = Self::load_messages_sync(&conn, session_id)?;
        Ok(session)
    }
    
    async fn delete(&self, session_id: &str) -> SessionResult<()> {
        let conn = self.conn.lock()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        let rows_affected = conn.execute(
            "DELETE FROM sessions WHERE session_id = ?1",
            params![session_id],
        ).map_err(|e| SessionError::Storage(e.to_string()))?;
        
        if rows_affected == 0 {
            return Err(SessionError::NotFound(session_id.to_string()));
        }
        
        Ok(())
    }
    
    async fn list(&self, user_id: &str) -> SessionResult<Vec<Session>> {
        // Get session IDs first
        let session_ids = {
            let conn = self.conn.lock()
                .map_err(|e| SessionError::Storage(e.to_string()))?;
            Self::list_session_ids_sync(&conn, Some(user_id))?
        };
        
        // Fetch each session
        let mut sessions = Vec::new();
        for id in session_ids {
            sessions.push(self.get(&id).await?);
        }
        
        Ok(sessions)
    }
    
    async fn list_all(&self) -> SessionResult<Vec<Session>> {
        // Get session IDs first
        let session_ids = {
            let conn = self.conn.lock()
                .map_err(|e| SessionError::Storage(e.to_string()))?;
            Self::list_session_ids_sync(&conn, None)?
        };
        
        // Fetch each session
        let mut sessions = Vec::new();
        for id in session_ids {
            sessions.push(self.get(&id).await?);
        }
        
        Ok(sessions)
    }
    
    async fn add_message(&self, session_id: &str, message: Message) -> SessionResult<()> {
        let conn = self.conn.lock()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        // Check if session exists
        if !Self::exists_sync(&conn, session_id) {
            return Err(SessionError::NotFound(session_id.to_string()));
        }
        
        let metadata_json = if message.metadata.is_empty() {
            None
        } else {
            Some(Self::serialize_metadata(&message.metadata)?)
        };
        
        conn.execute(
            r#"
            INSERT INTO messages (session_id, role, content, timestamp, metadata)
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            params![
                session_id,
                Self::role_to_string(message.role),
                &message.content,
                message.timestamp as i64,
                metadata_json,
            ],
        ).map_err(|e| SessionError::Storage(e.to_string()))?;
        
        // Update session's updated_at
        conn.execute(
            "UPDATE sessions SET updated_at = (SELECT MAX(timestamp) FROM messages WHERE session_id = ?1) WHERE session_id = ?1",
            params![session_id],
        ).map_err(|e| SessionError::Storage(e.to_string()))?;
        
        Ok(())
    }
    
    async fn get_messages(&self, session_id: &str) -> SessionResult<Vec<Message>> {
        let conn = self.conn.lock()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        // Check if session exists
        if !Self::exists_sync(&conn, session_id) {
            return Err(SessionError::NotFound(session_id.to_string()));
        }
        
        Self::load_messages_sync(&conn, session_id)
    }
    
    async fn update(&self, session: Session) -> SessionResult<Session> {
        let conn = self.conn.lock()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        // Check if session exists
        if !Self::exists_sync(&conn, &session.session_id) {
            return Err(SessionError::NotFound(session.session_id.clone()));
        }
        
        let metadata_json = if session.metadata.is_empty() {
            None
        } else {
            Some(Self::serialize_metadata(&session.metadata)?)
        };
        
        conn.execute(
            r#"
            UPDATE sessions SET user_id = ?2, updated_at = ?3, metadata = ?4 WHERE session_id = ?1
            "#,
            params![
                session.session_id,
                session.user_id,
                session.updated_at as i64,
                metadata_json,
            ],
        ).map_err(|e| SessionError::Storage(e.to_string()))?;
        
        // Delete existing messages and re-insert
        conn.execute("DELETE FROM messages WHERE session_id = ?1", params![&session.session_id])
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        for msg in &session.messages {
            let msg_metadata_json = if msg.metadata.is_empty() {
                None
            } else {
                Some(Self::serialize_metadata(&msg.metadata)?)
            };
            
            conn.execute(
                r#"
                INSERT INTO messages (session_id, role, content, timestamp, metadata)
                VALUES (?1, ?2, ?3, ?4, ?5)
                "#,
                params![
                    &session.session_id,
                    Self::role_to_string(msg.role),
                    &msg.content,
                    msg.timestamp as i64,
                    msg_metadata_json,
                ],
            ).map_err(|e| SessionError::Storage(e.to_string()))?;
        }
        
        Ok(session)
    }
    
    async fn exists(&self, session_id: &str) -> bool {
        let conn = self.conn.lock().ok();
        match conn {
            Some(c) => Self::exists_sync(&c, session_id),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[tokio::test]
    async fn test_create_session() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let session = store.create(Some("user123".to_string())).await.unwrap();
        
        assert_eq!(session.user_id, Some("user123".to_string()));
        assert!(session.messages.is_empty());
        assert!(store.exists(&session.session_id).await);
    }

    #[tokio::test]
    async fn test_get_session() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let created = store.create(None).await.unwrap();
        
        let retrieved = store.get(&created.session_id).await.unwrap();
        assert_eq!(created.session_id, retrieved.session_id);
        assert_eq!(created.user_id, retrieved.user_id);
    }

    #[tokio::test]
    async fn test_delete_session() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let session = store.create(None).await.unwrap();
        
        store.delete(&session.session_id).await.unwrap();
        assert!(!store.exists(&session.session_id).await);
        
        // Delete non-existent should fail
        let result = store.delete(&session.session_id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_list_sessions() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        
        store.create(Some("user1".to_string())).await.unwrap();
        store.create(Some("user1".to_string())).await.unwrap();
        store.create(Some("user2".to_string())).await.unwrap();
        store.create(None).await.unwrap();
        
        let user1_sessions = store.list("user1").await.unwrap();
        assert_eq!(user1_sessions.len(), 2);
        
        let user2_sessions = store.list("user2").await.unwrap();
        assert_eq!(user2_sessions.len(), 1);
        
        let all_sessions = store.list_all().await.unwrap();
        assert_eq!(all_sessions.len(), 4);
    }

    #[tokio::test]
    async fn test_add_and_get_messages() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let session = store.create(None).await.unwrap();
        
        store.add_message(&session.session_id, Message::user("Hello")).await.unwrap();
        store.add_message(&session.session_id, Message::assistant("Hi there!")).await.unwrap();
        
        let messages = store.get_messages(&session.session_id).await.unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, MessageRole::User);
        assert_eq!(messages[0].content, "Hello");
        assert_eq!(messages[1].role, MessageRole::Assistant);
        assert_eq!(messages[1].content, "Hi there!");
    }

    #[tokio::test]
    async fn test_session_isolation() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        
        let session1 = store.create(None).await.unwrap();
        let session2 = store.create(None).await.unwrap();
        
        store.add_message(&session1.session_id, Message::user("Message for session 1")).await.unwrap();
        store.add_message(&session2.session_id, Message::user("Message for session 2")).await.unwrap();
        
        let messages1 = store.get_messages(&session1.session_id).await.unwrap();
        let messages2 = store.get_messages(&session2.session_id).await.unwrap();
        
        assert_eq!(messages1.len(), 1);
        assert_eq!(messages2.len(), 1);
        assert_eq!(messages1[0].content, "Message for session 1");
        assert_eq!(messages2[0].content, "Message for session 2");
    }

    #[tokio::test]
    async fn test_update_session() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let mut session = store.create(None).await.unwrap();
        
        session.add_message(Message::user("Test"));
        session = store.update(session).await.unwrap();
        
        let messages = store.get_messages(&session.session_id).await.unwrap();
        assert_eq!(messages.len(), 1);
    }

    #[tokio::test]
    async fn test_get_nonexistent_session() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let result = store.get("nonexistent").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_add_message_to_nonexistent_session() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let result = store.add_message("nonexistent", Message::user("Test")).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_persistence_to_file() {
        let temp_file = NamedTempFile::new().unwrap();
        let db_path = temp_file.path().to_path_buf();
        
        // Create and populate session
        {
            let store = SQLiteSessionStore::open(&db_path).unwrap();
            let session = store.create(Some("persistent_user".to_string())).await.unwrap();
            store.add_message(&session.session_id, Message::user("Persistent message")).await.unwrap();
        }
        
        // Reopen and verify
        {
            let store = SQLiteSessionStore::open(&db_path).unwrap();
            let sessions = store.list("persistent_user").await.unwrap();
            assert_eq!(sessions.len(), 1);
            
            let messages = store.get_messages(&sessions[0].session_id).await.unwrap();
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0].content, "Persistent message");
        }
    }

    #[tokio::test]
    async fn test_session_metadata() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let session = store.create(None).await.unwrap();
        
        // Update with metadata
        let mut updated = session.clone();
        updated.metadata.insert("model".to_string(), "gpt-4".to_string());
        updated.metadata.insert("temperature".to_string(), "0.7".to_string());
        
        store.update(updated).await.unwrap();
        
        let retrieved = store.get(&session.session_id).await.unwrap();
        assert_eq!(retrieved.metadata.get("model"), Some(&"gpt-4".to_string()));
        assert_eq!(retrieved.metadata.get("temperature"), Some(&"0.7".to_string()));
    }

    #[tokio::test]
    async fn test_message_metadata() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let session = store.create(None).await.unwrap();
        
        let msg = Message::assistant("Response")
            .with_metadata("model", "gpt-4")
            .with_metadata("tokens", "150");
        
        store.add_message(&session.session_id, msg).await.unwrap();
        
        let messages = store.get_messages(&session.session_id).await.unwrap();
        assert_eq!(messages[0].metadata.get("model"), Some(&"gpt-4".to_string()));
        assert_eq!(messages[0].metadata.get("tokens"), Some(&"150".to_string()));
    }

    #[tokio::test]
    async fn test_all_message_roles() {
        let store = SQLiteSessionStore::in_memory().unwrap();
        let session = store.create(None).await.unwrap();
        
        store.add_message(&session.session_id, Message::user("User message")).await.unwrap();
        store.add_message(&session.session_id, Message::assistant("Assistant message")).await.unwrap();
        store.add_message(&session.session_id, Message::system("System message")).await.unwrap();
        store.add_message(&session.session_id, Message::new(MessageRole::Tool, "Tool message")).await.unwrap();
        
        let messages = store.get_messages(&session.session_id).await.unwrap();
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0].role, MessageRole::User);
        assert_eq!(messages[1].role, MessageRole::Assistant);
        assert_eq!(messages[2].role, MessageRole::System);
        assert_eq!(messages[3].role, MessageRole::Tool);
    }
}

//! Session manager trait and implementations.

use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::RwLock;

use crate::session::{Message, Session, SessionError, SessionId, SessionResult};

/// Session manager trait for CRUD operations on sessions.
#[async_trait]
pub trait SessionManager: Send + Sync {
    /// Create a new session with an optional user ID.
    async fn create(&self, user_id: Option<String>) -> SessionResult<Session>;
    
    /// Get a session by ID.
    async fn get(&self, session_id: &str) -> SessionResult<Session>;
    
    /// Delete a session by ID.
    async fn delete(&self, session_id: &str) -> SessionResult<()>;
    
    /// List all sessions for a user.
    async fn list(&self, user_id: &str) -> SessionResult<Vec<Session>>;
    
    /// List all sessions (optionally filtered).
    async fn list_all(&self) -> SessionResult<Vec<Session>>;
    
    /// Add a message to a session.
    async fn add_message(&self, session_id: &str, message: Message) -> SessionResult<()>;
    
    /// Get all messages in a session.
    async fn get_messages(&self, session_id: &str) -> SessionResult<Vec<Message>>;
    
    /// Update a session.
    async fn update(&self, session: Session) -> SessionResult<Session>;
    
    /// Check if a session exists.
    async fn exists(&self, session_id: &str) -> bool;
}

/// In-memory session manager implementation.
pub struct InMemorySessionManager {
    sessions: RwLock<HashMap<SessionId, Session>>,
}

impl InMemorySessionManager {
    /// Create a new in-memory session manager.
    pub fn new() -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
        }
    }
}

impl Default for InMemorySessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SessionManager for InMemorySessionManager {
    async fn create(&self, user_id: Option<String>) -> SessionResult<Session> {
        let session = Session::new(user_id);
        let session_id = session.session_id.clone();
        
        let mut sessions = self.sessions.write()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        sessions.insert(session_id, session.clone());
        
        Ok(session)
    }
    
    async fn get(&self, session_id: &str) -> SessionResult<Session> {
        let sessions = self.sessions.read()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        sessions.get(session_id).cloned()
            .ok_or_else(|| SessionError::NotFound(session_id.to_string()))
    }
    
    async fn delete(&self, session_id: &str) -> SessionResult<()> {
        let mut sessions = self.sessions.write()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        sessions.remove(session_id)
            .ok_or_else(|| SessionError::NotFound(session_id.to_string()))?;
        Ok(())
    }
    
    async fn list(&self, user_id: &str) -> SessionResult<Vec<Session>> {
        let sessions = self.sessions.read()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        let user_sessions: Vec<Session> = sessions
            .values()
            .filter(|s| s.user_id.as_deref() == Some(user_id))
            .cloned()
            .collect();
        Ok(user_sessions)
    }
    
    async fn list_all(&self) -> SessionResult<Vec<Session>> {
        let sessions = self.sessions.read()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        Ok(sessions.values().cloned().collect())
    }
    
    async fn add_message(&self, session_id: &str, message: Message) -> SessionResult<()> {
        let mut sessions = self.sessions.write()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        let session = sessions.get_mut(session_id)
            .ok_or_else(|| SessionError::NotFound(session_id.to_string()))?;
        
        session.add_message(message);
        Ok(())
    }
    
    async fn get_messages(&self, session_id: &str) -> SessionResult<Vec<Message>> {
        let sessions = self.sessions.read()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        let session = sessions.get(session_id)
            .ok_or_else(|| SessionError::NotFound(session_id.to_string()))?;
        Ok(session.messages.clone())
    }
    
    async fn update(&self, session: Session) -> SessionResult<Session> {
        let mut sessions = self.sessions.write()
            .map_err(|e| SessionError::Storage(e.to_string()))?;
        
        let session_id = session.session_id.clone();
        if !sessions.contains_key(&session_id) {
            return Err(SessionError::NotFound(session_id));
        }
        
        sessions.insert(session.session_id.clone(), session.clone());
        Ok(session)
    }
    
    async fn exists(&self, session_id: &str) -> bool {
        let sessions = self.sessions.read().ok();
        sessions.map_or(false, |s| s.contains_key(session_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::MessageRole;

    #[tokio::test]
    async fn test_create_session() {
        let manager = InMemorySessionManager::new();
        let session = manager.create(Some("user123".to_string())).await.unwrap();
        
        assert_eq!(session.user_id, Some("user123".to_string()));
        assert!(session.messages.is_empty());
        assert!(manager.exists(&session.session_id).await);
    }

    #[tokio::test]
    async fn test_get_session() {
        let manager = InMemorySessionManager::new();
        let created = manager.create(None).await.unwrap();
        
        let retrieved = manager.get(&created.session_id).await.unwrap();
        assert_eq!(created.session_id, retrieved.session_id);
    }

    #[tokio::test]
    async fn test_delete_session() {
        let manager = InMemorySessionManager::new();
        let session = manager.create(None).await.unwrap();
        
        manager.delete(&session.session_id).await.unwrap();
        assert!(!manager.exists(&session.session_id).await);
        
        // Delete non-existent should fail
        let result = manager.delete(&session.session_id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_list_sessions() {
        let manager = InMemorySessionManager::new();
        
        manager.create(Some("user1".to_string())).await.unwrap();
        manager.create(Some("user1".to_string())).await.unwrap();
        manager.create(Some("user2".to_string())).await.unwrap();
        manager.create(None).await.unwrap();
        
        let user1_sessions = manager.list("user1").await.unwrap();
        assert_eq!(user1_sessions.len(), 2);
        
        let user2_sessions = manager.list("user2").await.unwrap();
        assert_eq!(user2_sessions.len(), 1);
        
        let all_sessions = manager.list_all().await.unwrap();
        assert_eq!(all_sessions.len(), 4);
    }

    #[tokio::test]
    async fn test_add_and_get_messages() {
        let manager = InMemorySessionManager::new();
        let session = manager.create(None).await.unwrap();
        
        manager.add_message(&session.session_id, Message::user("Hello")).await.unwrap();
        manager.add_message(&session.session_id, Message::assistant("Hi there!")).await.unwrap();
        
        let messages = manager.get_messages(&session.session_id).await.unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, MessageRole::User);
        assert_eq!(messages[0].content, "Hello");
        assert_eq!(messages[1].role, MessageRole::Assistant);
        assert_eq!(messages[1].content, "Hi there!");
    }

    #[tokio::test]
    async fn test_session_isolation() {
        let manager = InMemorySessionManager::new();
        
        let session1 = manager.create(None).await.unwrap();
        let session2 = manager.create(None).await.unwrap();
        
        manager.add_message(&session1.session_id, Message::user("Message for session 1")).await.unwrap();
        manager.add_message(&session2.session_id, Message::user("Message for session 2")).await.unwrap();
        
        let messages1 = manager.get_messages(&session1.session_id).await.unwrap();
        let messages2 = manager.get_messages(&session2.session_id).await.unwrap();
        
        assert_eq!(messages1.len(), 1);
        assert_eq!(messages2.len(), 1);
        assert_eq!(messages1[0].content, "Message for session 1");
        assert_eq!(messages2[0].content, "Message for session 2");
    }

    #[tokio::test]
    async fn test_update_session() {
        let manager = InMemorySessionManager::new();
        let mut session = manager.create(None).await.unwrap();
        
        session.add_message(Message::user("Test"));
        session = manager.update(session).await.unwrap();
        
        let messages = manager.get_messages(&session.session_id).await.unwrap();
        assert_eq!(messages.len(), 1);
    }

    #[tokio::test]
    async fn test_get_nonexistent_session() {
        let manager = InMemorySessionManager::new();
        let result = manager.get("nonexistent").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_add_message_to_nonexistent_session() {
        let manager = InMemorySessionManager::new();
        let result = manager.add_message("nonexistent", Message::user("Test")).await;
        assert!(result.is_err());
    }
}
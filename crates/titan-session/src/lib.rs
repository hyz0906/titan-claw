//! Titan-Session: Session management for multi-agent conversations.
//!
//! Provides session tracking, message history storage, and session isolation
//! for multi-user and multi-conversation scenarios.

pub mod manager;
pub mod session;
pub mod sqlite_store;

pub use manager::{InMemorySessionManager, SessionManager};
pub use session::{Message, MessageRole, Session, SessionError, SessionResult};
pub use sqlite_store::SQLiteSessionStore;
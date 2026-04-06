//! HTTP routes and handlers for Titan-Server.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use titan_agent::AgentLoopError;
use titan_llm::{LlmClient, Message as LlmMessage};
use titan_memory::InMemoryStore;
use titan_session::{Message, SessionManager, SessionError};

/// Server state shared across handlers.
pub struct ServerState<L, M>
where
    L: LlmClient,
    M: SessionManager,
{
    pub session_manager: Arc<M>,
    pub llm_client: Arc<L>,
    pub _phantom: std::marker::PhantomData<(L, M)>,
}

impl<L, M> Clone for ServerState<L, M>
where
    L: LlmClient,
    M: SessionManager,
{
    fn clone(&self) -> Self {
        Self {
            session_manager: self.session_manager.clone(),
            llm_client: self.llm_client.clone(),
            _phantom: std::marker::PhantomData,
        }
    }
}

/// Request to send a chat message.
#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    /// Session ID (optional, will create new session if not provided).
    pub session_id: Option<String>,
    /// User message content.
    pub message: String,
    /// User ID (optional).
    pub user_id: Option<String>,
}

/// Response to a chat message.
#[derive(Debug, Serialize)]
pub struct ChatResponse {
    /// Session ID.
    pub session_id: String,
    /// Assistant's response.
    pub response: String,
    /// Whether the request was successful.
    pub success: bool,
    /// Error message (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Session list item.
#[derive(Debug, Serialize)]
pub struct SessionListItem {
    /// Session ID.
    pub session_id: String,
    /// User ID (if any).
    pub user_id: Option<String>,
    /// Number of messages.
    pub message_count: usize,
    /// Creation timestamp.
    pub created_at: u64,
    /// Last update timestamp.
    pub updated_at: u64,
}

/// Session history response.
#[derive(Debug, Serialize)]
pub struct SessionHistoryResponse {
    /// Session ID.
    pub session_id: String,
    /// Messages in the session.
    pub messages: Vec<MessageItem>,
    /// Whether the request was successful.
    pub success: bool,
    /// Error message (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Message in a session.
#[derive(Debug, Serialize)]
pub struct MessageItem {
    pub role: String,
    pub content: String,
    pub timestamp: u64,
}

impl From<Message> for MessageItem {
    fn from(msg: Message) -> Self {
        Self {
            role: format!("{:?}", msg.role).to_lowercase(),
            content: msg.content,
            timestamp: msg.timestamp,
        }
    }
}

/// Generic API error response.
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Create the HTTP router with all routes.
pub fn create_router<L, M>(state: ServerState<L, M>) -> Router
where
    L: LlmClient + 'static,
    M: SessionManager + 'static,
{
    Router::new()
        .route("/api/agent/chat", post(chat_handler))
        .route("/api/agent/chat/{session_id}", get(session_history_handler))
        .route("/api/agent/sessions", get(list_sessions_handler))
        .route("/api/agent/sessions/{session_id}", delete(delete_session_handler))
        .with_state(state)
}

/// POST /api/agent/chat - Send a chat message
async fn chat_handler<L, M>(
    State(state): State<ServerState<L, M>>,
    Json(req): Json<ChatRequest>,
) -> Result<Json<ChatResponse>, AppError>
where
    L: LlmClient + 'static,
    M: SessionManager + 'static,
{
    // Get or create session
    let session = if let Some(session_id) = &req.session_id {
        state.session_manager.get(session_id).await?
    } else {
        state.session_manager.create(req.user_id.clone()).await?
    };

    let session_id = session.session_id.clone();

    // Add user message to session
    let user_message = Message::user(&req.message);
    state.session_manager.add_message(&session_id, user_message.clone()).await?;

    // Convert session Message to LLM Message
    let llm_user_message = LlmMessage::user(&user_message.content);
    let options = titan_llm::CompletionOptions::chat(vec![llm_user_message]);

    // Call LLM (non-streaming)
    let response = state.llm_client.complete(options).await?;
    
    // Extract content
    let content = response.choices
        .first()
        .map(|c| c.message.content.clone())
        .unwrap_or_default();

    // Add assistant message to session
    let assistant_message = Message::assistant(&content);
    state.session_manager.add_message(&session_id, assistant_message).await?;

    Ok(Json(ChatResponse {
        session_id,
        response: content,
        success: true,
        error: None,
    }))
}

/// GET /api/agent/chat/{session_id} - Get session history
async fn session_history_handler<L, M>(
    State(state): State<ServerState<L, M>>,
    Path(session_id): Path<String>,
) -> Result<Json<SessionHistoryResponse>, AppError>
where
    L: LlmClient + 'static,
    M: SessionManager + 'static,
{
    let session = state.session_manager.get(&session_id).await?;

    let messages: Vec<MessageItem> = session
        .messages
        .into_iter()
        .map(MessageItem::from)
        .collect();

    Ok(Json(SessionHistoryResponse {
        session_id,
        messages,
        success: true,
        error: None,
    }))
}

/// GET /api/agent/sessions - List all sessions
async fn list_sessions_handler<L, M>(
    State(state): State<ServerState<L, M>>,
) -> Result<Json<Vec<SessionListItem>>, AppError>
where
    L: LlmClient + 'static,
    M: SessionManager + 'static,
{
    let sessions = state.session_manager.list_all().await?;

    let items: Vec<SessionListItem> = sessions
        .into_iter()
        .map(|s| SessionListItem {
            session_id: s.session_id,
            user_id: s.user_id,
            message_count: s.messages.len(),
            created_at: s.created_at,
            updated_at: s.updated_at,
        })
        .collect();

    Ok(Json(items))
}

/// DELETE /api/agent/sessions/{session_id} - Delete a session
async fn delete_session_handler<L, M>(
    State(state): State<ServerState<L, M>>,
    Path(session_id): Path<String>,
) -> Result<StatusCode, AppError>
where
    L: LlmClient + 'static,
    M: SessionManager + 'static,
{
    state.session_manager.delete(&session_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Custom error type for the server.
#[derive(Debug)]
pub struct AppError(anyhow::Error);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: self.0.to_string(),
            }),
        )
        .into_response()
    }
}

impl From<SessionError> for AppError {
    fn from(err: SessionError) -> Self {
        Self(err.into())
    }
}

impl From<AgentLoopError> for AppError {
    fn from(err: AgentLoopError) -> Self {
        Self(err.into())
    }
}

impl From<titan_llm::LlmError> for AppError {
    fn from(err: titan_llm::LlmError) -> Self {
        Self(err.into())
    }
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        Self(err)
    }
}

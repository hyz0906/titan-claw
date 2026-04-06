//! Titan-Server: HTTP Server for Titan-Claw multi-agent framework.
//!
//! Provides a RESTful HTTP API for interacting with the Titan-Claw agent system.
//!
//! # Endpoints
//!
//! - POST /api/agent/chat - Send a chat message
//! - GET /api/agent/chat/{session_id} - Get session history
//! - GET /api/agent/sessions - List all sessions
//! - DELETE /api/agent/sessions/{session_id} - Delete a session

pub mod routes;

pub use routes::{create_router, ServerState};

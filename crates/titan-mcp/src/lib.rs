//! Titan-MCP: MCP (Model Context Protocol) types and JSON-RPC 2.0 implementation
//!
//! This crate provides:
//! - JSON-RPC 2.0 message types (Request, Response, Notification)
//! - MCP protocol messages (initialize, tools/list, tools/call, etc.)
//! - Tool definition schema compatible with MCP specification
//! - MCP ↔ Agent bridge for adapting MCP tools as Titan Tools

mod types;
mod jsonrpc;
pub mod bridge;

pub use types::*;
pub use jsonrpc::*;
pub use bridge::{McpClient, McpToolAdapter, McpToolBridge, McpToolInfo, MockMcpClient};

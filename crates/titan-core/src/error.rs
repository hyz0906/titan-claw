//! Unified error types for Titan-Claw.
//!
//! Uses `thiserror` for library-level errors and `anyhow` for application-level
//! error propagation. All crates in the workspace convert their domain errors
//! into [`TitanError`] at the boundary.

use std::time::Duration;

/// Result type alias for Titan-Claw operations.
pub type TitanResult<T> = Result<T, TitanError>;

/// Top-level error type for Titan-Claw.
///
/// Each variant corresponds to a domain within the framework.
/// Downstream crates define their own error enums and implement
/// `From<DomainError> for TitanError`.
#[derive(Debug, thiserror::Error)]
pub enum TitanError {
    /// Errors from the Wasm sandbox runtime.
    #[error("Wasm sandbox error: {0}")]
    Wasm(String),

    /// Errors from tool execution.
    #[error("Tool error: {0}")]
    Tool(String),

    /// Errors from memory/storage operations.
    #[error("Memory error: {0}")]
    Memory(String),

    /// Errors from MCP protocol handling.
    #[error("MCP protocol error: {0}")]
    Mcp(String),

    /// Errors from agent scheduling/messaging.
    #[error("Agent error: {0}")]
    Agent(String),

    /// Configuration errors.
    #[error("Configuration error: {0}")]
    Config(String),

    /// I/O errors.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Serialization errors.
    #[error("Serialization error: {0}")]
    Serialization(String),

    /// Errors from the task scheduler.
    #[error("Scheduler error: {0}")]
    Scheduler(String),
}

impl TitanError {
    /// Create a Wasm variant from a message.
    pub fn wasm(msg: impl Into<String>) -> Self {
        Self::Wasm(msg.into())
    }

    /// Create a Tool variant from a message.
    pub fn tool(msg: impl Into<String>) -> Self {
        Self::Tool(msg.into())
    }
}

impl From<serde_json::Error> for TitanError {
    fn from(e: serde_json::Error) -> Self {
        TitanError::Serialization(e.to_string())
    }
}

/// Wasm-specific error type for the sandbox runtime.
///
/// Mirrors IronClaw's `WasmError` design, adapted for Titan-Claw's
/// simplified architecture. Kept separate from `TitanError` so the
/// Wasm crate can provide detailed error context before converting.
#[derive(Debug, thiserror::Error)]
pub enum WasmSandboxError {
    /// Failed to create the Wasmtime engine.
    #[error("Engine creation failed: {0}")]
    EngineCreationFailed(String),

    /// Failed to compile Wasm bytes into a module.
    #[error("Compilation failed: {0}")]
    CompilationFailed(String),

    /// Failed to instantiate the module.
    #[error("Instantiation failed: {0}")]
    InstantiationFailed(String),

    /// Execution trapped (e.g., unreachable, memory access violation).
    #[error("Execution trapped: {0}")]
    Trapped(String),

    /// Fuel limit exhausted during execution.
    #[error("Fuel exhausted: execution exceeded {limit} fuel units")]
    FuelExhausted {
        /// The fuel limit that was exceeded.
        limit: u64,
    },

    /// Memory limit exceeded during execution.
    #[error("Memory limit exceeded: {used} bytes used, {limit} bytes allowed")]
    MemoryExceeded {
        /// Bytes used when limit was hit.
        used: u64,
        /// Maximum allowed bytes.
        limit: u64,
    },

    /// Required export not found in module.
    #[error("Missing export: {0}")]
    MissingExport(String),

    /// Host function error.
    #[error("Host error: {0}")]
    HostError(String),

    /// Execution timed out.
    #[error("Execution timed out after {0:?}")]
    Timeout(Duration),

    /// Path traversal attempt blocked.
    #[error("Path traversal blocked: {0}")]
    PathTraversalBlocked(String),

    /// Invalid Wasm module.
    #[error("Invalid Wasm module: {0}")]
    InvalidModule(String),
}

impl From<WasmSandboxError> for TitanError {
    fn from(e: WasmSandboxError) -> Self {
        TitanError::Wasm(e.to_string())
    }
}

impl From<std::io::Error> for WasmSandboxError {
    fn from(e: std::io::Error) -> Self {
        WasmSandboxError::HostError(e.to_string())
    }
}

/// A validated, non-empty tool name.
///
/// Rejects empty strings, path separators, and null bytes at construction
/// time to prevent injection attacks via tool names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ToolName(String);

impl ToolName {
    /// Create a new tool name, validating the input.
    ///
    /// # Errors
    ///
    /// Returns an error if the name is empty, contains path separators,
    /// null bytes, or exceeds 256 characters.
    pub fn new(name: impl AsRef<str>) -> TitanResult<Self> {
        let s = name.as_ref();
        if s.is_empty() {
            return Err(TitanError::Config("tool name must not be empty".into()));
        }
        if s.len() > 256 {
            return Err(TitanError::Config(
                "tool name must not exceed 256 characters".into(),
            ));
        }
        if s.contains('/') || s.contains('\\') || s.contains('\0') || s.contains("..") {
            return Err(TitanError::Config(
                "tool name must not contain path separators, null bytes, or '..'".into(),
            ));
        }
        Ok(Self(s.to_string()))
    }

    /// Get the name as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ToolName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for ToolName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_titan_error_wasm_variant() {
        let err = TitanError::wasm("compilation failed");
        let msg = err.to_string();
        assert!(msg.contains("Wasm sandbox error"));
        assert!(msg.contains("compilation failed"));
    }

    #[test]
    fn test_titan_error_tool_variant() {
        let err = TitanError::tool("not found");
        assert!(err.to_string().contains("Tool error"));
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn test_titan_error_from_io() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let titan_err: TitanError = io_err.into();
        assert!(titan_err.to_string().contains("I/O error"));
    }

    #[test]
    fn test_titan_error_from_serde() {
        let serde_err: serde_json::Error =
            serde_json::from_str::<serde_json::Value>("{invalid}").unwrap_err();
        let titan_err: TitanError = serde_err.into();
        assert!(titan_err.to_string().contains("Serialization error"));
    }

    #[test]
    fn test_wasm_sandbox_error_display() {
        let err = WasmSandboxError::FuelExhausted { limit: 1_000_000 };
        assert!(err.to_string().contains("1000000"));

        let err = WasmSandboxError::MemoryExceeded {
            used: 20_000_000,
            limit: 10_000_000,
        };
        assert!(err.to_string().contains("20000000"));
        assert!(err.to_string().contains("10000000"));
    }

    #[test]
    fn test_wasm_sandbox_error_to_titan_error() {
        let wasm_err = WasmSandboxError::Trapped("test trap".into());
        let titan_err: TitanError = wasm_err.into();
        assert!(titan_err.to_string().contains("Wasm sandbox error"));
        assert!(titan_err.to_string().contains("test trap"));
    }

    #[test]
    fn test_tool_name_valid() {
        assert!(ToolName::new("calculator").is_ok());
        assert!(ToolName::new("my-tool_v2").is_ok());
        assert!(ToolName::new("a").is_ok());
    }

    #[test]
    fn test_tool_name_rejects_empty() {
        assert!(ToolName::new("").is_err());
    }

    #[test]
    fn test_tool_name_rejects_path_separators() {
        assert!(ToolName::new("../evil").is_err());
        assert!(ToolName::new("foo/bar").is_err());
        assert!(ToolName::new("foo\\bar").is_err());
    }

    #[test]
    fn test_tool_name_rejects_null_bytes() {
        assert!(ToolName::new("bad\0name").is_err());
    }

    #[test]
    fn test_tool_name_rejects_too_long() {
        let long_name = "x".repeat(257);
        assert!(ToolName::new(&long_name).is_err());
    }

    #[test]
    fn test_tool_name_display() {
        let name = ToolName::new("calc").unwrap();
        assert_eq!(name.as_str(), "calc");
        assert_eq!(format!("{}", name), "calc");
    }
}

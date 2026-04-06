//! Titan-Wasm: Wasm sandbox runtime for Titan-Claw.
//!
//! Provides a Wasmtime-based sandbox for executing untrusted tools compiled
//! to WebAssembly. Design principles borrowed from IronClaw:
//!
//! - **Compile once, instantiate fresh**: Tools are validated and compiled at
//!   registration time. Each execution creates a fresh instance.
//! - **Fuel metering**: CPU usage limited via Wasmtime's fuel system.
//! - **Memory limits**: Memory growth bounded via `ResourceLimiter`.
//! - **No filesystem access**: Wasm modules cannot access the host filesystem.
//! - **No network access**: Wasm modules cannot make network calls.
//!
//! # Architecture
//!
//! ```text
//! ┌──────────────────────────────────────────────┐
//! │              Wasm Sandbox                     │
//! │                                               │
//! │  Wasm bytes ──▶ Compile ──▶ Instantiate ──▶ Execute
//! │                  (once)      (per call)   (fuel-limited)
//! │                                               │
//! │  Host API: log(level, message)                │
//! │            now() -> timestamp                 │
//! │  No FS, No Network, No Env                    │
//! └──────────────────────────────────────────────┘
//! ```

pub mod error;
pub mod host;
pub mod limits;
pub mod runtime;

pub use error::WasmSandboxError;
pub use host::{HostState, LogEntry, LogLevel, SharedHostState};
pub use limits::{FuelConfig, ResourceLimits, WasmResourceLimiter, DEFAULT_FUEL_LIMIT, DEFAULT_MEMORY_LIMIT, DEFAULT_TIMEOUT};
pub use runtime::{WasmRuntime, WasmRuntimeConfig, CompiledModule};

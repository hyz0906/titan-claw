//! Wasm sandbox runtime for Titan-Claw.
//!
//! Provides a secure, configurable Wasmtime-based sandbox for executing
//! untrusted tools. Compile once, instantiate fresh per execution.

use std::sync::Arc;

use wasmtime::{Config, Engine, Module, OptLevel, Store};

use crate::error::WasmSandboxError;
use crate::host::{HostState, LogEntry};
use crate::limits::ResourceLimits;

/// Configuration for the Wasm runtime.
#[derive(Debug, Clone)]
pub struct WasmRuntimeConfig {
    /// Default resource limits for tool execution.
    pub default_limits: ResourceLimits,
    /// Whether to enable fuel metering.
    pub fuel_enabled: bool,
    /// Cranelift optimization level.
    pub optimization_level: OptLevel,
}

impl Default for WasmRuntimeConfig {
    fn default() -> Self {
        Self {
            default_limits: ResourceLimits::default(),
            fuel_enabled: true,
            optimization_level: OptLevel::Speed,
        }
    }
}

impl WasmRuntimeConfig {
    /// Create a minimal config for testing.
    pub fn for_testing() -> Self {
        Self {
            default_limits: ResourceLimits::for_testing(),
            fuel_enabled: true,
            optimization_level: OptLevel::None,
        }
    }
}

/// A compiled Wasm module ready for instantiation.
pub struct CompiledModule {
    name: String,
    module: Arc<Module>,
    limits: ResourceLimits,
}

impl CompiledModule {
    pub fn name(&self) -> &str { &self.name }
    pub fn limits(&self) -> &ResourceLimits { &self.limits }
}

/// Wasm sandbox runtime.
pub struct WasmRuntime {
    engine: Engine,
    config: WasmRuntimeConfig,
}

impl WasmRuntime {
    /// Create a new runtime with the given configuration.
    pub fn new(config: WasmRuntimeConfig) -> Result<Self, WasmSandboxError> {
        let mut wasmtime_config = Config::new();
        if config.fuel_enabled {
            wasmtime_config.consume_fuel(true);
        }
        wasmtime_config.wasm_threads(false);
        wasmtime_config.cranelift_opt_level(config.optimization_level);

        let engine = Engine::new(&wasmtime_config)
            .map_err(|e| WasmSandboxError::EngineCreationFailed(e.to_string()))?;

        Ok(Self { engine, config })
    }

    /// Compile a Wasm module from bytes.
    pub fn compile(
        &self,
        name: impl Into<String>,
        wasm_bytes: &[u8],
        limits: Option<ResourceLimits>,
    ) -> Result<CompiledModule, WasmSandboxError> {
        let name = name.into();
        let effective_limits = limits.unwrap_or_else(|| self.config.default_limits.clone());

        let module = Module::from_binary(&self.engine, wasm_bytes)
            .map_err(|e| WasmSandboxError::CompilationFailed(e.to_string()))?;

        Ok(CompiledModule {
            name,
            module: Arc::new(module),
            limits: effective_limits,
        })
    }

    /// Execute a compiled Wasm module function. Returns collected logs.
    pub fn execute(
        &self,
        module: &CompiledModule,
        function: &str,
    ) -> Result<Vec<LogEntry>, WasmSandboxError> {
        let host_state = HostState::new();
        let mut store = Store::new(&self.engine, host_state);

        if self.config.fuel_enabled {
            store.set_fuel(module.limits.fuel).ok();
        }

        // Instantiate
        let instance = wasmtime::Instance::new(&mut store, &module.module, &[])
            .map_err(|e| WasmSandboxError::InstantiationFailed(e.to_string()))?;

        // Get function — currently only supports () -> ()
        let func = instance
            .get_typed_func::<(), ()>(&mut store, function)
            .map_err(|e| WasmSandboxError::MissingExport(format!(
                "function '{}' not found: {}", function, e
            )))?;

        // Call
        func.call(&mut store, ())
            .map_err(|e| WasmSandboxError::Trapped(e.to_string()))?;

        // Collect logs
        let logs = store.into_data().take_logs();
        Ok(logs)
    }

    /// Convenience: compile + execute in one step.
    pub fn compile_and_execute(
        &self,
        name: impl Into<String>,
        wasm_bytes: &[u8],
        function: &str,
        limits: Option<ResourceLimits>,
    ) -> Result<Vec<LogEntry>, WasmSandboxError> {
        let module = self.compile(name, wasm_bytes, limits)?;
        self.execute(&module, function)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::DEFAULT_FUEL_LIMIT;

    #[test]
    fn test_runtime_creation() {
        let runtime = WasmRuntime::new(WasmRuntimeConfig::for_testing()).unwrap();
        let _ = &runtime.engine;
    }

    #[test]
    fn test_config_default() {
        let config = WasmRuntimeConfig::default();
        assert!(matches!(config.optimization_level, OptLevel::Speed));
        assert!(config.fuel_enabled);
    }

    #[test]
    fn test_config_testing() {
        let config = WasmRuntimeConfig::for_testing();
        assert!(matches!(config.optimization_level, OptLevel::None));
        assert_eq!(config.default_limits.fuel, 100_000); // ResourceLimits::for_testing() default
    }

    #[test]
    fn test_compile_empty_module() {
        let runtime = WasmRuntime::new(WasmRuntimeConfig::for_testing()).unwrap();
        let wasm = wat::parse_str("(module)").unwrap();
        let _module = runtime.compile("empty", &wasm, None).unwrap();
    }

    #[test]
    fn test_execute_noop_function() {
        let runtime = WasmRuntime::new(WasmRuntimeConfig::for_testing()).unwrap();
        let wasm = wat::parse_str(
            r#"(module (func $noop (export "run")))"#
        ).unwrap();
        let module = runtime.compile("noop", &wasm, None).unwrap();
        let logs = runtime.execute(&module, "run").unwrap();
        assert!(logs.is_empty());
    }

    #[test]
    fn test_fuel_exhaustion() {
        let runtime = WasmRuntime::new(WasmRuntimeConfig::for_testing()).unwrap();
        let wasm = wat::parse_str(
            r#"(module
                (func $loop (export "run")
                    (loop $inf br $inf)))
            "#
        ).unwrap();
        let tight_limits = ResourceLimits {
            fuel: 100,
            ..ResourceLimits::for_testing()
        };
        let module = runtime.compile("infinite", &wasm, Some(tight_limits)).unwrap();
        let result = runtime.execute(&module, "run");
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_wasm() {
        let runtime = WasmRuntime::new(WasmRuntimeConfig::for_testing()).unwrap();
        let result = runtime.compile("bad", &[0x00, 0x01, 0x02], None);
        assert!(result.is_err());
    }

    #[test]
    fn test_missing_function() {
        let runtime = WasmRuntime::new(WasmRuntimeConfig::for_testing()).unwrap();
        let wasm = wat::parse_str("(module)").unwrap();
        let module = runtime.compile("empty", &wasm, None).unwrap();
        let result = runtime.execute(&module, "nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_default_fuel_limit() {
        assert_eq!(DEFAULT_FUEL_LIMIT, 10_000_000);
    }
}

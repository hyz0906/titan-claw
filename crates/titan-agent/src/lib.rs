//! Titan-Agent: Actor-model Multi-Agent orchestration for Titan-Claw.
//!
//! Provides an event-driven, actor-based framework for coordinating multiple
//! AI agents. Each agent runs as an independent tokio task, communicating
//! through a shared broadcast event bus.
//!
//! # Architecture
//!
//! ```text
//! ┌──────────────┐    Task     ┌──────────────┐
//! │ Orchestrator  │──────────▶│   Event Bus   │
//! │              │◀──Response─│  (broadcast)  │
//! └──────────────┘            └──────┬───────┘
//!        │                           │
//!        │  spawn                    │ subscribe
//!        ▼                           ▼
//! ┌──────────────┐          ┌──────────────┐
//! │  Agent A     │          │  Agent B     │
//! │ (retriever)  │          │ (summarizer) │
//! │              │          │              │
//! │ ┌──────────┐ │          │ ┌──────────┐ │
//! │ │ Tool     │ │          │ │ Tool     │ │
//! │ │ Registry │ │          │ │ Registry │ │
//! │ ├──────────┤ │          │ ├──────────┤ │
//! │ │ Memory   │ │          │ │ Memory   │ │
//! │ │ Store    │ │          │ │ Store    │ │
//! │ └──────────┘ │          │ └──────────┘ │
//! └──────────────┘          └──────────────┘
//! ```

pub mod agent;
pub mod agent_loop;
pub mod bus;
pub mod orchestrator;
pub mod subagent;
pub mod tool_executor;
pub mod types;

pub use agent::{Agent, AgentConfig};
pub use agent_loop::{AgentLoop, AgentLoopConfig, AgentLoopError, DEFAULT_MAX_ITERATIONS};
pub use bus::{EventBus, EventBusHandle};
pub use orchestrator::{Orchestrator, DispatchStrategy};
pub use subagent::{MockSubAgent, SubAgent, SubAgentManager, SubAgentResult, SubAgentStatus};
pub use types::{AgentId, AgentRole, Response, Task, TaskId, TaskPriority};

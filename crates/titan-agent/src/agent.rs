//! Agent implementation: the actor that processes tasks.

use async_trait::async_trait;
use titan_core::tool::{Tool, ToolInput, ToolOutput, ToolRegistry};
use titan_memory::memory::{Memory, MemoryEntry, MemoryQuery};

use crate::bus::{BusEvent, EventBusHandle};
use crate::types::{AgentId, AgentRole, Response, Task};

/// Configuration for an Agent.
#[derive(Debug, Clone)]
pub struct AgentConfig {
    /// The agent's unique ID.
    pub id: AgentId,
    /// The agent's role.
    pub role: AgentRole,
    /// Human-readable description.
    pub description: String,
}

impl AgentConfig {
    pub fn new(id: impl Into<AgentId>, role: AgentRole) -> Self {
        Self {
            id: id.into(),
            role,
            description: String::new(),
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }
}

/// The Agent trait: processes tasks and produces responses.
#[async_trait]
pub trait Agent: Send + Sync {
    /// Get the agent's configuration.
    fn config(&self) -> &AgentConfig;

    /// Process a task and return a response.
    async fn handle(&self, task: Task) -> Response;

    /// Get the agent's ID.
    fn id(&self) -> &AgentId {
        &self.config().id
    }

    /// Get the agent's role.
    fn role(&self) -> &AgentRole {
        &self.config().role
    }
}

/// A simple agent with tool and memory access.
pub struct BasicAgent {
    config: AgentConfig,
    tool_registry: ToolRegistry,
    event_bus: EventBusHandle,
}

impl BasicAgent {
    pub fn new(config: AgentConfig, event_bus: EventBusHandle) -> Self {
        Self {
            config,
            tool_registry: ToolRegistry::new(),
            event_bus,
        }
    }

    pub fn register_tool(&mut self, tool: Box<dyn Tool>) {
        self.tool_registry.register(tool);
    }

    /// Run the agent loop: listen for tasks and process them.
    pub async fn run<A: Agent>(&self, agent: &A) {
        let mut rx = self.event_bus.subscribe();
        while let Ok(event) = rx.recv().await {
            if let BusEvent::Task(task) = event {
                // Check if this task targets us
                let should_handle = task.target_agent.as_ref() == Some(&self.config.id)
                    || task.target_role.as_ref() == Some(&self.config.role)
                    || (task.target_agent.is_none() && task.target_role.is_none());

                if should_handle {
                    let response = agent.handle(task).await;
                    let _ = self.event_bus.publish_response(response);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAgent {
        config: AgentConfig,
    }

    impl MockAgent {
        fn new(id: &str, role: AgentRole) -> Self {
            Self {
                config: AgentConfig::new(id, role),
            }
        }
    }

    #[async_trait]
    impl Agent for MockAgent {
        fn config(&self) -> &AgentConfig {
            &self.config
        }

        async fn handle(&self, task: Task) -> Response {
            Response::ok(task.id.clone(), self.id().clone(), format!("Processed: {}", task.content))
        }
    }

    #[tokio::test]
    async fn test_mock_agent() {
        let agent = MockAgent::new("test-agent", AgentRole::General);
        let task = Task::new("Hello world");
        let response = agent.handle(task).await;
        assert!(response.success);
        assert!(response.content.contains("Processed"));
    }

    #[test]
    fn test_agent_config() {
        let config = AgentConfig::new("agent-1", AgentRole::Retriever)
            .with_description("Searches for info");
        assert_eq!(config.id.as_str(), "agent-1");
    }

    #[tokio::test]
    async fn test_agent_by_role() {
        let agent = MockAgent::new("retriever-1", AgentRole::Retriever);
        let task = Task::for_role(AgentRole::Retriever, "Find relevant info");
        let response = agent.handle(task).await;
        assert!(response.success);
    }
}
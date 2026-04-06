//! SubAgent system for Titan-Agent.
//!
//! Provides a subagent framework for spawning and managing specialized agents
//! that can handle specific tasks. Each subagent implements the `SubAgent` trait
//! and can be registered with a `SubAgentManager` for orchestration.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Status of a subagent task execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SubAgentStatus {
    /// Task is pending execution.
    Pending,
    /// Task is currently running.
    Running,
    /// Task completed successfully.
    Completed,
    /// Task failed with an error.
    Failed,
}

impl fmt::Display for SubAgentStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubAgentStatus::Pending => write!(f, "pending"),
            SubAgentStatus::Running => write!(f, "running"),
            SubAgentStatus::Completed => write!(f, "completed"),
            SubAgentStatus::Failed => write!(f, "failed"),
        }
    }
}

/// Result of a subagent task execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubAgentResult {
    /// Name of the agent that executed the task.
    pub agent_name: String,
    /// The task that was executed.
    pub task: String,
    /// The response produced by the agent.
    pub response: String,
    /// Duration of the execution.
    pub duration: Duration,
    /// Status of the execution.
    pub status: SubAgentStatus,
}

impl SubAgentResult {
    /// Create a new successful result.
    pub fn ok(
        agent_name: impl Into<String>,
        task: impl Into<String>,
        response: impl Into<String>,
        duration: Duration,
    ) -> Self {
        Self {
            agent_name: agent_name.into(),
            task: task.into(),
            response: response.into(),
            duration,
            status: SubAgentStatus::Completed,
        }
    }

    /// Create a new failed result.
    pub fn err(
        agent_name: impl Into<String>,
        task: impl Into<String>,
        error: impl Into<String>,
        duration: Duration,
    ) -> Self {
        Self {
            agent_name: agent_name.into(),
            task: task.into(),
            response: error.into(),
            duration,
            status: SubAgentStatus::Failed,
        }
    }

    /// Check if the result is successful.
    pub fn is_success(&self) -> bool {
        self.status == SubAgentStatus::Completed
    }

    /// Check if the result is a failure.
    pub fn is_failure(&self) -> bool {
        self.status == SubAgentStatus::Failed
    }
}

/// Trait for implementing a subagent.
///
/// A subagent is a specialized agent that can handle specific types of tasks.
/// Each subagent has a name, description, and a `handle` method that processes
/// a task and returns a result.
#[async_trait::async_trait]
pub trait SubAgent: Send + Sync {
    /// Get the name of this subagent.
    fn name(&self) -> &str;

    /// Get a description of what this subagent does.
    fn description(&self) -> &str;

    /// Handle a task and return a result.
    async fn handle(&self, task: String) -> SubAgentResult;
}

/// Manager for subagents.
///
/// Provides registration, listing, spawning, and result management for subagents.
pub struct SubAgentManager {
    /// Registered subagents.
    agents: HashMap<String, Arc<dyn SubAgent>>,
    /// Results from completed subagent executions.
    results: Vec<SubAgentResult>,
}

impl SubAgentManager {
    /// Create a new subagent manager.
    pub fn new() -> Self {
        Self {
            agents: HashMap::new(),
            results: Vec::new(),
        }
    }

    /// Register a subagent.
    pub fn register(&mut self, agent: Arc<dyn SubAgent>) {
        self.agents.insert(agent.name().to_string(), agent);
    }

    /// List all registered subagents.
    pub fn list(&self) -> Vec<(&str, &str)> {
        self.agents
            .values()
            .map(|agent| (agent.name(), agent.description()))
            .collect()
    }

    /// Spawn a subagent task and wait for completion.
    ///
    /// # Arguments
    /// * `agent_name` - Name of the agent to spawn
    /// * `task` - Task to execute
    ///
    /// # Returns
    /// The result of the task execution, or a failure result if the agent is not found.
    pub async fn spawn_and_wait(&mut self, agent_name: &str, task: String) -> SubAgentResult {
        match self.agents.get(agent_name) {
            Some(agent) => {
                let result = agent.handle(task).await;
                self.results.push(result.clone());
                result
            }
            None => SubAgentResult::err(
                agent_name,
                task,
                format!("Agent '{}' not found", agent_name),
                Duration::from_secs(0),
            ),
        }
    }

    /// Get all results.
    pub fn results(&self) -> &[SubAgentResult] {
        &self.results
    }

    /// Clear all results.
    pub fn clear_results(&mut self) {
        self.results.clear();
    }
}

impl Default for SubAgentManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Mock subagent for testing.
///
/// Returns a predefined response for any task.
pub struct MockSubAgent {
    name: String,
    description: String,
    response: String,
    delay: Duration,
    should_fail: bool,
}

impl MockSubAgent {
    /// Create a new mock subagent with a predefined response.
    pub fn new(name: impl Into<String>, response: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: "Mock subagent for testing".to_string(),
            response: response.into(),
            delay: Duration::from_secs(0),
            should_fail: false,
        }
    }

    /// Set the description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// Set a delay for simulating work.
    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Make the mock subagent fail.
    pub fn with_failure(mut self) -> Self {
        self.should_fail = true;
        self
    }
}

#[async_trait::async_trait]
impl SubAgent for MockSubAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    async fn handle(&self, task: String) -> SubAgentResult {
        let start = Instant::now();

        // Simulate delay
        if self.delay > Duration::from_secs(0) {
            tokio::time::sleep(self.delay).await;
        }

        let duration = start.elapsed();

        if self.should_fail {
            SubAgentResult::err(&self.name, task, &self.response, duration)
        } else {
            SubAgentResult::ok(&self.name, task, &self.response, duration)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_subagent_status_display() {
        assert_eq!(format!("{}", SubAgentStatus::Pending), "pending");
        assert_eq!(format!("{}", SubAgentStatus::Running), "running");
        assert_eq!(format!("{}", SubAgentStatus::Completed), "completed");
        assert_eq!(format!("{}", SubAgentStatus::Failed), "failed");
    }

    #[tokio::test]
    async fn test_subagent_result_ok() {
        let result = SubAgentResult::ok("test-agent", "do something", "done", Duration::from_millis(100));
        
        assert_eq!(result.agent_name, "test-agent");
        assert_eq!(result.task, "do something");
        assert_eq!(result.response, "done");
        assert_eq!(result.status, SubAgentStatus::Completed);
        assert!(result.is_success());
        assert!(!result.is_failure());
    }

    #[tokio::test]
    async fn test_subagent_result_err() {
        let result = SubAgentResult::err("test-agent", "do something", "error occurred", Duration::from_millis(50));
        
        assert_eq!(result.agent_name, "test-agent");
        assert_eq!(result.status, SubAgentStatus::Failed);
        assert!(result.is_failure());
        assert!(!result.is_success());
    }

    #[tokio::test]
    async fn test_mock_subagent() {
        let mock = MockSubAgent::new("mock", "mock response");
        
        assert_eq!(mock.name(), "mock");
        assert_eq!(mock.description(), "Mock subagent for testing");
        
        let result = mock.handle("test task".to_string()).await;
        
        assert_eq!(result.agent_name, "mock");
        assert_eq!(result.task, "test task");
        assert_eq!(result.response, "mock response");
        assert_eq!(result.status, SubAgentStatus::Completed);
    }

    #[tokio::test]
    async fn test_subagent_manager() {
        let mut manager = SubAgentManager::new();
        
        // Register agents
        manager.register(Arc::new(MockSubAgent::new("agent-1", "response-1")));
        manager.register(Arc::new(MockSubAgent::new("agent-2", "response-2")));
        
        // List agents
        let agents = manager.list();
        assert_eq!(agents.len(), 2);
        
        // Spawn and wait
        let result = manager.spawn_and_wait("agent-1", "task-1".to_string()).await;
        assert_eq!(result.response, "response-1");
        
        // Check results
        assert_eq!(manager.results().len(), 1);
        
        // Spawn non-existent agent
        let result = manager.spawn_and_wait("unknown", "task".to_string()).await;
        assert_eq!(result.status, SubAgentStatus::Failed);
        assert!(result.response.contains("not found"));
        
        // Clear results
        manager.clear_results();
        assert_eq!(manager.results().len(), 0);
    }

    #[tokio::test]
    async fn test_mock_subagent_with_delay_and_failure() {
        let mock = MockSubAgent::new("failing-agent", "error message")
            .with_delay(Duration::from_millis(10))
            .with_failure();
        
        let result = mock.handle("failing task".to_string()).await;
        
        assert_eq!(result.status, SubAgentStatus::Failed);
        assert_eq!(result.response, "error message");
        assert!(result.duration >= Duration::from_millis(10));
    }
}

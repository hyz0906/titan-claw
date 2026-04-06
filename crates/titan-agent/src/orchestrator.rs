//! Orchestrator: manages multiple agents and dispatches tasks.

use crate::bus::{BusEvent, EventBusHandle};
use crate::types::{AgentId, AgentRole, Response, Task};

/// Strategy for dispatching tasks to agents.
#[derive(Debug, Clone, Default)]
pub enum DispatchStrategy {
    /// Send to any available agent.
    #[default]
    Any,
    /// Send to an agent matching a specific role.
    ByRole(AgentRole),
    /// Send to a specific agent by ID.
    ById(AgentId),
}

/// The Orchestrator manages agent lifecycle and task dispatch.
pub struct Orchestrator {
    event_bus: EventBusHandle,
    strategy: DispatchStrategy,
    pending_responses: std::sync::Arc<tokio::sync::Mutex<std::collections::HashMap<String, tokio::sync::oneshot::Sender<Response>>>>,
}

impl Orchestrator {
    pub fn new(event_bus: EventBusHandle) -> Self {
        Self {
            event_bus,
            strategy: DispatchStrategy::default(),
            pending_responses: std::sync::Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
        }
    }

    pub fn with_strategy(mut self, strategy: DispatchStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    /// Dispatch a task to agents and wait for a response.
    pub async fn dispatch(&self, task: Task) -> Result<Response, OrchestratorError> {
        let task_id = task.id.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        
        {
            let mut pending = self.pending_responses.lock().await;
            pending.insert(task_id.clone(), tx);
        }

        // Apply dispatch strategy
        let task = match &self.strategy {
            DispatchStrategy::Any => task,
            DispatchStrategy::ByRole(role) => {
                let mut t = task;
                t.target_role = Some(role.clone());
                t
            }
            DispatchStrategy::ById(id) => {
                let mut t = task;
                t.target_agent = Some(id.clone());
                t
            }
        };

        self.event_bus.publish_task(task)
            .map_err(|_| OrchestratorError::DispatchFailed("No subscribers".into()))?;

        // Wait for response with timeout
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            rx,
        ).await;

        // Clean up pending
        {
            let mut pending = self.pending_responses.lock().await;
            pending.remove(&task_id);
        }

        match result {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(_)) => Err(OrchestratorError::ResponseChannelClosed),
            Err(_) => Err(OrchestratorError::Timeout),
        }
    }

    /// Start a background task that matches responses to pending dispatches.
    pub fn start_response_handler(&self) {
        let mut rx = self.event_bus.subscribe();
        let pending = self.pending_responses.clone();

        tokio::spawn(async move {
            while let Ok(event) = rx.recv().await {
                if let BusEvent::Response(response) = event {
                    let mut pending = pending.lock().await;
                    if let Some(tx) = pending.remove(&response.task_id) {
                        let _ = tx.send(response);
                    }
                }
            }
        });
    }

    /// Get a handle to the event bus.
    pub fn event_bus(&self) -> &EventBusHandle {
        &self.event_bus
    }

    /// Shutdown all agents on the bus.
    pub fn shutdown(&self) -> Result<(), OrchestratorError> {
        self.event_bus.shutdown()
            .map_err(|_| OrchestratorError::DispatchFailed("No subscribers".into()))
    }
}

/// Orchestrator errors.
#[derive(Debug, thiserror::Error)]
pub enum OrchestratorError {
    #[error("Failed to dispatch task: {0}")]
    DispatchFailed(String),
    #[error("Response channel closed")]
    ResponseChannelClosed,
    #[error("Task timed out")]
    Timeout,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_dispatch_any() {
        let bus = crate::bus::EventBus::new(16);
        let handle = bus.handle();
        let orch = Orchestrator::new(handle.clone());
        orch.start_response_handler();

        // No agents running — should timeout
        let task = Task::new("Test");
        let result = tokio::time::timeout(
            std::time::Duration::from_millis(100),
            orch.dispatch(task),
        ).await;

        match result {
            Err(_) => {} // Expected: timeout (no agents)
            Ok(Err(OrchestratorError::Timeout)) => {} // Also fine
            Ok(Ok(_)) => panic!("Should not succeed without agents"),
            _ => panic!("Unexpected result"),
        }
    }

    #[tokio::test]
    async fn test_dispatch_with_response() {
        let bus = crate::bus::EventBus::new(16);
        let handle = bus.handle();
        let orch = Orchestrator::new(handle.clone());
        orch.start_response_handler();

        let mut rx = handle.subscribe();

        // Spawn a task dispatch
        let orch_clone = handle.clone();
        let task_id = "test-123".to_string();
        let handle_spawn = handle.clone();
        
        tokio::spawn(async move {
            let task = Task {
                id: task_id.clone(),
                content: "Hello".into(),
                target_agent: None,
                target_role: None,
                priority: crate::types::TaskPriority::Normal,
                parent_id: None,
                metadata: serde_json::Value::Null,
            };
            let _ = orch_clone.publish_task(task);
        });

        // Simulate an agent responding
        let event = rx.recv().await.unwrap();
        if let BusEvent::Task(task) = event {
            let response = Response::ok(&task.id, "mock-agent", "Done");
            handle.publish_response(response).unwrap();
        }

        // Give time for the handler to process
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    #[test]
    fn test_dispatch_strategy() {
        let bus = crate::bus::EventBus::new(16);
        let handle = bus.handle();
        
        let orch = Orchestrator::new(handle)
            .with_strategy(DispatchStrategy::ByRole(AgentRole::Retriever));
        
        assert!(matches!(orch.strategy, DispatchStrategy::ByRole(AgentRole::Retriever)));
    }
}
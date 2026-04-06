//! Channel implementations for Titan-Claw

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::Mutex;

/// Custom error type for channel operations
#[derive(Debug, thiserror::Error)]
pub enum TitanError {
    #[error("Channel not found: {0}")]
    ChannelNotFound(String),
    
    #[error("Send failed: {0}")]
    SendFailed(String),
    
    #[error("Receive failed: {0}")]
    ReceiveFailed(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// Inbound message from a channel
#[derive(Debug, Clone)]
pub struct InboundMessage {
    pub id: String,
    pub channel: String,
    pub sender: String,
    pub content: String,
    pub timestamp: DateTime<Utc>,
}

/// Outbound message to be sent via a channel
#[derive(Debug, Clone)]
pub struct OutboundMessage {
    pub recipient: String,
    pub content: String,
}

/// Core trait for message channels
#[async_trait]
pub trait Channel: Send + Sync {
    fn name(&self) -> &str;
    
    async fn send(&self, recipient: &str, message: &str) -> Result<(), TitanError>;
    
    async fn receive(&self) -> Result<InboundMessage, TitanError>;
}

/// Mock channel for testing and development
pub struct MockChannel {
    name: String,
    queue: Arc<RwLock<VecDeque<InboundMessage>>>,
    delay_ms: u64,
}

impl MockChannel {
    /// Create a new MockChannel with optional delay
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            queue: Arc::new(RwLock::new(VecDeque::new())),
            delay_ms: 0,
        }
    }
    
    /// Create a new MockChannel with simulated delay
    pub fn with_delay(name: &str, delay_ms: u64) -> Self {
        Self {
            name: name.to_string(),
            queue: Arc::new(RwLock::new(VecDeque::new())),
            delay_ms,
        }
    }
    
    /// Push a message into the mock channel (for testing)
    pub async fn push_message(&self, msg: InboundMessage) {
        self.queue.write().await.push_back(msg);
    }
}

#[async_trait]
impl Channel for MockChannel {
    fn name(&self) -> &str {
        &self.name
    }
    
    async fn send(&self, recipient: &str, message: &str) -> Result<(), TitanError> {
        if self.delay_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.delay_ms)).await;
        }
        // MockChannel doesn't actually store sent messages, just succeeds
        let _ = (recipient, message);
        Ok(())
    }
    
    async fn receive(&self) -> Result<InboundMessage, TitanError> {
        if self.delay_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.delay_ms)).await;
        }
        let msg = self.queue.write().await.pop_front();
        msg.ok_or_else(|| TitanError::ReceiveFailed("Queue empty".to_string()))
    }
}

/// Message router that routes messages to different channels
pub struct ChannelRouter {
    channels: std::collections::HashMap<String, Box<dyn Channel>>,
}

impl ChannelRouter {
    /// Create a new empty router
    pub fn new() -> Self {
        Self {
            channels: std::collections::HashMap::new(),
        }
    }
    
    /// Register a channel with a given name
    pub fn add(&mut self, channel: Box<dyn Channel>) {
        self.channels.insert(channel.name().to_string(), channel);
    }
    
    /// Send a message via a specific channel
    pub async fn send(&self, channel_name: &str, recipient: &str, message: &str) -> Result<(), TitanError> {
        let channel = self.channels
            .get(channel_name)
            .ok_or_else(|| TitanError::ChannelNotFound(channel_name.to_string()))?;
        
        channel.send(recipient, message).await
    }
    
    /// List all registered channel names
    pub fn list(&self) -> Vec<&str> {
        self.channels.keys().map(|s| s.as_str()).collect()
    }
    
    /// Get a reference to a channel by name
    pub fn get(&self, name: &str) -> Option<&dyn Channel> {
        self.channels.get(name).map(|b| b.as_ref())
    }
}

impl Default for ChannelRouter {
    fn default() -> Self {
        Self::new()
    }
}

/// Console channel that reads from stdin and writes to stdout
pub struct ConsoleChannel {
    name: String,
    stdin: Mutex<BufReader<tokio::io::Stdin>>,
    stdout: Mutex<tokio::io::Stdout>,
}

impl ConsoleChannel {
    /// Create a new ConsoleChannel
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            stdin: Mutex::new(BufReader::new(tokio::io::stdin())),
            stdout: Mutex::new(tokio::io::stdout()),
        }
    }
}

#[async_trait]
impl Channel for ConsoleChannel {
    fn name(&self) -> &str {
        &self.name
    }
    
    async fn send(&self, _recipient: &str, message: &str) -> Result<(), TitanError> {
        let mut stdout = self.stdout.lock().await;
        stdout
            .write_all(format!("[{}] {}\n", self.name, message).as_bytes())
            .await?;
        stdout.flush().await?;
        Ok(())
    }
    
    async fn receive(&self) -> Result<InboundMessage, TitanError> {
        let mut stdin = self.stdin.lock().await;
        let mut line = String::new();
        stdin.read_line(&mut line).await?;
        
        let content = line.trim().to_string();
        if content.is_empty() {
            return Err(TitanError::ReceiveFailed("Empty input".to_string()));
        }
        
        Ok(InboundMessage {
            id: uuid::Uuid::new_v4().to_string(),
            channel: self.name.clone(),
            sender: "user".to_string(),
            content,
            timestamp: Utc::now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    
    /// Helper to create an InboundMessage for testing
    fn make_msg(id: &str, channel: &str, sender: &str, content: &str) -> InboundMessage {
        InboundMessage {
            id: id.to_string(),
            channel: channel.to_string(),
            sender: sender.to_string(),
            content: content.to_string(),
            timestamp: Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap(),
        }
    }
    
    #[tokio::test]
    async fn test_mock_channel_send() {
        let channel = MockChannel::new("test");
        let result = channel.send("recipient", "Hello").await;
        assert!(result.is_ok());
    }
    
    #[tokio::test]
    async fn test_mock_channel_receive() {
        let channel = MockChannel::new("test");
        channel.push_message(make_msg("1", "test", "sender", "Hello")).await;
        
        let msg = channel.receive().await;
        assert!(msg.is_ok());
        assert_eq!(msg.unwrap().content, "Hello");
    }
    
    #[tokio::test]
    async fn test_router_dispatch() {
        let mut router = ChannelRouter::new();
        router.add(Box::new(MockChannel::new("mock1")));
        router.add(Box::new(MockChannel::new("mock2")));
        
        // Sending to existing channel should work
        let result = router.send("mock1", "recipient", "test").await;
        assert!(result.is_ok());
    }
    
    #[tokio::test]
    async fn test_router_send_by_name() {
        let mut router = ChannelRouter::new();
        router.add(Box::new(MockChannel::new("mychannel")));
        
        let result = router.send("mychannel", "recipient", "test").await;
        assert!(result.is_ok());
    }
    
    #[tokio::test]
    async fn test_router_register_multiple_channels() {
        let mut router = ChannelRouter::new();
        router.add(Box::new(MockChannel::new("channel1")));
        router.add(Box::new(MockChannel::new("channel2")));
        router.add(Box::new(MockChannel::new("channel3")));
        
        let list = router.list();
        assert_eq!(list.len(), 3);
        assert!(list.contains(&"channel1"));
        assert!(list.contains(&"channel2"));
        assert!(list.contains(&"channel3"));
    }
    
    #[tokio::test]
    async fn test_channel_trait_attributes() {
        // Verify Channel trait objects are Send + Sync
        fn assert_send_sync<T: Send + Sync>() {}
        
        let channel = MockChannel::new("test");
        assert_send_sync::<Box<dyn Channel>>();
        assert_send_sync::<Box<MockChannel>>();
        
        // Verify name() returns &str
        assert_eq!(channel.name(), "test");
    }
    
    #[tokio::test]
    async fn test_router_empty_channel_error() {
        let router = ChannelRouter::new();
        
        let result = router.send("nonexistent", "recipient", "test").await;
        assert!(result.is_err());
        match result {
            Err(TitanError::ChannelNotFound(name)) => {
                assert_eq!(name, "nonexistent");
            }
            _ => panic!("Expected ChannelNotFound error"),
        }
    }
    
    #[tokio::test]
    async fn test_mock_channel_message_order() {
        let channel = MockChannel::new("test");
        
        // Push messages in order
        channel.push_message(make_msg("1", "test", "sender", "First")).await;
        channel.push_message(make_msg("2", "test", "sender", "Second")).await;
        channel.push_message(make_msg("3", "test", "sender", "Third")).await;
        
        // Receive should return in FIFO order
        let msg1 = channel.receive().await.unwrap();
        let msg2 = channel.receive().await.unwrap();
        let msg3 = channel.receive().await.unwrap();
        
        assert_eq!(msg1.content, "First");
        assert_eq!(msg2.content, "Second");
        assert_eq!(msg3.content, "Third");
    }
}
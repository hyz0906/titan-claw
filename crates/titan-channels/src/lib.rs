//! Titan-Channels: Message channel abstraction for Titan-Claw
//!
//! This crate provides a unified message channel interface supporting
//! multiple channel implementations (Mock, Console, etc.).

pub mod channel;

pub use channel::*;

//! Shared local host. The agent has no OS handles and cannot choose its target.
pub mod engine;
pub use engine::*;
pub mod codex;
pub mod computer;
pub mod ipc;
pub mod platform;
pub mod speech;

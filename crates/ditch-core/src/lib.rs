//! Shared application domain, durable local sessions, and model API adapter.
mod inference;
mod session;
mod store;
mod tools;

pub use inference::{InferenceClient, InferenceConfig};
pub use session::{Message, MessageRole, Session};
pub use store::SessionStore;
pub use tools::{Approval, ToolAction, ToolExecutor, ToolOutput};

//! Shared application domain, durable local sessions, and model API adapter.
mod approval;
mod audit;
mod inference;
mod plan;
mod project;
mod workspace;
mod protocol;
mod session;
mod store;
mod task;
mod tools;
mod verification;

pub use approval::{ApprovalDecision, ApprovalRequest};
pub use audit::AuditEvent;
pub use inference::{InferenceClient, InferenceConfig};
pub use plan::{AgentPlan, PlanStep, StepRisk};
pub use project::Project;
pub use protocol::{ClientRequest, Envelope, HostEvent, PROTOCOL_MAJOR, PROTOCOL_MINOR};
pub use session::{Message, MessageRole, Session};
pub use store::SessionStore;
pub use task::{StepStatus, Task, TaskStatus, TaskStep};
pub use verification::{CheckResult, EvidenceKind, VerificationCheck, VerificationEvidence, VerificationReport};
pub use workspace::WorkspaceStore;
pub use tools::{Approval, ToolAction, ToolExecutor, ToolOutput};

//! Shared application domain, durable local sessions, and model API adapter.
mod agent;
mod approval;
mod audit;
mod inference;
mod plan;
mod project;
mod protocol;
mod session;
mod store;
mod task;
mod telemetry;
mod tools;
mod verification;
mod workspace;

pub use agent::{run_agent_turn, AgentHost};
pub use approval::{ApprovalDecision, ApprovalRequest};
pub use audit::AuditEvent;
pub use inference::{CompletionSummary, InferenceClient, InferenceConfig, StreamEvent, StreamUsage};
pub use plan::{AgentPlan, PlanStep, StepRisk};
pub use project::Project;
pub use protocol::{
    ClientRequest, DeviceInfo, Envelope, FileDiff, HealthResponse, HostEvent, ModelInfo,
    PairingCompleteRequest, PairingCompleteResponse, PairingStartResponse, PendingApproval,
    RuntimeConfigView, ServerEvent, PROTOCOL_MAJOR, PROTOCOL_MINOR,
};
pub use session::{AgentMode, Message, MessageMeta, MessagePart, MessageRole, Session, ToolCallStatus};
pub use store::SessionStore;
pub use task::{StepStatus, Task, TaskStatus, TaskStep};
pub use telemetry::{TelemetryCollector, TelemetrySnapshot};
pub use tools::{tool_schemas, unified_diff, Approval, ToolAction, ToolExecutor, ToolOutput};
pub use verification::{CheckResult, EvidenceKind, VerificationCheck, VerificationEvidence, VerificationReport};
pub use workspace::WorkspaceStore;

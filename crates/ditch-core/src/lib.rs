//! Shared application domain, durable local sessions, and model API adapter.
mod agent;
mod approval;
mod audit;
mod inference;
mod model_catalog;
mod native_engine;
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
mod workspace_config;

pub use agent::{run_agent_turn, AgentHost};
pub use approval::{ApprovalDecision, ApprovalRequest};
pub use audit::AuditEvent;
pub use inference::{
    CompletionSummary, InferenceClient, InferenceConfig, StreamEvent, StreamUsage,
    BUILTIN_ENGINE_URI, MAX_CONTEXT_LIMIT, MIN_CONTEXT_LIMIT,
};
pub use model_catalog::{
    probe_gguf_file, scan_models_dir, scan_models_dir_with_opts, DiscoveredModel,
};
pub use native_engine::{
    NativeCapabilities, NativeEngine, NativeHwDetails, NativeMemoryStats, NativeModelProbe,
    NativeTelemetry,
};
pub use plan::{AgentPlan, PlanStep, StepRisk};
pub use project::Project;
pub use protocol::{
    ClientRequest, DeviceInfo, Envelope, FileDiff, HealthResponse, HostEvent, ModelInfo,
    PairingCompleteRequest, PairingCompleteResponse, PairingStartResponse, PendingApproval,
    RuntimeConfigView, ServerEvent, PROTOCOL_MAJOR, PROTOCOL_MINOR,
};
pub use session::{
    AgentMode, ContextTelemetry, Message, MessageMeta, MessagePart, MessageRole, Session,
    ToolCallStatus,
};
pub use store::SessionStore;
pub use task::{StepStatus, Task, TaskStatus, TaskStep};
pub use telemetry::{TelemetryCollector, TelemetrySnapshot};
pub use tools::{tool_schemas, unified_diff, Approval, ToolAction, ToolExecutor, ToolOutput};
pub use verification::{
    CheckResult, EvidenceKind, VerificationCheck, VerificationEvidence, VerificationReport,
};
pub use workspace::WorkspaceStore;
pub use workspace_config::{
    discover_skills, git_diff_path, git_info, git_init, load_agents_md, load_workspace_config,
    workspace_status, write_agents_md, GitChange, GitInfo, McpServerConfig, McpServerStatus,
    ProjectEntry, ProviderEntry, SkillInfo, WorkspaceConfig, WorkspaceStatus,
};

use crate::{AgentMode, MessageMeta, MessagePart, TelemetrySnapshot, ToolCallStatus};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PROTOCOL_MAJOR: u16 = 1;
pub const PROTOCOL_MINOR: u16 = 1;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Envelope<T> {
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub request_id: Uuid,
    pub payload: T,
}

impl<T> Envelope<T> {
    pub fn new(payload: T) -> Self {
        Self {
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            request_id: Uuid::new_v4(),
            payload,
        }
    }

    pub fn ensure_compatible(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.protocol_major == PROTOCOL_MAJOR,
            "incompatible protocol major version"
        );
        anyhow::ensure!(
            self.protocol_minor <= PROTOCOL_MINOR,
            "peer protocol minor version is newer than this client"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ClientRequest {
    Ping,
    ListSessions,
    GetSession {
        session_id: Uuid,
    },
    CreateTask {
        session_id: Uuid,
        title: String,
        description: String,
    },
    CancelTask {
        task_id: Uuid,
    },
    DecideApproval {
        approval_id: Uuid,
        approved: bool,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum HostEvent {
    Pong,
    TaskUpdated {
        task_id: Uuid,
        status: String,
    },
    ApprovalRequested {
        approval_id: Uuid,
        task_id: Uuid,
        summary: String,
    },
    Diagnostic {
        level: String,
        message: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub owned_by: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub unified: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PendingApproval {
    pub id: Uuid,
    pub session_id: Uuid,
    pub tool_call_id: String,
    pub tool_name: String,
    pub summary: String,
    pub args_json: String,
    pub args_sha256: String,
    #[serde(default)]
    pub diff_preview: Option<String>,
    pub expires_at_unix_ms: u128,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub project_root: String,
    pub active_model: String,
    pub inference_endpoint: String,
    pub auth_required: bool,
    pub uptime_secs: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimeConfigView {
    pub api_base: String,
    pub model: String,
    pub has_api_key: bool,
    pub default_mode: AgentMode,
    pub auto_approve_reads: bool,
    pub theme: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingStartResponse {
    pub code: String,
    pub expires_at_unix_ms: u128,
    pub suggested_url: String,
    #[serde(default)]
    pub host_name: String,
    #[serde(default)]
    pub qr_payload: String,
    #[serde(default)]
    pub qr_terminal: String,
    #[serde(default)]
    pub qr_svg: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingCompleteRequest {
    pub code: String,
    pub device_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingCompleteResponse {
    pub device_id: Uuid,
    pub token: String,
    pub device_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: Uuid,
    pub name: String,
    pub created_at_unix_ms: u128,
    pub last_seen_unix_ms: u128,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerEvent {
    Ready {
        protocol_major: u16,
        protocol_minor: u16,
    },
    SessionUpdated {
        session_id: Uuid,
        title: String,
        agent_mode: AgentMode,
        model: Option<String>,
    },
    SessionDeleted {
        session_id: Uuid,
    },
    MessageDelta {
        session_id: Uuid,
        message_id: Uuid,
        delta: String,
    },
    ReasoningDelta {
        session_id: Uuid,
        message_id: Uuid,
        delta: String,
    },
    ToolUpdated {
        session_id: Uuid,
        message_id: Uuid,
        tool_call_id: String,
        name: String,
        args_json: String,
        status: ToolCallStatus,
        output: Option<String>,
        diff: Option<String>,
        duration_ms: Option<u64>,
    },
    MessageCompleted {
        session_id: Uuid,
        message_id: Uuid,
        parts: Vec<MessagePart>,
        meta: MessageMeta,
    },
    ApprovalRequested {
        approval: PendingApproval,
    },
    ApprovalResolved {
        approval_id: Uuid,
        session_id: Uuid,
        approved: bool,
    },
    TelemetryTick {
        snapshot: TelemetrySnapshot,
    },
    Error {
        session_id: Option<Uuid>,
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_round_trips_and_checks_version() {
        let envelope = Envelope::new(ClientRequest::Ping);
        let encoded = serde_json::to_string(&envelope).unwrap();
        let decoded: Envelope<ClientRequest> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, envelope);
        decoded.ensure_compatible().unwrap();
    }

    #[test]
    fn rejects_unknown_major_version() {
        let envelope = Envelope {
            protocol_major: PROTOCOL_MAJOR + 1,
            protocol_minor: 0,
            request_id: Uuid::new_v4(),
            payload: ClientRequest::Ping,
        };
        assert!(envelope.ensure_compatible().is_err());
    }
}

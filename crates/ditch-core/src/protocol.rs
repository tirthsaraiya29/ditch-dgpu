use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Wire-level envelope shared by desktop, TUI, Android and the host.
/// Transport, authentication and cryptographic framing are deliberately separate.
pub const PROTOCOL_MAJOR: u16 = 1;
pub const PROTOCOL_MINOR: u16 = 0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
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
            "unsupported protocol major version: {}",
            self.protocol_major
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
    GetSession { session_id: Uuid },
    CreateTask { session_id: Uuid, title: String, description: String },
    CancelTask { task_id: Uuid },
    DecideApproval { approval_id: Uuid, approved: bool },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum HostEvent {
    Pong,
    TaskUpdated { task_id: Uuid, status: String },
    ApprovalRequested { approval_id: Uuid, task_id: Uuid, summary: String },
    Diagnostic { level: String, message: String },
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

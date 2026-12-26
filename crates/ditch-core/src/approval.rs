use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// An explicit, auditable decision gate for a proposed side effect.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub id: Uuid,
    pub task_id: Uuid,
    pub tool_name: String,
    pub summary: String,
    pub requested_at_unix_ms: u128,
    pub decision: ApprovalDecision,
    pub decided_at_unix_ms: Option<u128>,
    pub decided_by: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Pending,
    Approved,
    Denied,
    Expired,
    Revoked,
}

impl ApprovalRequest {
    pub fn new(task_id: Uuid, tool_name: impl Into<String>, summary: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            task_id,
            tool_name: tool_name.into(),
            summary: summary.into(),
            requested_at_unix_ms: now_ms(),
            decision: ApprovalDecision::Pending,
            decided_at_unix_ms: None,
            decided_by: None,
        }
    }

    pub fn decide(
        &mut self,
        decision: ApprovalDecision,
        actor: impl Into<String>,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(
                decision,
                ApprovalDecision::Approved | ApprovalDecision::Denied | ApprovalDecision::Revoked
            ),
            "approval decision must be approved, denied, or revoked"
        );
        anyhow::ensure!(
            self.decision == ApprovalDecision::Pending,
            "approval request is already resolved"
        );
        self.decision = decision;
        self.decided_at_unix_ms = Some(now_ms());
        self.decided_by = Some(actor.into());
        Ok(())
    }

    pub fn permits_execution(&self) -> bool {
        self.decision == ApprovalDecision::Approved
    }
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_is_single_use_and_auditable() {
        let mut request =
            ApprovalRequest::new(Uuid::new_v4(), "filesystem.write", "Create src/lib.rs");
        assert!(!request.permits_execution());
        request
            .decide(ApprovalDecision::Approved, "local-user")
            .unwrap();
        assert!(request.permits_execution());
        assert_eq!(request.decided_by.as_deref(), Some("local-user"));
        assert!(request
            .decide(ApprovalDecision::Denied, "local-user")
            .is_err());
    }

    #[test]
    fn pending_cannot_be_used_as_a_decision() {
        let mut request = ApprovalRequest::new(Uuid::new_v4(), "shell.execute", "Run tests");
        assert!(request
            .decide(ApprovalDecision::Pending, "local-user")
            .is_err());
    }
}

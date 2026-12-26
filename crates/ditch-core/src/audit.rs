use serde::{Deserialize, Serialize};
use uuid::Uuid;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditEvent {
    pub id: Uuid,
    pub timestamp_unix_ms: u128,
    pub actor: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub detail: String,
}
impl AuditEvent {
    pub fn new(
        actor: impl Into<String>,
        action: impl Into<String>,
        entity_type: impl Into<String>,
        entity_id: Option<Uuid>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            timestamp_unix_ms: now_ms(),
            actor: actor.into(),
            action: action.into(),
            entity_type: entity_type.into(),
            entity_id,
            detail: detail.into(),
        }
    }
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.actor.trim().is_empty(),
            "audit actor must not be empty"
        );
        anyhow::ensure!(
            !self.action.trim().is_empty(),
            "audit action must not be empty"
        );
        anyhow::ensure!(
            !self.entity_type.trim().is_empty(),
            "audit entity type must not be empty"
        );
        anyhow::ensure!(
            self.detail.len() <= 16 * 1024,
            "audit detail exceeds 16 KiB"
        );
        Ok(())
    }
}
fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

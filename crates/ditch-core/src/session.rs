use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole { System, User, Assistant }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    pub id: Uuid,
    pub role: MessageRole,
    pub content: String,
    pub created_at_unix_ms: u128,
}

impl Message {
    pub fn new(role: MessageRole, content: impl Into<String>) -> Self {
        Self { id: Uuid::new_v4(), role, content: content.into(), created_at_unix_ms: now_ms() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Session {
    pub id: Uuid,
    pub title: String,
    pub created_at_unix_ms: u128,
    pub updated_at_unix_ms: u128,
    pub messages: Vec<Message>,
}

impl Session {
    pub fn new(title: impl Into<String>) -> Self {
        let now = now_ms();
        Self { id: Uuid::new_v4(), title: title.into(), created_at_unix_ms: now, updated_at_unix_ms: now, messages: Vec::new() }
    }
    pub fn push(&mut self, message: Message) {
        if self.title == "New session" && message.role == MessageRole::User {
            self.title = message.content.chars().take(48).collect();
        }
        self.messages.push(message);
        self.updated_at_unix_ms = now_ms();
    }

    pub fn rename(&mut self, title: impl Into<String>) -> anyhow::Result<()> {
        let title = title.into();
        let title = title.trim();
        anyhow::ensure!(!title.is_empty(), "session title must not be empty");
        anyhow::ensure!(title.chars().count() <= 120, "session title must not exceed 120 characters");
        self.title = title.to_owned();
        self.updated_at_unix_ms = now_ms();
        Ok(())
    }
}
fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_uses_first_user_prompt() {
        let mut session = Session::new("New session");
        session.push(Message::new(MessageRole::User, "Explain local inference"));
        assert_eq!(session.title, "Explain local inference");
    }
    #[test]
    fn message_round_trips_json() {
        let message = Message::new(MessageRole::Assistant, "Hello");
        assert_eq!(serde_json::from_str::<Message>(&serde_json::to_string(&message).unwrap()).unwrap(), message);
    }
}

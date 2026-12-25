use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    #[default]
    Build,
    Plan,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolCallStatus {
    Pending,
    AwaitingApproval,
    Running,
    Succeeded,
    Denied,
    Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MessagePart {
    Text { text: String },
    Reasoning { text: String },
    ToolCall {
        id: String,
        name: String,
        args_json: String,
        status: ToolCallStatus,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        diff: Option<String>,
        #[serde(default)]
        duration_ms: Option<u64>,
    },
    Error { message: String },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MessageMeta {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub prompt_tokens: Option<u64>,
    #[serde(default)]
    pub completion_tokens: Option<u64>,
    #[serde(default)]
    pub tokens_per_sec: Option<f32>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub id: Uuid,
    pub role: MessageRole,
    pub content: String,
    pub created_at_unix_ms: u128,
    #[serde(default)]
    pub parts: Vec<MessagePart>,
    #[serde(default)]
    pub meta: MessageMeta,
    #[serde(default)]
    pub tool_call_id: Option<String>,
}

impl Message {
    pub fn new(role: MessageRole, content: impl Into<String>) -> Self {
        let content = content.into();
        let parts = if content.is_empty() {
            Vec::new()
        } else {
            vec![MessagePart::Text { text: content.clone() }]
        };
        Self {
            id: Uuid::new_v4(),
            role,
            content,
            created_at_unix_ms: now_ms(),
            parts,
            meta: MessageMeta::default(),
            tool_call_id: None,
        }
    }

    pub fn assistant_with_parts(parts: Vec<MessagePart>, meta: MessageMeta) -> Self {
        let content = parts
            .iter()
            .filter_map(|p| match p {
                MessagePart::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        Self {
            id: Uuid::new_v4(),
            role: MessageRole::Assistant,
            content,
            created_at_unix_ms: now_ms(),
            parts,
            meta,
            tool_call_id: None,
        }
    }

    pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        let content = content.into();
        Self {
            id: Uuid::new_v4(),
            role: MessageRole::Tool,
            content: content.clone(),
            created_at_unix_ms: now_ms(),
            parts: vec![MessagePart::Text { text: content }],
            meta: MessageMeta::default(),
            tool_call_id: Some(tool_call_id.into()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub id: Uuid,
    pub title: String,
    pub created_at_unix_ms: u128,
    pub updated_at_unix_ms: u128,
    pub messages: Vec<Message>,
    #[serde(default)]
    pub project_path: Option<String>,
    #[serde(default)]
    pub agent_mode: AgentMode,
    #[serde(default)]
    pub model: Option<String>,
}

impl Session {
    pub fn new(title: impl Into<String>) -> Self {
        let now = now_ms();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            created_at_unix_ms: now,
            updated_at_unix_ms: now,
            messages: Vec::new(),
            project_path: None,
            agent_mode: AgentMode::Build,
            model: None,
        }
    }

    pub fn push(&mut self, message: Message) {
        if self.title == "New session" && message.role == MessageRole::User {
            self.title = message.content.lines().next().unwrap_or("").chars().take(60).collect();
            if self.title.trim().is_empty() {
                self.title = "New session".into();
            }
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

pub(crate) fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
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
    fn legacy_message_json_deserializes_with_defaults() {
        let legacy = r#"{"id":"00000000-0000-0000-0000-000000000001","role":"user","content":"Hi","created_at_unix_ms":1}"#;
        let msg: Message = serde_json::from_str(legacy).unwrap();
        assert_eq!(msg.content, "Hi");
        assert!(msg.parts.is_empty());
    }
}

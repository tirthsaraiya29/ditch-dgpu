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
    Text {
        text: String,
    },
    Reasoning {
        text: String,
    },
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
    Error {
        message: String,
    },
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
    pub reasoning_tokens: Option<u64>,
    #[serde(default)]
    pub cache_read_tokens: Option<u64>,
    #[serde(default)]
    pub cache_write_tokens: Option<u64>,
    #[serde(default)]
    pub cost_usd: Option<f64>,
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
            vec![MessagePart::Text {
                text: content.clone(),
            }]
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
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub compacted_count: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ContextTelemetry {
    pub session_id: Uuid,
    pub model: String,
    pub context_limit: u64,
    pub usage_percent: f32,
    pub message_count: usize,
    pub assistant_messages: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub total_cost_usd: f64,
    pub breakdown_assistant_tokens: u64,
    pub breakdown_tool_tokens: u64,
    pub breakdown_other_tokens: u64,
    pub created_at_unix_ms: u128,
    pub updated_at_unix_ms: u128,
    pub compacted_count: usize,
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
            reasoning_effort: None,
            compacted_count: 0,
        }
    }

    pub fn push(&mut self, message: Message) {
        if self.title == "New session" && message.role == MessageRole::User {
            self.title = message
                .content
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(60)
                .collect();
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
        anyhow::ensure!(
            title.chars().count() <= 120,
            "session title must not exceed 120 characters"
        );
        self.title = title.to_owned();
        self.updated_at_unix_ms = now_ms();
        Ok(())
    }

    pub fn compact(&mut self) -> usize {
        if self.messages.len() <= 2 {
            return 0;
        }
        let preserved_system = if self.messages.first().map(|m| m.role) == Some(MessageRole::System)
        {
            Some(self.messages.remove(0))
        } else {
            None
        };
        if self.messages.len() <= 2 {
            if let Some(sys) = preserved_system {
                self.messages.insert(0, sys);
            }
            return 0;
        }
        let keep_tail = 2.min(self.messages.len());
        let mut split = self.messages.len() - keep_tail;
        // Keep tool results paired with their preceding assistant tool-call message.
        while split > 0 && self.messages[split].role == MessageRole::Tool {
            split -= 1;
        }
        if split == 0 {
            if let Some(sys) = preserved_system {
                self.messages.insert(0, sys);
            }
            return 0;
        }
        let dropped = self.messages.drain(..split).collect::<Vec<_>>();
        let removed_count = dropped.len();
        let mut lines = Vec::new();
        for m in &dropped {
            let role = match m.role {
                MessageRole::System => "system",
                MessageRole::User => "user",
                MessageRole::Assistant => "assistant",
                MessageRole::Tool => "tool",
            };
            let snippet: String = m.content.trim().chars().take(240).collect();
            if !snippet.is_empty() {
                lines.push(format!("- [{role}] {snippet}"));
            }
        }
        let summary_text = if lines.is_empty() {
            format!("[Context checkpoint] Summarized {removed_count} earlier message(s).")
        } else {
            format!(
                "[Context checkpoint - {removed_count} earlier message(s) compacted]\n{}",
                lines.join("\n")
            )
        };
        let mut checkpoint = Message::new(MessageRole::System, summary_text);
        checkpoint.meta.completion_tokens = Some(estimate_tokens(&checkpoint.content));
        if let Some(sys) = preserved_system {
            self.messages.insert(0, checkpoint);
            self.messages.insert(0, sys);
        } else {
            self.messages.insert(0, checkpoint);
        }
        self.compacted_count += 1;
        self.updated_at_unix_ms = now_ms();
        removed_count
    }

    pub fn telemetry(&self, default_model: &str, context_limit: u64) -> ContextTelemetry {
        let mut input_tokens = 0u64;
        let mut latest_prompt_tokens = 0u64;
        let mut output_tokens = 0u64;
        let mut reasoning_tokens = 0u64;
        let mut cache_read_tokens = 0u64;
        let mut cache_write_tokens = 0u64;
        let mut total_cost_usd = 0.0f64;
        let mut assistant_messages = 0usize;
        let mut breakdown_assistant_tokens = 0u64;
        let mut breakdown_tool_tokens = 0u64;
        let mut breakdown_other_tokens = 0u64;

        for m in &self.messages {
            let est = estimate_tokens(&m.content);
            input_tokens += m.meta.prompt_tokens.unwrap_or(0);
            if m.role == MessageRole::Assistant {
                if let Some(pt) = m.meta.prompt_tokens {
                    latest_prompt_tokens = pt;
                }
            }
            output_tokens += m.meta.completion_tokens.unwrap_or(0);
            reasoning_tokens += m.meta.reasoning_tokens.unwrap_or(0);
            cache_read_tokens += m.meta.cache_read_tokens.unwrap_or(0);
            cache_write_tokens += m.meta.cache_write_tokens.unwrap_or(0);
            total_cost_usd += m.meta.cost_usd.unwrap_or(0.0);

            match m.role {
                MessageRole::Assistant => {
                    assistant_messages += 1;
                    let mut tool_chars = 0usize;
                    let mut reasoning_chars = 0usize;
                    for p in &m.parts {
                        match p {
                            MessagePart::ToolCall {
                                args_json, output, ..
                            } => {
                                tool_chars +=
                                    args_json.len() + output.as_ref().map(|s| s.len()).unwrap_or(0);
                            }
                            MessagePart::Reasoning { text } => {
                                reasoning_chars += text.len();
                            }
                            _ => {}
                        }
                    }
                    if m.meta.reasoning_tokens.is_none() && reasoning_chars > 0 {
                        reasoning_tokens += (reasoning_chars as u64).div_ceil(4);
                    }
                    breakdown_assistant_tokens += m.meta.completion_tokens.unwrap_or(est);
                    breakdown_tool_tokens += (tool_chars as u64).div_ceil(4);
                }
                MessageRole::Tool => {
                    breakdown_tool_tokens += est;
                }
                MessageRole::User | MessageRole::System => {
                    breakdown_other_tokens += est;
                }
            }
        }

        let estimated_total =
            breakdown_assistant_tokens + breakdown_tool_tokens + breakdown_other_tokens;
        let effective_used = if latest_prompt_tokens > 0 {
            let last_completion = self
                .messages
                .iter()
                .rev()
                .find(|m| m.role == MessageRole::Assistant)
                .and_then(|m| m.meta.completion_tokens)
                .unwrap_or(0);
            latest_prompt_tokens.saturating_add(last_completion)
        } else {
            estimated_total
        };
        let limit = context_limit.max(1);
        let usage_percent = ((effective_used as f32 / limit as f32) * 100.0).min(100.0);

        ContextTelemetry {
            session_id: self.id,
            model: self
                .model
                .clone()
                .unwrap_or_else(|| default_model.to_owned()),
            context_limit: limit,
            usage_percent,
            message_count: self.messages.len(),
            assistant_messages,
            input_tokens: if input_tokens > 0 {
                input_tokens
            } else {
                breakdown_other_tokens + breakdown_tool_tokens
            },
            output_tokens: if output_tokens > 0 {
                output_tokens
            } else {
                breakdown_assistant_tokens
            },
            reasoning_tokens,
            cache_read_tokens,
            cache_write_tokens,
            total_cost_usd,
            breakdown_assistant_tokens,
            breakdown_tool_tokens,
            breakdown_other_tokens,
            created_at_unix_ms: self.created_at_unix_ms,
            updated_at_unix_ms: self.updated_at_unix_ms,
            compacted_count: self.compacted_count,
        }
    }
}

fn estimate_tokens(text: &str) -> u64 {
    (text.len() as u64).div_ceil(4)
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

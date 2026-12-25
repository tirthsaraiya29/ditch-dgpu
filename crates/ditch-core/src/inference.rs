use crate::{Message, MessageRole, ModelInfo};
use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub struct InferenceConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub request_timeout: Duration,
}

impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            base_url: std::env::var("DITCH_API_BASE")
                .unwrap_or_else(|_| "http://127.0.0.1:8080/v1".into()),
            model: std::env::var("DITCH_MODEL").unwrap_or_else(|_| "local-model".into()),
            api_key: std::env::var("DITCH_API_KEY").ok(),
            request_timeout: Duration::from_secs(180),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ToolCallResult {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Clone, Debug, Default)]
pub struct StreamUsage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
}

#[derive(Clone, Debug)]
pub enum StreamEvent {
    TextDelta(String),
    ReasoningDelta(String),
    Usage(StreamUsage),
}

#[derive(Clone, Debug)]
pub struct CompletionSummary {
    pub text: String,
    pub reasoning: String,
    pub tool_calls: Vec<ToolCallResult>,
    pub usage: StreamUsage,
    pub duration_ms: u64,
    pub tokens_per_sec: Option<f32>,
}

#[derive(Clone)]
pub struct InferenceClient {
    http: Client,
    config: InferenceConfig,
}

impl InferenceClient {
    pub fn new(config: InferenceConfig) -> Result<Self> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(config.request_timeout)
            .build()?;
        Ok(Self { http, config })
    }

    pub fn config(&self) -> &InferenceConfig {
        &self.config
    }

    pub fn configured_endpoint(&self) -> &str {
        &self.config.base_url
    }

    pub async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        let endpoint = format!("{}/models", self.config.base_url.trim_end_matches('/'));
        let mut req = self.http.get(&endpoint).timeout(Duration::from_secs(5));
        if let Some(key) = &self.config.api_key {
            req = req.bearer_auth(key);
        }
        let resp = req.send().await.context("connecting to inference /models")?;
        let status = resp.status();
        let body = resp.text().await.context("reading /models response")?;
        if !status.is_success() {
            bail!("inference /models returned {status}: {}", body.chars().take(512).collect::<String>());
        }
        let decoded: ModelsResponse =
            serde_json::from_str(&body).context("decoding /models response")?;
        Ok(decoded
            .data
            .into_iter()
            .map(|m| ModelInfo { id: m.id, owned_by: m.owned_by })
            .collect())
    }

    pub async fn complete(&self, history: &[Message]) -> Result<String> {
        let summary = self
            .stream_complete(history, None, &[], CancellationToken::new(), |_| {})
            .await?;
        if summary.text.trim().is_empty() {
            bail!("inference endpoint returned an empty assistant message");
        }
        Ok(summary.text)
    }

    pub async fn stream_complete(
        &self,
        history: &[Message],
        model_override: Option<&str>,
        tools: &[serde_json::Value],
        cancel: CancellationToken,
        mut on_event: impl FnMut(StreamEvent),
    ) -> Result<CompletionSummary> {
        let endpoint = format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        );
        let model = model_override
            .filter(|m| !m.trim().is_empty())
            .unwrap_or(&self.config.model)
            .to_owned();

        let messages = build_api_messages(history);
        let body = ChatRequest {
            model,
            messages,
            stream: true,
            tools: if tools.is_empty() { None } else { Some(tools) },
        };

        let mut req = self.http.post(&endpoint).json(&body);
        if let Some(key) = &self.config.api_key {
            req = req.bearer_auth(key);
        }

        let started = Instant::now();
        let resp = tokio::select! {
            _ = cancel.cancelled() => bail!("generation cancelled"),
            res = req.send() => res.context("connecting to configured inference endpoint")?,
        };

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            bail!(
                "inference endpoint returned {status}: {}",
                err_body.chars().take(1024).collect::<String>()
            );
        }

        let mut stream = resp.bytes_stream();
        let mut buffer = String::new();
        let mut text = String::new();
        let mut reasoning = String::new();
        let mut tool_acc: BTreeMap<usize, ToolCallResult> = BTreeMap::new();
        let mut usage = StreamUsage::default();

        loop {
            let chunk = tokio::select! {
                _ = cancel.cancelled() => bail!("generation cancelled"),
                next = stream.next() => match next {
                    Some(Ok(bytes)) => bytes,
                    Some(Err(err)) => return Err(err).context("reading SSE stream chunk"),
                    None => break,
                }
            };
            buffer.push_str(&String::from_utf8_lossy(&chunk));

            while let Some(pos) = buffer.find('\n') {
                let line = buffer[..pos].trim_end_matches('\r').to_owned();
                buffer.drain(..=pos);
                if parse_sse_line(&line, &mut text, &mut reasoning, &mut tool_acc, &mut usage, &mut on_event)? {
                    return Ok(finish(text, reasoning, tool_acc, usage, started));
                }
            }
        }

        if !buffer.trim().is_empty() {
            let _ = parse_sse_line(
                buffer.trim(),
                &mut text,
                &mut reasoning,
                &mut tool_acc,
                &mut usage,
                &mut on_event,
            )?;
        }

        Ok(finish(text, reasoning, tool_acc, usage, started))
    }
}

fn finish(
    text: String,
    reasoning: String,
    tool_acc: BTreeMap<usize, ToolCallResult>,
    usage: StreamUsage,
    started: Instant,
) -> CompletionSummary {
    let duration_ms = started.elapsed().as_millis() as u64;
    let tokens_per_sec = usage.completion_tokens.and_then(|tok| {
        if duration_ms > 0 {
            Some(tok as f32 / (duration_ms as f32 / 1000.0))
        } else {
            None
        }
    });
    CompletionSummary {
        text,
        reasoning,
        tool_calls: tool_acc.into_values().collect(),
        usage,
        duration_ms,
        tokens_per_sec,
    }
}

fn parse_sse_line(
    line: &str,
    text: &mut String,
    reasoning: &mut String,
    tool_acc: &mut BTreeMap<usize, ToolCallResult>,
    usage: &mut StreamUsage,
    on_event: &mut impl FnMut(StreamEvent),
) -> Result<bool> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with(':') {
        return Ok(false);
    }
    let Some(data) = trimmed.strip_prefix("data:") else {
        return Ok(false);
    };
    let payload = data.trim();
    if payload == "[DONE]" {
        return Ok(true);
    }
    let chunk: StreamChunk =
        serde_json::from_str(payload).with_context(|| format!("invalid SSE JSON chunk: {payload}"))?;

    if let Some(u) = chunk.usage {
        if u.prompt_tokens.is_some() {
            usage.prompt_tokens = u.prompt_tokens;
        }
        if u.completion_tokens.is_some() {
            usage.completion_tokens = u.completion_tokens;
        }
        on_event(StreamEvent::Usage(usage.clone()));
    }

    for choice in chunk.choices {
        if let Some(r) = choice.delta.reasoning_content {
            if !r.is_empty() {
                reasoning.push_str(&r);
                on_event(StreamEvent::ReasoningDelta(r));
            }
        }
        if let Some(c) = choice.delta.content {
            if !c.is_empty() {
                text.push_str(&c);
                on_event(StreamEvent::TextDelta(c));
            }
        }
        if let Some(tcs) = choice.delta.tool_calls {
            for tc in tcs {
                let entry = tool_acc.entry(tc.index).or_insert_with(|| ToolCallResult {
                    id: String::new(),
                    name: String::new(),
                    arguments: String::new(),
                });
                if let Some(id) = tc.id {
                    entry.id.push_str(&id);
                }
                if let Some(func) = tc.function {
                    if let Some(name) = func.name {
                        entry.name.push_str(&name);
                    }
                    if let Some(args) = func.arguments {
                        entry.arguments.push_str(&args);
                    }
                }
            }
        }
    }
    Ok(false)
}

fn build_api_messages(history: &[Message]) -> Vec<ApiMessage> {
    let mut out = Vec::with_capacity(history.len());
    for m in history {
        match m.role {
            MessageRole::System => out.push(ApiMessage {
                role: "system",
                content: Some(m.content.clone()),
                tool_calls: None,
                tool_call_id: None,
            }),
            MessageRole::User => out.push(ApiMessage {
                role: "user",
                content: Some(m.content.clone()),
                tool_calls: None,
                tool_call_id: None,
            }),
            MessageRole::Tool => out.push(ApiMessage {
                role: "tool",
                content: Some(m.content.clone()),
                tool_calls: None,
                tool_call_id: m.tool_call_id.clone(),
            }),
            MessageRole::Assistant => {
                let tcs: Vec<ApiToolCall> = m
                    .parts
                    .iter()
                    .filter_map(|p| match p {
                        crate::MessagePart::ToolCall { id, name, args_json, .. } => {
                            Some(ApiToolCall {
                                id: id.clone(),
                                kind: "function",
                                function: ApiToolFunction {
                                    name: name.clone(),
                                    arguments: args_json.clone(),
                                },
                            })
                        }
                        _ => None,
                    })
                    .collect();
                out.push(ApiMessage {
                    role: "assistant",
                    content: if m.content.is_empty() && !tcs.is_empty() {
                        None
                    } else {
                        Some(m.content.clone())
                    },
                    tool_calls: if tcs.is_empty() { None } else { Some(tcs) },
                    tool_call_id: None,
                });
            }
        }
    }
    out
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: String,
    messages: Vec<ApiMessage>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<&'a [serde_json::Value]>,
}

#[derive(Serialize)]
struct ApiMessage {
    role: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<ApiToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
}

#[derive(Serialize)]
struct ApiToolCall {
    id: String,
    #[serde(rename = "type")]
    kind: &'static str,
    function: ApiToolFunction,
}

#[derive(Serialize)]
struct ApiToolFunction {
    name: String,
    arguments: String,
}

#[derive(Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
    #[serde(default)]
    usage: Option<ApiUsage>,
}

#[derive(Deserialize)]
struct StreamChoice {
    #[serde(default)]
    delta: StreamDelta,
}

#[derive(Default, Deserialize)]
struct StreamDelta {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    reasoning_content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<StreamToolCall>>,
}

#[derive(Deserialize)]
struct StreamToolCall {
    #[serde(default)]
    index: usize,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<StreamToolFn>,
}

#[derive(Deserialize)]
struct StreamToolFn {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

#[derive(Deserialize)]
struct ApiUsage {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct ModelsResponse {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
    #[serde(default)]
    owned_by: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_inference_endpoint_is_loopback() {
        let endpoint = InferenceConfig::default().base_url;
        assert!(
            endpoint.starts_with("http://127.0.0.1:")
                || endpoint.starts_with("http://localhost:")
                || endpoint.starts_with("https://")
        );
    }

    #[test]
    fn parses_sse_text_reasoning_and_tool_deltas() {
        let mut text = String::new();
        let mut reasoning = String::new();
        let mut tools = BTreeMap::new();
        let mut usage = StreamUsage::default();
        let mut seen = Vec::new();

        let lines = [
            r#"data: {"choices":[{"delta":{"reasoning_content":"Think"}}]}"#,
            r#"data: {"choices":[{"delta":{"content":"Hi "}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"read_file","arguments":"{\"path\":"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"README.md\"}"}}]}}]}"#,
            r#"data: {"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":5}}"#,
            "data: [DONE]",
        ];

        let mut done = false;
        for line in lines {
            done = parse_sse_line(line, &mut text, &mut reasoning, &mut tools, &mut usage, &mut |ev| {
                seen.push(ev);
            })
            .unwrap();
        }
        assert!(done);
        assert_eq!(reasoning, "Think");
        assert_eq!(text, "Hi ");
        assert_eq!(tools[&0].name, "read_file");
        assert_eq!(tools[&0].arguments, r#"{"path":"README.md"}"#);
        assert_eq!(usage.completion_tokens, Some(5));
        assert_eq!(seen.len(), 3);
    }
}

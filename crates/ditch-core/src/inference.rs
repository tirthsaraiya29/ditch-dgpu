use crate::{Message, MessageRole, ModelInfo};
use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct InferenceConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub request_timeout: Duration,
    pub dory_loops: Option<u8>,
    pub power_mode: Option<String>,
    pub backend: Option<String>,
    pub memory_reserve_mb: Option<u64>,
    pub models_dir: Option<String>,
    pub selected_model_path: Option<String>,
    pub kv_quant: Option<String>,
    pub ssd_offload: Option<bool>,
}

pub const BUILTIN_ENGINE_URI: &str = "ditch-engine://local";

impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            base_url: BUILTIN_ENGINE_URI.into(),
            model: std::env::var("DITCH_MODEL").unwrap_or_else(|_| "ditch-local".into()),
            api_key: None,
            request_timeout: Duration::from_secs(180),
            dory_loops: Some(1),
            power_mode: Some("balanced".into()),
            backend: Some("auto".into()),
            memory_reserve_mb: Some(512),
            models_dir: None,
            selected_model_path: None,
            kv_quant: None,
            ssd_offload: Some(false),
        }
    }
}

impl InferenceConfig {
    pub fn validate(&self) -> Result<()> {
        if self.base_url.trim() != BUILTIN_ENGINE_URI {
            bail!(
                "external inference APIs are disabled; only '{BUILTIN_ENGINE_URI}' is allowed (got '{}')",
                self.base_url
            );
        }
        if let Some(loops) = self.dory_loops {
            if !(1..=4).contains(&loops) {
                bail!("dory_loops must be between 1 and 4, got {loops}");
            }
        }
        if let Some(ref mode) = self.power_mode {
            let normalized = mode.trim().to_ascii_lowercase();
            if !matches!(
                normalized.as_str(),
                "performance" | "balanced" | "battery" | "quiet"
            ) {
                bail!(
                    "unknown power_mode '{mode}': expected performance, balanced, battery, or quiet"
                );
            }
        }
        if let Some(ref backend) = self.backend {
            let normalized = backend.trim().to_ascii_lowercase();
            if matches!(normalized.as_str(), "cuda" | "cublas" | "tensorrt") {
                bail!("unsupported backend '{backend}': Ditch dGPU does not allow CUDA backends");
            }
            if !matches!(normalized.as_str(), "auto" | "cpu" | "vulkan" | "mlx" | "npu") {
                bail!(
                    "unknown backend '{backend}': expected auto, cpu, vulkan, mlx, or npu"
                );
            }
        }
        if let Some(ref kv_quant) = self.kv_quant {
            let normalized = kv_quant.trim().to_ascii_lowercase();
            if !matches!(normalized.as_str(), "f32" | "f16" | "q8_0") {
                bail!("unknown kv_quant '{kv_quant}': expected f32, f16, or q8_0");
            }
        }
        Ok(())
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
        config.validate()?;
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
        if self.config.base_url.trim() == BUILTIN_ENGINE_URI {
            return Ok(vec![ModelInfo {
                id: self.config.model.clone(),
                owned_by: Some("ditch-engine".into()),
            }]);
        }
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
        let model = model_override
            .filter(|m| !m.trim().is_empty())
            .unwrap_or(&self.config.model)
            .to_owned();

        if self.config.base_url.trim() == BUILTIN_ENGINE_URI {
            if cancel.is_cancelled() {
                bail!("generation cancelled");
            }
            self.config.validate()?;
            let dory_loops = self.config.dory_loops.unwrap_or(1);
            let power_mode = self.config.power_mode.as_deref().unwrap_or("balanced");
            let backend = self.config.backend.as_deref().unwrap_or("auto");
            let memory_reserve_mb = self.config.memory_reserve_mb.unwrap_or(512);
            let ssd_offload = self.config.ssd_offload.unwrap_or(false);
            let kv_quant = self.config.kv_quant.as_deref().unwrap_or("f32");
            let Some(ref selected) = self.config.selected_model_path else {
                bail!(
                    "No local GGUF model selected. Use /models-dir to choose a folder and /models to select a model."
                );
            };
            let engine = crate::NativeEngine::new_with_options(
                dory_loops,
                power_mode,
                backend,
                Some(memory_reserve_mb),
                ssd_offload,
            )
            .context("initializing built-in ditch-engine")?;
            engine
                .load_model(selected, 2048, kv_quant)
                .with_context(|| format!("loading checkpoint '{selected}'"))?;

            let prompt = history
                .iter()
                .map(|m| format!("{:?}: {}", m.role, m.content))
                .collect::<Vec<_>>()
                .join("\n");
            let started = Instant::now();
            let mut text = String::new();
            let stats = engine.generate(&prompt, 256, dory_loops, &mut |piece| {
                text.push_str(piece);
                on_event(StreamEvent::TextDelta(piece.to_owned()));
            })?;
            let duration_ms = started.elapsed().as_millis() as u64;
            let tps = if stats.duration_ns > 0 && stats.completion_tokens > 0 {
                Some(stats.completion_tokens as f32 / (stats.duration_ns as f32 / 1e9))
            } else {
                None
            };
            let usage = StreamUsage {
                prompt_tokens: Some(stats.prompt_tokens as u64),
                completion_tokens: Some(stats.completion_tokens as u64),
            };
            on_event(StreamEvent::Usage(usage.clone()));
            return Ok(CompletionSummary {
                text,
                reasoning: String::new(),
                tool_calls: Vec::new(),
                usage,
                duration_ms,
                tokens_per_sec: tps,
            });
        }

        let endpoint = format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        );

        let messages = build_api_messages(history);
        let body = ChatRequest {
            model,
            messages,
            stream: true,
            tools: if tools.is_empty() { None } else { Some(tools) },
            dory_loops: self.config.dory_loops,
            power_mode: self.config.power_mode.as_deref(),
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
    #[serde(skip_serializing_if = "Option::is_none")]
    dory_loops: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    power_mode: Option<&'a str>,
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
    fn default_inference_endpoint_is_builtin_engine_only() {
        let cfg = InferenceConfig::default();
        assert_eq!(cfg.base_url, BUILTIN_ENGINE_URI);
        assert!(cfg.validate().is_ok());

        for blocked in [
            "http://127.0.0.1:8080/v1",
            "http://127.0.0.1:9999/v1",
            "https://blocked-vendor.invalid/v1",
            "https://remote-api.invalid/v1",
        ] {
            let bad = InferenceConfig {
                base_url: blocked.into(),
                ..cfg.clone()
            };
            assert!(bad.validate().is_err(), "external endpoint {blocked} must be rejected");
        }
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

    #[test]
    fn config_validate_checks_dory_loops_power_mode_and_non_cuda_backends() {
        let base = InferenceConfig::default();
        assert!(base.validate().is_ok());

        for loops in [1, 2, 3, 4] {
            let cfg = InferenceConfig {
                dory_loops: Some(loops),
                ..base.clone()
            };
            assert!(cfg.validate().is_ok(), "dory_loops={loops} should be valid");
        }
        for loops in [0, 5, 255] {
            let cfg = InferenceConfig {
                dory_loops: Some(loops),
                ..base.clone()
            };
            assert!(cfg.validate().is_err(), "dory_loops={loops} should fail");
        }

        for mode in ["performance", "balanced", "battery", "quiet", "Balanced"] {
            let cfg = InferenceConfig {
                power_mode: Some(mode.into()),
                ..base.clone()
            };
            assert!(cfg.validate().is_ok(), "power_mode={mode} should be valid");
        }
        for mode in ["", "turbo", "eco"] {
            let cfg = InferenceConfig {
                power_mode: Some(mode.into()),
                ..base.clone()
            };
            assert!(cfg.validate().is_err(), "power_mode={mode} should fail");
        }

        for backend in ["auto", "cpu", "vulkan", "mlx", "npu", "Vulkan"] {
            let cfg = InferenceConfig {
                backend: Some(backend.into()),
                ..base.clone()
            };
            assert!(cfg.validate().is_ok(), "backend={backend} should be valid");
        }
        for forbidden in ["cuda", "CUDA", "cublas", "tensorrt"] {
            let cfg = InferenceConfig {
                backend: Some(forbidden.into()),
                ..base.clone()
            };
            let err = cfg.validate().unwrap_err().to_string();
            assert!(err.contains("CUDA"), "expected CUDA rejection for {forbidden}, got: {err}");
        }
        assert!(InferenceConfig {
            backend: Some("rocm".into()),
            ..base.clone()
        }
        .validate()
        .is_err());
        assert!(InferenceConfig {
            memory_reserve_mb: Some(512),
            ..base
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn config_serde_defaults_missing_optional_fields() {
        let cfg: InferenceConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.dory_loops, Some(1));
        assert_eq!(cfg.power_mode.as_deref(), Some("balanced"));
        assert_eq!(cfg.backend.as_deref(), Some("auto"));
        assert_eq!(cfg.memory_reserve_mb, Some(512));
        assert!(cfg.validate().is_ok());
    }

    #[tokio::test]
    async fn builtin_engine_list_models_runs_in_process() {
        let client = InferenceClient::new(InferenceConfig::default()).unwrap();
        let models = client.list_models().await.unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, client.config().model);
        assert_eq!(models[0].owned_by.as_deref(), Some("ditch-engine"));
    }

    #[tokio::test]
    async fn builtin_engine_stream_complete_reports_missing_model_and_honors_cancel() {
        let client = InferenceClient::new(InferenceConfig::default()).unwrap();
        let err = client
            .stream_complete(&[], None, &[], CancellationToken::new(), |_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("GGUF model"), "unexpected error: {err}");
        assert!(!err.contains("scheme"), "should not fail with reqwest scheme error: {err}");

        let cancel = CancellationToken::new();
        cancel.cancel();
        let cancelled = client
            .stream_complete(&[], None, &[], cancel, |_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(cancelled.contains("cancelled"), "unexpected error: {cancelled}");
    }

    #[test]
    fn inference_client_new_rejects_invalid_config() {
        let cfg = InferenceConfig {
            backend: Some("cuda".into()),
            ..InferenceConfig::default()
        };
        assert!(InferenceClient::new(cfg).is_err());
    }

    #[test]
    fn chat_request_serializes_engine_fields_only_when_set() {
        let plain = ChatRequest {
            model: "local-model".into(),
            messages: vec![],
            stream: true,
            tools: None,
            dory_loops: None,
            power_mode: None,
        };
        let plain_json = serde_json::to_value(&plain).unwrap();
        assert!(plain_json.get("dory_loops").is_none());
        assert!(plain_json.get("power_mode").is_none());
        assert!(plain_json.get("tools").is_none());

        let with_opts = ChatRequest {
            model: "local-model".into(),
            messages: vec![],
            stream: true,
            tools: None,
            dory_loops: Some(2),
            power_mode: Some("balanced"),
        };
        let opts_json = serde_json::to_value(&with_opts).unwrap();
        assert_eq!(opts_json["dory_loops"], 2);
        assert_eq!(opts_json["power_mode"], "balanced");
    }

    #[test]
    fn sse_parser_handles_edge_cases() {
        let mut text = String::new();
        let mut reasoning = String::new();
        let mut tools = BTreeMap::new();
        let mut usage = StreamUsage::default();
        let mut events = Vec::new();

        for line in ["", "   ", ": keepalive", "event: ping"] {
            let done = parse_sse_line(
                line,
                &mut text,
                &mut reasoning,
                &mut tools,
                &mut usage,
                &mut |ev| events.push(ev),
            )
            .unwrap();
            assert!(!done);
        }
        assert!(events.is_empty());

        let invalid = parse_sse_line(
            "data: {not-json",
            &mut text,
            &mut reasoning,
            &mut tools,
            &mut usage,
            &mut |ev| events.push(ev),
        );
        assert!(invalid.is_err());

        let lines = [
            r#"data: {"choices":[{"delta":{"reasoning_content":"R1"}}]}"#,
            r#"data: {"choices":[{"delta":{"content":"A"}}]}"#,
            r#"data: {"choices":[{"delta":{"reasoning_content":"R2"}}]}"#,
            r#"data: {"choices":[{"delta":{"content":"B"}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":1,"id":"c2","function":{"name":"grep","arguments":"{\"q\":"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"ls","arguments":"{}"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":1,"function":{"arguments":"\"ok\"}"}}]}}]}"#,
            r#"data: {"usage":{"prompt_tokens":12,"completion_tokens":34}}"#,
            "data: [DONE]",
        ];
        let mut done = false;
        for line in lines {
            done = parse_sse_line(
                line,
                &mut text,
                &mut reasoning,
                &mut tools,
                &mut usage,
                &mut |ev| events.push(ev),
            )
            .unwrap();
        }
        assert!(done);
        assert_eq!(reasoning, "R1R2");
        assert_eq!(text, "AB");
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[&0].id, "c1");
        assert_eq!(tools[&0].name, "ls");
        assert_eq!(tools[&0].arguments, "{}");
        assert_eq!(tools[&1].id, "c2");
        assert_eq!(tools[&1].name, "grep");
        assert_eq!(tools[&1].arguments, r#"{"q":"ok"}"#);
        assert_eq!(usage.prompt_tokens, Some(12));
        assert_eq!(usage.completion_tokens, Some(34));
        assert!(matches!(events.last(), Some(StreamEvent::Usage(_))));
    }

    #[test]
    fn build_api_messages_maps_roles_and_empty_assistant_with_tools() {
        let sys = Message::new(MessageRole::System, "system prompt");
        let user = Message::new(MessageRole::User, "hi");
        let mut tool = Message::new(MessageRole::Tool, "result");
        tool.tool_call_id = Some("call-1".into());
        let mut assistant_tools = Message::new(MessageRole::Assistant, "");
        assistant_tools.parts = vec![crate::MessagePart::ToolCall {
            id: "call-1".into(),
            name: "read_file".into(),
            args_json: r#"{"path":"a.rs"}"#.into(),
            status: crate::ToolCallStatus::Succeeded,
            output: None,
            diff: None,
            duration_ms: None,
        }];
        let assistant_text = Message::new(MessageRole::Assistant, "done");

        let api = build_api_messages(&[sys, user, assistant_tools, tool, assistant_text]);
        assert_eq!(api.len(), 5);
        assert_eq!(api[0].role, "system");
        assert_eq!(api[0].content.as_deref(), Some("system prompt"));
        assert_eq!(api[1].role, "user");
        assert_eq!(api[1].content.as_deref(), Some("hi"));
        assert_eq!(api[2].role, "assistant");
        assert!(api[2].content.is_none());
        let tcs = api[2].tool_calls.as_ref().unwrap();
        assert_eq!(tcs.len(), 1);
        assert_eq!(tcs[0].id, "call-1");
        assert_eq!(tcs[0].kind, "function");
        assert_eq!(tcs[0].function.name, "read_file");
        assert_eq!(tcs[0].function.arguments, r#"{"path":"a.rs"}"#);
        assert_eq!(api[3].role, "tool");
        assert_eq!(api[3].tool_call_id.as_deref(), Some("call-1"));
        assert_eq!(api[4].role, "assistant");
        assert_eq!(api[4].content.as_deref(), Some("done"));
        assert!(api[4].tool_calls.is_none());
    }
}

use crate::native_engine::{NativeGenParams, NativeGenStats};
use crate::{Message, MessageRole, ModelInfo, NativeEngine};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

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
    pub context_limit: Option<u64>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

pub const BUILTIN_ENGINE_URI: &str = "ditch-engine://local";
pub const MIN_CONTEXT_LIMIT: u64 = 1024;
pub const MAX_CONTEXT_LIMIT: u64 = 32_768;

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
            context_limit: Some(4096),
            max_tokens: Some(512),
            temperature: Some(0.0),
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
            if !matches!(
                normalized.as_str(),
                "auto" | "cpu" | "vulkan" | "mlx" | "npu"
            ) {
                bail!("unknown backend '{backend}': expected auto, cpu, vulkan, mlx, or npu");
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

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChatTemplateKind {
    ChatMl,
    Llama3,
    Gemma,
    Plain,
}

#[derive(Clone)]
pub struct InferenceClient {
    config: InferenceConfig,
    engine: Arc<Mutex<Option<Arc<NativeEngine>>>>,
    template_cache: Arc<Mutex<Option<(String, ChatTemplateKind)>>>,
}

impl InferenceClient {
    pub fn new(config: InferenceConfig) -> Result<Self> {
        Self::new_with_engine(config, None)
    }

    pub fn new_with_engine(
        config: InferenceConfig,
        engine: Option<Arc<NativeEngine>>,
    ) -> Result<Self> {
        config.validate()?;
        Ok(Self {
            config,
            engine: Arc::new(Mutex::new(engine)),
            template_cache: Arc::new(Mutex::new(None)),
        })
    }

    fn resolve_template(&self, model_path: &str) -> ChatTemplateKind {
        if let Ok(guard) = self.template_cache.lock() {
            if let Some((cached_path, kind)) = guard.as_ref() {
                if cached_path == model_path {
                    return *kind;
                }
            }
        }
        let kind = match crate::model_catalog::read_chat_template_hint(Path::new(model_path)) {
            Some((arch, tmpl)) => detect_chat_template(&tmpl, &arch, &self.config.model),
            None => detect_chat_template("", "", &self.config.model),
        };
        if let Ok(mut guard) = self.template_cache.lock() {
            *guard = Some((model_path.to_owned(), kind));
        }
        kind
    }

    pub fn config(&self) -> &InferenceConfig {
        &self.config
    }

    pub fn configured_endpoint(&self) -> &str {
        &self.config.base_url
    }

    pub async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![ModelInfo {
            id: self.config.model.clone(),
            owned_by: Some("ditch-engine".into()),
        }])
    }

    pub async fn complete(&self, history: &[Message]) -> Result<String> {
        let summary = self
            .stream_complete(history, None, &[], CancellationToken::new(), |_| {})
            .await?;
        if summary.text.trim().is_empty() {
            bail!("inference engine returned an empty assistant message");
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
        let _model = model_override
            .filter(|m| !m.trim().is_empty())
            .unwrap_or(&self.config.model);

        if cancel.is_cancelled() {
            bail!("generation cancelled");
        }
        self.config.validate()?;

        let dory_loops = self.config.dory_loops.unwrap_or(1);
        let power_mode = self
            .config
            .power_mode
            .as_deref()
            .unwrap_or("balanced")
            .to_owned();
        let backend = self.config.backend.as_deref().unwrap_or("auto").to_owned();
        let memory_reserve_mb = self.config.memory_reserve_mb.unwrap_or(512);
        let ssd_offload = self.config.ssd_offload.unwrap_or(false);
        let kv_quant = self.config.kv_quant.as_deref().unwrap_or("f32").to_owned();
        let Some(selected) = self.config.selected_model_path.clone() else {
            bail!(
                "No local GGUF model selected. Use /models-dir to choose a folder and /models to select a model."
            );
        };

        let engine = {
            let mut guard = self
                .engine
                .lock()
                .map_err(|_| anyhow::anyhow!("engine cache lock poisoned"))?;
            if let Some(existing) = guard.as_ref() {
                Arc::clone(existing)
            } else {
                let created = Arc::new(
                    NativeEngine::new_with_options(
                        dory_loops,
                        &power_mode,
                        &backend,
                        Some(memory_reserve_mb),
                        ssd_offload,
                    )
                    .context("initializing built-in ditch-engine")?,
                );
                *guard = Some(Arc::clone(&created));
                created
            }
        };

        let max_context = self
            .config
            .context_limit
            .unwrap_or(4096)
            .clamp(MIN_CONTEXT_LIMIT, MAX_CONTEXT_LIMIT) as u32;
        let max_tokens = self.config.max_tokens.unwrap_or(512).clamp(1, max_context);
        let temperature = self.config.temperature.unwrap_or(0.0).max(0.0);
        let template = self.resolve_template(&selected);
        let prompt = format_prompt_with_template(history, tools, template);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let cancel_worker = cancel.clone();
        let started = Instant::now();

        let worker = tokio::task::spawn_blocking(move || -> Result<NativeGenStats> {
            let status = engine.model_status().ok();
            let already_loaded = status
                .as_ref()
                .map(|s| s.loaded && s.model_path == selected)
                .unwrap_or(false);
            if !already_loaded {
                engine
                    .load_model(&selected, max_context, &kv_quant)
                    .with_context(|| format!("loading checkpoint '{selected}'"))?;
            }
            let effective_ctx = engine
                .model_status()
                .ok()
                .map(|s| s.context_limit)
                .filter(|&c| c > 0)
                .unwrap_or(max_context);
            let effective_max_tokens = max_tokens.min(effective_ctx.saturating_sub(1).max(1));
            let params = NativeGenParams {
                temperature,
                ..Default::default()
            };
            let session_id = Uuid::new_v4().as_u128() as u64;
            engine.generate_with_cancel(
                session_id,
                &prompt,
                effective_max_tokens,
                dory_loops,
                Some(&params),
                &cancel_worker,
                &mut |piece| {
                    let _ = tx.send(piece.to_owned());
                },
            )
        });

        let mut raw_output = String::new();
        let mut streamed_text_len = 0usize;
        let mut streamed_reasoning_len = 0usize;
        while let Some(piece) = rx.recv().await {
            raw_output.push_str(&piece);
            let (visible, reasoning) = split_streaming_think(&raw_output);
            if reasoning.len() > streamed_reasoning_len {
                let delta = reasoning[streamed_reasoning_len..].to_owned();
                streamed_reasoning_len = reasoning.len();
                on_event(StreamEvent::ReasoningDelta(delta));
            }
            if visible.len() > streamed_text_len {
                let delta = visible[streamed_text_len..].to_owned();
                streamed_text_len = visible.len();
                on_event(StreamEvent::TextDelta(delta));
            }
        }

        let stats = worker.await.context("inference worker task failed")??;
        let (text, reasoning, tool_calls) = parse_structured_output(&raw_output);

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

        Ok(CompletionSummary {
            text,
            reasoning,
            tool_calls,
            usage,
            duration_ms,
            tokens_per_sec: tps,
        })
    }
}

fn build_tool_instructions(tools: &[serde_json::Value]) -> Option<String> {
    if tools.is_empty() {
        return None;
    }
    let mut out = String::from(
        "Available tools (invoke using <tool_call>{\"name\":\"...\",\"arguments\":{...}}</tool_call>):\n",
    );
    for t in tools {
        if let Some(f) = t.get("function") {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let desc = f.get("description").and_then(|v| v.as_str()).unwrap_or("");
            let params = f
                .get("parameters")
                .map(|v| v.to_string())
                .unwrap_or_default();
            out.push_str(&format!("- {name}: {desc} schema={params}\n"));
        }
    }
    Some(out)
}

fn detect_chat_template(raw_template: &str, arch: &str, model_name: &str) -> ChatTemplateKind {
    if raw_template.contains("<|start_header_id|>")
        || raw_template.contains("<|begin_of_text|>")
        || raw_template.contains("<|eot_id|>")
    {
        return ChatTemplateKind::Llama3;
    }
    if raw_template.contains("<start_of_turn>") || raw_template.contains("<end_of_turn>") {
        return ChatTemplateKind::Gemma;
    }
    if raw_template.contains("<|im_start|>") || raw_template.contains("<|im_end|>") {
        return ChatTemplateKind::ChatMl;
    }
    let a = arch.to_ascii_lowercase();
    let m = model_name.to_ascii_lowercase();
    if a.contains("gemma") || m.contains("gemma") {
        ChatTemplateKind::Gemma
    } else if a.contains("qwen")
        || m.contains("qwen")
        || a.contains("chatml")
        || m.contains("chatml")
        || m.contains("hermes")
        || m.contains("deepseek")
    {
        ChatTemplateKind::ChatMl
    } else if a.contains("llama") || m.contains("llama-3") || m.contains("llama3") {
        ChatTemplateKind::Llama3
    } else {
        // Fallback when neither tokenizer.chat_template nor a known model family is detected.
        ChatTemplateKind::Plain
    }
}

fn format_prompt_with_template(
    history: &[Message],
    tools: &[serde_json::Value],
    template: ChatTemplateKind,
) -> String {
    let tool_block = build_tool_instructions(tools);
    match template {
        ChatTemplateKind::ChatMl => {
            let mut out = String::new();
            if let Some(tb) = tool_block {
                out.push_str("<|im_start|>system\n");
                out.push_str(&tb);
                out.push_str("<|im_end|>\n");
            }
            for m in history {
                let role = match m.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                    MessageRole::Tool => "tool",
                };
                out.push_str(&format!("<|im_start|>{role}\n{}<|im_end|>\n", m.content));
            }
            out.push_str("<|im_start|>assistant\n");
            out
        }
        ChatTemplateKind::Llama3 => {
            let mut out = String::from("<|begin_of_text|>");
            if let Some(tb) = tool_block {
                out.push_str("<|start_header_id|>system<|end_header_id|>\n\n");
                out.push_str(&tb);
                out.push_str("<|eot_id|>");
            }
            for m in history {
                let role = match m.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                    MessageRole::Tool => "ipython",
                };
                out.push_str(&format!(
                    "<|start_header_id|>{role}<|end_header_id|>\n\n{}<|eot_id|>",
                    m.content
                ));
            }
            out.push_str("<|start_header_id|>assistant<|end_header_id|>\n\n");
            out
        }
        ChatTemplateKind::Gemma => {
            let mut out = String::new();
            if let Some(tb) = tool_block {
                out.push_str("<start_of_turn>user\n");
                out.push_str(&tb);
                out.push_str("<end_of_turn>\n");
            }
            for m in history {
                let role = match m.role {
                    MessageRole::Assistant => "model",
                    MessageRole::System | MessageRole::User | MessageRole::Tool => "user",
                };
                out.push_str(&format!(
                    "<start_of_turn>{role}\n{}<end_of_turn>\n",
                    m.content
                ));
            }
            out.push_str("<start_of_turn>model\n");
            out
        }
        ChatTemplateKind::Plain => {
            let mut out = String::new();
            if let Some(tb) = tool_block {
                out.push_str("System: ");
                out.push_str(&tb);
                out.push('\n');
            }
            for m in history {
                let label = match m.role {
                    MessageRole::System => "System",
                    MessageRole::User => "User",
                    MessageRole::Assistant => "Assistant",
                    MessageRole::Tool => "Tool",
                };
                out.push_str(&format!("{label}: {}\n", m.content));
            }
            out.push_str("Assistant:");
            out
        }
    }
}

const STREAM_TAGS: &[&str] = &["<think>", "</think>", "<tool_call>", "</tool_call>"];

fn holdback_partial_tag(s: &str) -> &str {
    let max_tag_len = STREAM_TAGS.iter().map(|t| t.len()).max().unwrap_or(0);
    let tail_start = s.len().saturating_sub(max_tag_len);
    let mut start = tail_start;
    while start < s.len() && !s.is_char_boundary(start) {
        start += 1;
    }
    let tail = &s[start..];
    if let Some(lt_rel) = tail.rfind('<') {
        let candidate = &tail[lt_rel..];
        if STREAM_TAGS
            .iter()
            .any(|tag| tag.starts_with(candidate) && candidate.len() < tag.len())
        {
            return &s[..start + lt_rel];
        }
    }
    s
}

fn split_streaming_think(raw: &str) -> (String, String) {
    let mut visible = String::new();
    let mut reasoning = String::new();
    let mut rest = raw;
    loop {
        if let Some(start) = rest.find("<think>") {
            let before = &rest[..start];
            visible.push_str(strip_tool_call_tail(before));
            let after_open = &rest[start + "<think>".len()..];
            if let Some(end) = after_open.find("</think>") {
                reasoning.push_str(&after_open[..end]);
                rest = &after_open[end + "</think>".len()..];
            } else {
                reasoning.push_str(holdback_partial_tag(after_open));
                break;
            }
        } else {
            visible.push_str(holdback_partial_tag(strip_tool_call_tail(rest)));
            break;
        }
    }
    (visible, reasoning)
}

fn strip_tool_call_tail(s: &str) -> &str {
    s.find("<tool_call>").map_or(s, |idx| &s[..idx])
}

pub fn parse_structured_output(raw: &str) -> (String, String, Vec<ToolCallResult>) {
    let mut reasoning = String::new();
    let mut without_think = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find("<think>") {
        without_think.push_str(&rest[..start]);
        let after_open = &rest[start + "<think>".len()..];
        if let Some(end) = after_open.find("</think>") {
            if !reasoning.is_empty() {
                reasoning.push('\n');
            }
            reasoning.push_str(after_open[..end].trim());
            rest = &after_open[end + "</think>".len()..];
        } else {
            if !reasoning.is_empty() {
                reasoning.push('\n');
            }
            reasoning.push_str(after_open.trim());
            rest = "";
            break;
        }
    }
    without_think.push_str(rest);

    let mut tool_calls = Vec::new();
    let mut text = String::new();
    let mut scan = without_think.as_str();
    while let Some(start) = scan.find("<tool_call>") {
        text.push_str(&scan[..start]);
        let after_open = &scan[start + "<tool_call>".len()..];
        if let Some(end) = after_open.find("</tool_call>") {
            let payload = after_open[..end].trim();
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(payload) {
                if let Some(name) = val.get("name").and_then(|v| v.as_str()) {
                    let args = match val.get("arguments") {
                        Some(serde_json::Value::String(s)) => s.clone(),
                        Some(other) => other.to_string(),
                        None => "{}".into(),
                    };
                    let id = val
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                        .unwrap_or_else(|| Uuid::new_v4().to_string());
                    tool_calls.push(ToolCallResult {
                        id,
                        name: name.to_owned(),
                        arguments: args,
                    });
                }
            }
            scan = &after_open[end + "</tool_call>".len()..];
        } else {
            text.push_str(&scan[start..]);
            scan = "";
            break;
        }
    }
    text.push_str(scan);

    (
        text.trim().to_owned(),
        reasoning.trim().to_owned(),
        tool_calls,
    )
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
            assert!(
                bad.validate().is_err(),
                "external endpoint {blocked} must be rejected"
            );
        }
    }

    #[test]
    fn parses_think_and_tool_call_blocks() {
        let raw = r#"<think>Inspect Cargo.toml first.</think>Checking now.<tool_call>{"name":"read_file","arguments":{"path":"Cargo.toml"}}</tool_call>"#;
        let (text, reasoning, tools) = parse_structured_output(raw);
        assert_eq!(reasoning, "Inspect Cargo.toml first.");
        assert_eq!(text, "Checking now.");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "read_file");
        assert_eq!(tools[0].arguments, r#"{"path":"Cargo.toml"}"#);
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
            assert!(
                err.contains("CUDA"),
                "expected CUDA rejection for {forbidden}, got: {err}"
            );
        }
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

        let cancel = CancellationToken::new();
        cancel.cancel();
        let cancelled = client
            .stream_complete(&[], None, &[], cancel, |_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(
            cancelled.contains("cancelled"),
            "unexpected error: {cancelled}"
        );
    }

    #[test]
    fn inference_client_new_rejects_invalid_config() {
        let cfg = InferenceConfig {
            backend: Some("cuda".into()),
            ..InferenceConfig::default()
        };
        assert!(InferenceClient::new(cfg).is_err());
    }
}

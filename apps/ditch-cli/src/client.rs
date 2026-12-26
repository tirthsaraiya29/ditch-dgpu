use anyhow::{Context, Result};
use ditch_core::{
    AgentMode, ContextTelemetry, DiscoveredModel, HealthResponse, Message, ModelInfo,
    PairingStartResponse, RuntimeConfigView, ServerEvent, Session, WorkspaceStatus,
};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

#[derive(Clone)]
pub struct DaemonClient {
    http: Client,
    pub base_url: String,
    is_loopback: bool,
    bearer_token: Option<String>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ModelListEntry {
    Discovered(DiscoveredModel),
    Endpoint(ModelInfo),
}

impl ModelListEntry {
    pub fn display_name(&self) -> &str {
        match self {
            Self::Discovered(m) => &m.name,
            Self::Endpoint(m) => &m.id,
        }
    }

    pub fn model_path(&self) -> Option<&str> {
        match self {
            Self::Discovered(m) => Some(&m.path),
            Self::Endpoint(_) => None,
        }
    }

    pub fn meta_summary(&self) -> String {
        match self {
            Self::Discovered(m) => {
                let gib = m.file_size_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                let size = if gib >= 1.0 {
                    format!("{gib:.1} GB")
                } else {
                    format!("{:.0} MB", m.file_size_bytes as f64 / (1024.0 * 1024.0))
                };
                let fit = match m.residency_policy.as_str() {
                    "full_ram" => "RAM",
                    "hybrid_kv_budget" => "KV budget",
                    _ => "SSD stream",
                };
                let shard = if m.shard_count > 1 {
                    if m.shard_incomplete {
                        format!(" · {} shards (incomplete)", m.shard_count)
                    } else {
                        format!(" · {} shards", m.shard_count)
                    }
                } else {
                    String::new()
                };
                let support = if m.engine_supported {
                    " · ready"
                } else {
                    " · unsupported"
                };
                format!(
                    "{} · {} · {size} · {fit}{shard}{support}",
                    m.architecture, m.quant_summary
                )
            }
            Self::Endpoint(m) => m.owned_by.clone().unwrap_or_default(),
        }
    }

    pub fn matches(&self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        match self {
            Self::Discovered(m) => {
                m.name.to_lowercase().contains(query_lower)
                    || m.relative_path.to_lowercase().contains(query_lower)
                    || m.architecture.to_lowercase().contains(query_lower)
                    || m.family.to_lowercase().contains(query_lower)
            }
            Self::Endpoint(m) => m.id.to_lowercase().contains(query_lower),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ModelsPayload {
    pub active_model: String,
    pub endpoint: String,
    #[serde(default)]
    pub models_dir: Option<String>,
    pub models: Vec<ModelListEntry>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ModelsDirPayload {
    pub models_dir: Option<String>,
    #[serde(default)]
    pub models: Vec<DiscoveredModel>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SelectModelPayload {
    pub active_model: String,
    #[serde(default)]
    pub model_loaded: bool,
    #[serde(default)]
    pub load_error: Option<String>,
}

fn validate_base_url(raw: &str) -> Result<(String, bool)> {
    let trimmed = raw.trim().trim_end_matches('/');
    let parsed =
        reqwest::Url::parse(trimmed).with_context(|| format!("invalid daemon URL: {trimmed}"))?;
    let is_loopback = parsed.host_str().is_some_and(is_loopback_host);
    match parsed.scheme() {
        "https" => Ok((trimmed.to_owned(), is_loopback)),
        "http" if is_loopback => Ok((trimmed.to_owned(), true)),
        "http" => {
            anyhow::bail!("refusing insecure http:// connection to non-loopback host; use https://")
        }
        scheme => anyhow::bail!("unsupported daemon URL scheme: {scheme}"),
    }
}

fn is_loopback_host(host: &str) -> bool {
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    bare.eq_ignore_ascii_case("localhost")
        || bare
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

impl DaemonClient {
    pub fn new(base_url: impl Into<String>) -> Result<Self> {
        let token = std::env::var("DITCH_TOKEN")
            .or_else(|_| std::env::var("DITCH_AUTH_TOKEN"))
            .ok()
            .filter(|s| !s.trim().is_empty());
        Self::with_token(base_url, token)
    }

    pub fn with_token(base_url: impl Into<String>, bearer_token: Option<String>) -> Result<Self> {
        let raw = base_url.into();
        let (base_url, is_loopback) = validate_base_url(&raw)?;
        let bearer_token = bearer_token
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty());
        let mut default_headers = reqwest::header::HeaderMap::new();
        default_headers.insert(
            reqwest::header::HeaderName::from_static("x-ditch-client"),
            reqwest::header::HeaderValue::from_static("ditch-cli"),
        );
        if let Some(ref token) = bearer_token {
            let val = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}"))
                .context("invalid bearer token header value")?;
            default_headers.insert(reqwest::header::AUTHORIZATION, val);
        }
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(30))
            .default_headers(default_headers)
            .https_only(!is_loopback)
            .build()?;
        Ok(Self {
            http,
            base_url,
            is_loopback,
            bearer_token,
        })
    }

    pub async fn health(&self) -> Result<HealthResponse> {
        Ok(self
            .http
            .get(format!("{}/v1/health", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn list_sessions(&self) -> Result<Vec<Session>> {
        Ok(self
            .http
            .get(format!("{}/v1/sessions", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn create_session(&self, mode: AgentMode) -> Result<Session> {
        Ok(self
            .http
            .post(format!("{}/v1/sessions", self.base_url))
            .json(&serde_json::json!({ "agent_mode": mode }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn get_session(&self, id: Uuid) -> Result<Session> {
        Ok(self
            .http
            .get(format!("{}/v1/sessions/{id}", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn update_session(
        &self,
        id: Uuid,
        mode: Option<AgentMode>,
        model: Option<String>,
        title: Option<String>,
    ) -> Result<Session> {
        let mut body = serde_json::Map::new();
        if let Some(m) = mode {
            body.insert("agent_mode".into(), serde_json::to_value(m)?);
        }
        if let Some(m) = model {
            body.insert("model".into(), serde_json::Value::String(m));
        }
        if let Some(t) = title {
            body.insert("title".into(), serde_json::Value::String(t));
        }
        Ok(self
            .http
            .patch(format!("{}/v1/sessions/{id}", self.base_url))
            .json(&serde_json::Value::Object(body))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn delete_session(&self, id: Uuid) -> Result<()> {
        self.http
            .delete(format!("{}/v1/sessions/{id}", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn send_message(
        &self,
        session_id: Uuid,
        content: String,
        attachments: Vec<String>,
        mode: AgentMode,
    ) -> Result<Message> {
        Ok(self
            .http
            .post(format!(
                "{}/v1/sessions/{session_id}/messages",
                self.base_url
            ))
            .json(&serde_json::json!({
                "content": content,
                "attachments": attachments,
                "agent_mode": mode
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn abort_session(&self, session_id: Uuid) -> Result<()> {
        self.http
            .post(format!("{}/v1/sessions/{session_id}/abort", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn clear_session(&self, session_id: Uuid) -> Result<Session> {
        Ok(self
            .http
            .post(format!("{}/v1/sessions/{session_id}/clear", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn session_context(&self, session_id: Uuid) -> Result<ContextTelemetry> {
        Ok(self
            .http
            .get(format!(
                "{}/v1/sessions/{session_id}/context",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn side_question(&self, session_id: Uuid, question: &str) -> Result<String> {
        let resp: serde_json::Value = self
            .http
            .post(format!("{}/v1/sessions/{session_id}/btw", self.base_url))
            .json(&serde_json::json!({ "question": question }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(resp["answer"].as_str().unwrap_or("").to_owned())
    }

    pub async fn workspace_status(&self) -> Result<WorkspaceStatus> {
        Ok(self
            .http
            .get(format!("{}/v1/workspace/status", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn workspace_reload(&self) -> Result<WorkspaceStatus> {
        Ok(self
            .http
            .post(format!("{}/v1/workspace/reload", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn daemon_reload(&self) -> Result<()> {
        self.http
            .post(format!("{}/v1/daemon/reload", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn git_diff(&self, path: Option<&str>) -> Result<String> {
        let url = match path.filter(|s| !s.trim().is_empty()) {
            Some(p) => format!(
                "{}/v1/git/diff?path={}",
                self.base_url,
                encode_query_component(p)
            ),
            None => format!("{}/v1/git/diff", self.base_url),
        };
        let v: serde_json::Value = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(v["diff"].as_str().unwrap_or("").to_owned())
    }

    pub async fn list_models(&self) -> Result<ModelsPayload> {
        Ok(self
            .http
            .get(format!("{}/v1/models", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn get_models_dir(&self) -> Result<ModelsDirPayload> {
        Ok(self
            .http
            .get(format!("{}/v1/models/dir", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn set_models_dir_with_response(
        &self,
        path: &std::path::Path,
    ) -> Result<ModelsDirPayload> {
        let resp = self
            .http
            .post(format!("{}/v1/models/dir", self.base_url))
            .json(&serde_json::json!({ "path": path.display().to_string() }))
            .send()
            .await?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            anyhow::bail!("{}", body.trim());
        }
        Ok(serde_json::from_str(&body)?)
    }

    pub async fn set_models_dir(&self, path: &std::path::Path) -> Result<()> {
        self.set_models_dir_with_response(path).await?;
        Ok(())
    }

    pub async fn select_model(&self, path: &str) -> Result<SelectModelPayload> {
        let resp = self
            .http
            .post(format!("{}/v1/models/select", self.base_url))
            .json(&serde_json::json!({ "path": path }))
            .send()
            .await?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            anyhow::bail!("{}", body.trim());
        }
        Ok(serde_json::from_str(&body)?)
    }

    pub async fn list_files(&self, query: &str) -> Result<Vec<String>> {
        let url = if query.trim().is_empty() {
            format!("{}/v1/files", self.base_url)
        } else {
            format!(
                "{}/v1/files?q={}",
                self.base_url,
                encode_query_component(query.trim())
            )
        };
        Ok(self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn config(&self) -> Result<RuntimeConfigView> {
        Ok(self
            .http
            .get(format!("{}/v1/config", self.base_url))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn update_config(&self, patch: serde_json::Value) -> Result<RuntimeConfigView> {
        Ok(self
            .http
            .patch(format!("{}/v1/config", self.base_url))
            .json(&patch)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub async fn decide_approval(&self, id: Uuid, approved: bool, digest: &str) -> Result<()> {
        self.http
            .post(format!("{}/v1/approvals/{id}/decide", self.base_url))
            .json(&serde_json::json!({ "approved": approved, "args_sha256": digest }))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn pair_start(&self) -> Result<PairingStartResponse> {
        self.pair_start_with_url(None).await
    }

    pub async fn pair_start_with_url(
        &self,
        public_url: Option<&str>,
    ) -> Result<PairingStartResponse> {
        let endpoint = match public_url {
            Some(url) => format!(
                "{}/v1/pair/start?public_url={}",
                self.base_url,
                encode_query_component(url)
            ),
            None => format!("{}/v1/pair/start", self.base_url),
        };
        Ok(self
            .http
            .post(endpoint)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    pub fn spawn_events(&self, tx: UnboundedSender<ServerEvent>) {
        let url = format!("{}/v1/events", self.base_url);
        let mut default_headers = reqwest::header::HeaderMap::new();
        default_headers.insert(
            reqwest::header::HeaderName::from_static("x-ditch-client"),
            reqwest::header::HeaderValue::from_static("ditch-cli"),
        );
        if let Some(ref token) = self.bearer_token {
            if let Ok(val) = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")) {
                default_headers.insert(reqwest::header::AUTHORIZATION, val);
            }
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .default_headers(default_headers)
            .https_only(!self.is_loopback)
            .build()
            .unwrap_or_default();
        tokio::spawn(async move {
            loop {
                match client.get(&url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        let mut stream = resp.bytes_stream();
                        let mut buf: Vec<u8> = Vec::new();
                        while let Some(Ok(bytes)) = stream.next().await {
                            buf.extend_from_slice(&bytes);
                            while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                                let raw_line: Vec<u8> = buf.drain(..=pos).collect();
                                let trimmed = raw_line
                                    .strip_suffix(b"\n")
                                    .unwrap_or(&raw_line);
                                let trimmed = trimmed
                                    .strip_suffix(b"\r")
                                    .unwrap_or(trimmed);
                                let line = String::from_utf8_lossy(trimmed);
                                if let Some(data) = line.strip_prefix("data:") {
                                    if let Ok(ev) = serde_json::from_str::<ServerEvent>(data.trim())
                                    {
                                        if tx.send(ev).is_err() {
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }
}

pub async fn ensure_daemon(
    base_url: &str,
    models_dir: Option<&std::path::Path>,
) -> Result<Option<std::process::Child>> {
    let client = DaemonClient::new(base_url)?;
    if client.health().await.is_ok() {
        if let Some(dir) = models_dir {
            client.set_models_dir(dir).await?;
        }
        return Ok(None);
    }
    let listen = base_url
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let exe = std::env::current_exe().ok();
    let bin_name = if cfg!(windows) {
        "ditchd.exe"
    } else {
        "ditchd"
    };
    let sibling = exe.and_then(|p| p.parent().map(|d| d.join(bin_name)));
    let bin = sibling
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from(bin_name));
    let mut cmd = std::process::Command::new(&bin);
    cmd.args(["--listen", listen]);
    if let Some(dir) = models_dir {
        cmd.arg("--models-dir").arg(dir);
    }
    let mut child = cmd
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .with_context(|| format!("starting daemon {}", bin.display()))?;

    let stderr_lines = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::new()));
    if let Some(stderr) = child.stderr.take() {
        let buf = std::sync::Arc::clone(&stderr_lines);
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if let Ok(mut q) = buf.lock() {
                    if q.len() >= 20 {
                        q.pop_front();
                    }
                    q.push_back(line);
                }
            }
        });
    }

    let format_stderr = || -> String {
        stderr_lines
            .lock()
            .ok()
            .filter(|q| !q.is_empty())
            .map(|q| {
                let joined = q.iter().cloned().collect::<Vec<_>>().join(" | ");
                format!(" (stderr: {joined})")
            })
            .unwrap_or_default()
    };

    for _ in 0..30 {
        if client.health().await.is_ok() {
            return Ok(Some(child));
        }
        if let Some(status) = child.try_wait()? {
            anyhow::bail!(
                "daemon {} exited early with {status}{}",
                bin.display(),
                format_stderr()
            );
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = child.kill();
    let _ = child.wait();
    anyhow::bail!(
        "daemon {} failed health check at {base_url} after 30 retries{}",
        bin.display(),
        format_stderr()
    )
}

fn encode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::validate_base_url;

    #[test]
    fn allows_https_and_loopback_http_only() {
        assert!(validate_base_url("http://127.0.0.1:4190/").unwrap().1);
        assert!(validate_base_url("http://localhost:4190").unwrap().1);
        assert!(validate_base_url("http://[::1]:4190").unwrap().1);
        assert!(!validate_base_url("https://ditch.example.com").unwrap().1);
        assert!(validate_base_url("http://ditch.example.com").is_err());
        assert!(validate_base_url("ftp://ditch.example.com").is_err());
    }

    #[test]
    fn deserializes_discovered_gguf_models_payload() {
        let raw = r#"{
            "active_model": "ditch-local",
            "endpoint": "ditch-engine://local",
            "models_dir": "/tmp/models",
            "models": [{
                "path": "/tmp/models/a.gguf",
                "relative_path": "a.gguf",
                "name": "Test Model",
                "family": "qwen3",
                "architecture": "qwen35moe",
                "file_size_bytes": 1073741824,
                "context_length": 4096,
                "layer_count": 24,
                "embedding_dim": 2048,
                "head_count": 16,
                "kv_head_count": 2,
                "expert_count": 0,
                "expert_used_count": 0,
                "sliding_window": 0,
                "ssm_state_size": 0,
                "vocab_size": 0,
                "kv_bytes_estimate": 0,
                "recurrent_bytes_estimate": 0,
                "reserve_bytes": 0,
                "residency_policy": "full_ram",
                "fits_in_ram": true,
                "quant_summary": "Q4_K"
            }]
        }"#;
        let payload: super::ModelsPayload = serde_json::from_str(raw).unwrap();
        assert_eq!(payload.models.len(), 1);
        assert_eq!(payload.models[0].display_name(), "Test Model");
        assert_eq!(payload.models[0].model_path(), Some("/tmp/models/a.gguf"));
        assert!(payload.models[0].matches("a.gguf"));
    }
}

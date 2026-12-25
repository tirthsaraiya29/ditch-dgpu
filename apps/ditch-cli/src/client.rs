use anyhow::{Context, Result};
use ditch_core::{
    AgentMode, HealthResponse, Message, ModelInfo, PairingStartResponse, PendingApproval,
    RuntimeConfigView, ServerEvent, Session,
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
}

#[derive(Debug, Deserialize)]
pub struct ModelsPayload {
    pub active_model: String,
    pub endpoint: String,
    pub models: Vec<ModelInfo>,
    #[serde(default)]
    pub error: Option<String>,
}

impl DaemonClient {
    pub fn new(base_url: impl Into<String>) -> Result<Self> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self { http, base_url: base_url.into().trim_end_matches('/').to_owned() })
    }

    pub async fn health(&self) -> Result<HealthResponse> {
        Ok(self.http.get(format!("{}/v1/health", self.base_url)).send().await?.json().await?)
    }

    pub async fn list_sessions(&self) -> Result<Vec<Session>> {
        Ok(self.http.get(format!("{}/v1/sessions", self.base_url)).send().await?.json().await?)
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

    pub async fn update_session(&self, id: Uuid, mode: Option<AgentMode>, model: Option<String>, title: Option<String>) -> Result<Session> {
        let mut body = serde_json::Map::new();
        if let Some(m) = mode { body.insert("agent_mode".into(), serde_json::to_value(m)?); }
        if let Some(m) = model { body.insert("model".into(), serde_json::Value::String(m)); }
        if let Some(t) = title { body.insert("title".into(), serde_json::Value::String(t)); }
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

    pub async fn send_message(&self, session_id: Uuid, content: String, attachments: Vec<String>, mode: AgentMode) -> Result<Message> {
        Ok(self
            .http
            .post(format!("{}/v1/sessions/{session_id}/messages", self.base_url))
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
            .await?;
        Ok(())
    }

    pub async fn list_models(&self) -> Result<ModelsPayload> {
        Ok(self.http.get(format!("{}/v1/models", self.base_url)).send().await?.json().await?)
    }

    pub async fn list_files(&self, query: &str) -> Result<Vec<String>> {
        let url = if query.trim().is_empty() {
            format!("{}/v1/files", self.base_url)
        } else {
            format!("{}/v1/files?q={}", self.base_url, query.trim())
        };
        Ok(self.http.get(url).send().await?.json().await?)
    }

    pub async fn config(&self) -> Result<RuntimeConfigView> {
        Ok(self.http.get(format!("{}/v1/config", self.base_url)).send().await?.json().await?)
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

    pub async fn pending_approvals(&self) -> Result<Vec<PendingApproval>> {
        Ok(self.http.get(format!("{}/v1/approvals", self.base_url)).send().await?.json().await?)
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

    pub async fn pair_start_with_url(&self, public_url: Option<&str>) -> Result<PairingStartResponse> {
        let endpoint = match public_url {
            Some(url) => format!("{}/v1/pair/start?public_url={}", self.base_url, encode_query_component(url)),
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
        let client = Client::builder().connect_timeout(Duration::from_secs(3)).build().unwrap_or_default();
        tokio::spawn(async move {
            loop {
                match client.get(&url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        let mut stream = resp.bytes_stream();
                        let mut buf = String::new();
                        while let Some(Ok(bytes)) = stream.next().await {
                            buf.push_str(&String::from_utf8_lossy(&bytes));
                            while let Some(pos) = buf.find('\n') {
                                let line = buf[..pos].trim_end_matches('\r').to_owned();
                                buf.drain(..=pos);
                                if let Some(data) = line.strip_prefix("data:") {
                                    if let Ok(ev) = serde_json::from_str::<ServerEvent>(data.trim()) {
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

pub async fn ensure_daemon(base_url: &str) -> Result<Option<std::process::Child>> {
    let client = DaemonClient::new(base_url)?;
    if client.health().await.is_ok() {
        return Ok(None);
    }
    let listen = base_url
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let exe = std::env::current_exe().ok();
    let sibling = exe.and_then(|p| p.parent().map(|d| d.join("ditchd")));
    let bin = sibling.filter(|p| p.exists()).unwrap_or_else(|| std::path::PathBuf::from("ditchd"));
    let child = std::process::Command::new(&bin)
        .args(["--listen", listen])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .with_context(|| format!("starting daemon {}", bin.display()))?;

    for _ in 0..30 {
        if client.health().await.is_ok() {
            return Ok(Some(child));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(Some(child))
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

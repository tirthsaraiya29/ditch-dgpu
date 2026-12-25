use crate::auth::AuthStore;
use ditch_core::{
    AgentHost, AgentMode, InferenceClient, InferenceConfig, PendingApproval, ProviderEntry,
    RuntimeConfigView, ServerEvent, SessionStore, TelemetryCollector, ToolExecutor,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
    time::Instant,
};
use tokio::sync::{broadcast, oneshot, Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone)]
pub struct RuntimeConfig {
    pub api_base: String,
    pub model: String,
    pub api_key: Option<String>,
    pub default_mode: AgentMode,
    pub auto_approve_reads: bool,
    pub auto_accept_permissions: bool,
    pub context_limit: u64,
    pub theme: String,
}

impl RuntimeConfig {
    pub fn from_env() -> Self {
        let defaults = InferenceConfig::default();
        Self {
            api_base: defaults.base_url,
            model: defaults.model,
            api_key: defaults.api_key,
            default_mode: AgentMode::Build,
            auto_approve_reads: true,
            auto_accept_permissions: false,
            context_limit: 128_000,
            theme: "dark".into(),
        }
    }

    pub fn inference_config(&self) -> InferenceConfig {
        InferenceConfig {
            base_url: self.api_base.clone(),
            model: self.model.clone(),
            api_key: self.api_key.clone(),
            ..Default::default()
        }
    }

    pub fn view(&self) -> RuntimeConfigView {
        RuntimeConfigView {
            api_base: self.api_base.clone(),
            model: self.model.clone(),
            has_api_key: self.api_key.as_ref().map(|s| !s.is_empty()).unwrap_or(false),
            default_mode: self.default_mode,
            auto_approve_reads: self.auto_approve_reads,
            theme: self.theme.clone(),
        }
    }
}

pub fn default_providers(api_base: &str, model: &str, has_api_key: bool) -> Vec<ProviderEntry> {
    vec![
        ProviderEntry {
            id: "local".into(),
            name: "Local / Active Endpoint".into(),
            api_base: api_base.to_owned(),
            api_key_env: None,
            has_api_key,
            kind: "local".into(),
            enabled: true,
            default_model: Some(model.to_owned()),
            context_limit: Some(128_000),
        },
        ProviderEntry {
            id: "ditch-engine".into(),
            name: "Ditch dGPU Engine (Local)".into(),
            api_base: "http://127.0.0.1:8080/v1".into(),
            api_key_env: None,
            has_api_key: false,
            kind: "local".into(),
            enabled: true,
            default_model: None,
            context_limit: Some(32_768),
        },
        ProviderEntry {
            id: "ollama".into(),
            name: "Ollama (Local)".into(),
            api_base: "http://127.0.0.1:11434/v1".into(),
            api_key_env: None,
            has_api_key: false,
            kind: "local".into(),
            enabled: true,
            default_model: None,
            context_limit: Some(32_768),
        },
        ProviderEntry {
            id: "openai".into(),
            name: "OpenAI".into(),
            api_base: "https://api.openai.com/v1".into(),
            api_key_env: Some("OPENAI_API_KEY".into()),
            has_api_key: std::env::var("OPENAI_API_KEY").ok().map(|s| !s.is_empty()).unwrap_or(false),
            kind: "remote".into(),
            enabled: true,
            default_model: Some("gpt-4o-mini".into()),
            context_limit: Some(128_000),
        },
        ProviderEntry {
            id: "anthropic".into(),
            name: "Anthropic".into(),
            api_base: "https://api.anthropic.com/v1".into(),
            api_key_env: Some("ANTHROPIC_API_KEY".into()),
            has_api_key: std::env::var("ANTHROPIC_API_KEY").ok().map(|s| !s.is_empty()).unwrap_or(false),
            kind: "remote".into(),
            enabled: false,
            default_model: None,
            context_limit: Some(200_000),
        },
        ProviderEntry {
            id: "openrouter".into(),
            name: "OpenRouter".into(),
            api_base: "https://openrouter.ai/api/v1".into(),
            api_key_env: Some("OPENROUTER_API_KEY".into()),
            has_api_key: std::env::var("OPENROUTER_API_KEY").ok().map(|s| !s.is_empty()).unwrap_or(false),
            kind: "remote".into(),
            enabled: false,
            default_model: None,
            context_limit: Some(128_000),
        },
    ]
}

pub struct ApprovalEntry {
    pub info: PendingApproval,
    pub tx: Option<oneshot::Sender<bool>>,
    pub resolved: Option<bool>,
}

#[derive(Clone)]
pub struct AppState {
    pub store: SessionStore,
    pub tools: Arc<RwLock<ToolExecutor>>,
    pub projects: Arc<RwLock<Vec<PathBuf>>>,
    pub providers: Arc<RwLock<Vec<ProviderEntry>>>,
    pub config: Arc<RwLock<RuntimeConfig>>,
    pub auth: Arc<Mutex<AuthStore>>,
    pub telemetry: Arc<Mutex<TelemetryCollector>>,
    pub events: broadcast::Sender<ServerEvent>,
    pub active_runs: Arc<Mutex<HashMap<Uuid, CancellationToken>>>,
    pub approvals: Arc<Mutex<HashMap<Uuid, ApprovalEntry>>>,
    pub listen_addr: String,
    pub started_at: Instant,
}

impl AppState {
    pub fn inference_client(&self, cfg: &RuntimeConfig) -> anyhow::Result<InferenceClient> {
        InferenceClient::new(cfg.inference_config())
    }

    pub async fn active_root(&self) -> PathBuf {
        self.tools.read().await.root().to_path_buf()
    }
}

impl AgentHost for AppState {
    fn emit(&self, event: ServerEvent) {
        let _ = self.events.send(event);
    }

    async fn request_approval(&self, approval: PendingApproval, cancel: CancellationToken) -> bool {
        if self.config.read().await.auto_accept_permissions {
            let _ = self.events.send(ServerEvent::ApprovalResolved {
                approval_id: approval.id,
                session_id: approval.session_id,
                approved: true,
            });
            return true;
        }
        let id = approval.id;
        let session_id = approval.session_id;
        let (tx, rx) = oneshot::channel();
        {
            let mut map = self.approvals.lock().await;
            map.insert(id, ApprovalEntry { info: approval.clone(), tx: Some(tx), resolved: None });
        }
        let _ = self.events.send(ServerEvent::ApprovalRequested { approval });

        let decision = tokio::select! {
            _ = cancel.cancelled() => false,
            _ = tokio::time::sleep(std::time::Duration::from_secs(120)) => false,
            res = rx => res.unwrap_or(false),
        };
        {
            let mut map = self.approvals.lock().await;
            if let Some(entry) = map.get_mut(&id) {
                entry.resolved.get_or_insert(decision);
                entry.tx.take();
            }
        }
        let _ = self.events.send(ServerEvent::ApprovalResolved {
            approval_id: id,
            session_id,
            approved: decision,
        });
        decision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_providers_includes_ditch_engine_loopback() {
        let providers = default_providers("http://127.0.0.1:9999/v1", "test-model", false);
        let engine = providers
            .iter()
            .find(|p| p.id == "ditch-engine")
            .expect("ditch-engine provider should be registered by default");
        assert_eq!(engine.api_base, "http://127.0.0.1:8080/v1");
        assert_eq!(engine.kind, "local");
        assert!(engine.enabled);
        for existing in ["local", "ollama", "openai", "anthropic", "openrouter"] {
            assert!(
                providers.iter().any(|p| p.id == existing),
                "missing existing provider: {existing}"
            );
        }
    }
}

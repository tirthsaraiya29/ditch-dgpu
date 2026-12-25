use crate::auth::AuthStore;
use ditch_core::{
    AgentHost, AgentMode, InferenceClient, InferenceConfig, PendingApproval, RuntimeConfigView,
    ServerEvent, SessionStore, TelemetryCollector, ToolExecutor,
};
use std::{
    collections::HashMap,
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

pub struct ApprovalEntry {
    pub info: PendingApproval,
    pub tx: Option<oneshot::Sender<bool>>,
    pub resolved: Option<bool>,
}

#[derive(Clone)]
pub struct AppState {
    pub store: SessionStore,
    pub tools: ToolExecutor,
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
}

impl AgentHost for AppState {
    fn emit(&self, event: ServerEvent) {
        let _ = self.events.send(event);
    }

    async fn request_approval(&self, approval: PendingApproval, cancel: CancellationToken) -> bool {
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

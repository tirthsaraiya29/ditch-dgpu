use crate::auth::AuthStore;
use ditch_core::{
    AgentHost, AgentMode, InferenceClient, InferenceConfig, NativeEngine, PendingApproval,
    ProviderEntry, RuntimeConfigView, ServerEvent, SessionStore, TelemetryCollector, ToolExecutor,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Instant};
use tokio::sync::{broadcast, oneshot, Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeConfig {
    pub api_base: String,
    pub model: String,
    pub api_key: Option<String>,
    pub default_mode: AgentMode,
    pub auto_approve_reads: bool,
    pub auto_accept_permissions: bool,
    pub context_limit: u64,
    pub theme: String,
    pub engine_backend: String,
    pub power_mode: String,
    pub dory_loops: u8,
    pub memory_reserve_mb: u64,
    pub ssd_offload: bool,
    pub models_dir: Option<String>,
    pub selected_model_path: Option<String>,
    pub kv_quant: String,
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
            engine_backend: defaults.backend.unwrap_or_else(|| "auto".into()),
            power_mode: defaults.power_mode.unwrap_or_else(|| "balanced".into()),
            dory_loops: defaults.dory_loops.unwrap_or(1),
            memory_reserve_mb: defaults.memory_reserve_mb.unwrap_or(512),
            ssd_offload: false,
            models_dir: defaults.models_dir,
            selected_model_path: defaults.selected_model_path,
            kv_quant: defaults.kv_quant.unwrap_or_else(|| "f32".into()),
        }
    }

    pub fn inference_config(&self) -> InferenceConfig {
        InferenceConfig {
            base_url: self.api_base.clone(),
            model: self.model.clone(),
            api_key: self.api_key.clone(),
            dory_loops: Some(self.dory_loops),
            power_mode: Some(self.power_mode.clone()),
            backend: Some(self.engine_backend.clone()),
            memory_reserve_mb: Some(self.memory_reserve_mb),
            models_dir: self.models_dir.clone(),
            selected_model_path: self.selected_model_path.clone(),
            kv_quant: Some(self.kv_quant.clone()),
            ssd_offload: Some(self.ssd_offload),
            context_limit: Some(self.context_limit),
            ..Default::default()
        }
    }

    pub fn view(&self) -> RuntimeConfigView {
        RuntimeConfigView {
            api_base: self.api_base.clone(),
            model: self.model.clone(),
            has_api_key: self
                .api_key
                .as_ref()
                .map(|s| !s.is_empty())
                .unwrap_or(false),
            default_mode: self.default_mode,
            auto_approve_reads: self.auto_approve_reads,
            theme: self.theme.clone(),
        }
    }
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self::from_env()
    }
}

pub fn default_providers(_api_base: &str, model: &str, _has_api_key: bool) -> Vec<ProviderEntry> {
    vec![ProviderEntry {
        id: "ditch-engine".into(),
        name: "Ditch dGPU Built-in Engine".into(),
        api_base: ditch_core::BUILTIN_ENGINE_URI.into(),
        api_key_env: None,
        has_api_key: false,
        kind: "builtin".into(),
        enabled: true,
        default_model: Some(model.to_owned()),
        context_limit: Some(128_000),
    }]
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
    pub config_path: PathBuf,
    pub config_warning: Arc<RwLock<Option<String>>>,
    pub engine: Arc<Mutex<Option<Arc<NativeEngine>>>>,
    pub engine_rebuild_mu: Arc<Mutex<()>>,
    pub last_engine_error: Arc<RwLock<Option<String>>>,
    pub auth: Arc<Mutex<AuthStore>>,
    pub telemetry: Arc<Mutex<TelemetryCollector>>,
    pub events: broadcast::Sender<ServerEvent>,
    pub active_runs: Arc<Mutex<HashMap<Uuid, CancellationToken>>>,
    pub approvals: Arc<Mutex<HashMap<Uuid, ApprovalEntry>>>,
    pub listen_addr: String,
    pub started_at: Instant,
}

impl AppState {
    pub fn inference_client(
        &self,
        cfg: &RuntimeConfig,
        engine: Option<Arc<NativeEngine>>,
    ) -> anyhow::Result<InferenceClient> {
        InferenceClient::new_with_engine(cfg.inference_config(), engine)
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
            map.insert(
                id,
                ApprovalEntry {
                    info: approval.clone(),
                    tx: Some(tx),
                    resolved: None,
                },
            );
        }
        let _ = self
            .events
            .send(ServerEvent::ApprovalRequested { approval });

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
    fn default_providers_only_exposes_builtin_ditch_engine() {
        let providers = default_providers("https://blocked.example/v1", "ditch-local", false);
        assert_eq!(providers.len(), 1);
        let engine = &providers[0];
        assert_eq!(engine.id, "ditch-engine");
        assert_eq!(engine.kind, "builtin");
        assert_eq!(engine.api_base, ditch_core::BUILTIN_ENGINE_URI);
        assert!(engine.enabled);
    }
}

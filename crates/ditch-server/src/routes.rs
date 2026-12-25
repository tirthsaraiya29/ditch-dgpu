use crate::state::AppState;
use axum::{
    extract::{
        ws::{Message as WsMessage, WebSocket},
        ConnectInfo, Path, Query, State, WebSocketUpgrade,
    },
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, post},
    Json, Router,
};
use ditch_core::{
    git_diff_path, git_info, git_init, run_agent_turn, workspace_status, write_agents_md,
    AgentMode, FileDiff, HealthResponse, Message, MessageRole, PairingCompleteRequest,
    PendingApproval, ProjectEntry, ProviderEntry, ServerEvent, Session, ToolAction,
    PROTOCOL_MAJOR, PROTOCOL_MINOR,
};
use futures_util::{stream, StreamExt};
use serde::Deserialize;
use std::{
    convert::Infallible,
    net::SocketAddr,
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
};
use uuid::Uuid;

pub fn build_router(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/v1/health", get(health))
        .route("/v1/pair/start", post(pair_start))
        .route("/v1/pair/complete", post(pair_complete))
        .route("/v1/devices", get(list_devices))
        .route("/v1/devices/{id}", delete(revoke_device))
        .route("/v1/sessions", get(list_sessions).post(create_session))
        .route("/v1/sessions/{id}", get(get_session).patch(update_session).delete(delete_session))
        .route("/v1/sessions/{id}/messages", post(send_message))
        .route("/v1/sessions/{id}/abort", post(abort_session))
        .route("/v1/sessions/{id}/diff", get(session_diff))
        .route("/v1/sessions/{id}/context", get(session_context))
        .route("/v1/sessions/{id}/compact", post(compact_session))
        .route("/v1/models", get(list_models))
        .route("/v1/providers", get(list_providers).post(upsert_provider))
        .route("/v1/config", get(get_config).patch(update_config))
        .route("/v1/telemetry", get(get_telemetry))
        .route("/v1/approvals", get(list_approvals))
        .route("/v1/approvals/{id}/decide", post(decide_approval))
        .route("/v1/files", get(list_files))
        .route("/v1/files/content", get(read_file_content))
        .route("/v1/git/status", get(get_git_status))
        .route("/v1/git/diff", get(get_git_diff))
        .route("/v1/git/init", post(post_git_init))
        .route("/v1/workspace/status", get(get_workspace_status))
        .route("/v1/workspace/reload", post(reload_workspace))
        .route("/v1/project/init", post(init_project_agents_md))
        .route("/v1/projects", get(list_projects).post(add_project))
        .route("/v1/projects/select", post(select_project))
        .route("/v1/terminal/exec", post(terminal_exec))
        .route("/v1/events", get(sse_events))
        .route("/v1/ws", get(ws_events))
        .with_state(state);

    let router = if let Some(dir) = static_dir.filter(|d| d.is_dir()) {
        let index = dir.join("index.html");
        api.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
    } else {
        api
    };

    router.layer(CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any))
}

async fn authorize(
    state: &AppState,
    addr: SocketAddr,
    headers: &HeaderMap,
) -> Result<(), Response> {
    if addr.ip().is_loopback() {
        return Ok(());
    }
    let Some(raw) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return Err((StatusCode::UNAUTHORIZED, "missing bearer token").into_response());
    };
    let Some(token) = raw.strip_prefix("Bearer ").or_else(|| raw.strip_prefix("bearer ")) else {
        return Err((StatusCode::UNAUTHORIZED, "invalid authorization scheme").into_response());
    };
    if state.auth.lock().await.verify_token(token) {
        Ok(())
    } else {
        Err((StatusCode::UNAUTHORIZED, "invalid or revoked device token").into_response())
    }
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    let cfg = state.config.read().await;
    let root = state.active_root().await;
    Json(HealthResponse {
        status: "ok".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
        project_root: root.display().to_string(),
        active_model: cfg.model.clone(),
        inference_endpoint: cfg.api_base.clone(),
        auth_required: !state.listen_addr.starts_with("127.0.0.1:")
            && !state.listen_addr.starts_with("localhost:"),
        uptime_secs: state.started_at.elapsed().as_secs(),
    })
}

#[derive(Deserialize, Default)]
struct PairStartQuery {
    public_url: Option<String>,
}

async fn pair_start(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(query): Query<PairStartQuery>,
) -> Response {
    if !addr.ip().is_loopback() {
        return (StatusCode::FORBIDDEN, "pairing codes can only be generated from loopback")
            .into_response();
    }
    let resp = state
        .auth
        .lock()
        .await
        .start_pairing(&state.listen_addr, query.public_url.as_deref());
    Json(resp).into_response()
}

async fn pair_complete(
    State(state): State<AppState>,
    Json(body): Json<PairingCompleteRequest>,
) -> Response {
    match state.auth.lock().await.complete_pairing(&body.code, &body.device_name) {
        Ok(resp) => Json(resp).into_response(),
        Err(err) => (StatusCode::UNAUTHORIZED, err.to_string()).into_response(),
    }
}

async fn list_devices(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    Json(state.auth.lock().await.list_devices()).into_response()
}

async fn revoke_device(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    match state.auth.lock().await.revoke(id) {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

async fn list_sessions(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    match state.store.list() {
        Ok(mut sessions) => {
            if let Some(q) = query.q.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
                sessions.retain(|s| s.title.to_lowercase().contains(&q));
            }
            Json(sessions).into_response()
        }
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

#[derive(Default, Deserialize)]
struct CreateSessionBody {
    title: Option<String>,
    agent_mode: Option<AgentMode>,
    model: Option<String>,
    reasoning_effort: Option<String>,
}

async fn create_session(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Option<Json<CreateSessionBody>>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let body = body.map(|b| b.0).unwrap_or_default();
    let cfg = state.config.read().await;
    let root = state.active_root().await;
    let mut session = Session::new(body.title.unwrap_or_else(|| "New session".into()));
    session.project_path = Some(root.display().to_string());
    session.agent_mode = body.agent_mode.unwrap_or(cfg.default_mode);
    session.model = body.model.or_else(|| Some(cfg.model.clone()));
    session.reasoning_effort = body.reasoning_effort;
    drop(cfg);
    match state.store.save(&session) {
        Ok(()) => {
            let _ = state.events.send(ServerEvent::SessionUpdated {
                session_id: session.id,
                title: session.title.clone(),
                agent_mode: session.agent_mode,
                model: session.model.clone(),
            });
            (StatusCode::CREATED, Json(session)).into_response()
        }
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn get_session(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    match state.store.load(id) {
        Ok(s) => Json(s).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct UpdateSessionBody {
    title: Option<String>,
    agent_mode: Option<AgentMode>,
    model: Option<String>,
    reasoning_effort: Option<String>,
}

async fn update_session(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateSessionBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let Ok(mut session) = state.store.load(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some(title) = body.title {
        if let Err(err) = session.rename(title) {
            return (StatusCode::BAD_REQUEST, err.to_string()).into_response();
        }
    }
    if let Some(mode) = body.agent_mode {
        session.agent_mode = mode;
    }
    if let Some(model) = body.model {
        session.model = Some(model);
    }
    if let Some(effort) = body.reasoning_effort {
        session.reasoning_effort = if effort.is_empty() || effort == "default" {
            None
        } else {
            Some(effort)
        };
    }
    match state.store.save(&session) {
        Ok(()) => {
            let _ = state.events.send(ServerEvent::SessionUpdated {
                session_id: session.id,
                title: session.title.clone(),
                agent_mode: session.agent_mode,
                model: session.model.clone(),
            });
            Json(session).into_response()
        }
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn delete_session(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    if let Some(tok) = state.active_runs.lock().await.remove(&id) {
        tok.cancel();
    }
    let path = state.store.root().join(format!("{id}.json"));
    match std::fs::remove_file(path) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn session_context(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let Ok(session) = state.store.load(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cfg = state.config.read().await;
    let tel = session.telemetry(&cfg.model, cfg.context_limit);
    Json(tel).into_response()
}

async fn compact_session(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let Ok(mut session) = state.store.load(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let removed = session.compact();
    if let Err(err) = state.store.save(&session) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }
    let cfg = state.config.read().await;
    let telemetry = session.telemetry(&cfg.model, cfg.context_limit);
    let _ = state.events.send(ServerEvent::SessionUpdated {
        session_id: session.id,
        title: session.title.clone(),
        agent_mode: session.agent_mode,
        model: session.model.clone(),
    });
    Json(serde_json::json!({
        "compacted_messages": removed,
        "telemetry": telemetry,
        "session": session,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct SendMessageBody {
    content: String,
    #[serde(default)]
    attachments: Vec<String>,
    model: Option<String>,
    agent_mode: Option<AgentMode>,
}

async fn send_message(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<SendMessageBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    if body.content.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "message content must not be empty").into_response();
    }
    let Ok(mut session) = state.store.load(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some(mode) = body.agent_mode {
        session.agent_mode = mode;
    }
    if let Some(ref model) = body.model {
        session.model = Some(model.clone());
    }

    let tools = state.tools.read().await.clone();
    let mut prompt = body.content.clone();
    for rel in &body.attachments {
        if let Ok(out) = tools.execute(
            ToolAction::ReadFile { path: rel.clone() },
            ditch_core::Approval::NotRequired,
        ) {
            prompt.push_str(&format!("\n\n--- Attached file: {rel} ---\n{}\n", out.content));
        }
    }

    let user_msg = Message::new(MessageRole::User, prompt);
    session.push(user_msg.clone());
    if let Err(err) = state.store.save(&session) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }

    let _ = state.events.send(ServerEvent::SessionUpdated {
        session_id: session.id,
        title: session.title.clone(),
        agent_mode: session.agent_mode,
        model: session.model.clone(),
    });

    if let Some(prev) = state.active_runs.lock().await.remove(&id) {
        prev.cancel();
    }
    let cancel = CancellationToken::new();
    state.active_runs.lock().await.insert(id, cancel.clone());

    let cfg = state.config.read().await.clone();
    let Ok(client) = state.inference_client(&cfg) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "invalid inference client config").into_response();
    };
    let mode = session.agent_mode;
    let model_override = body.model.or(session.model.clone());
    let bg = state.clone();

    tokio::spawn(async move {
        if let Err(err) =
            run_agent_turn(&bg, &bg.store, &client, &tools, id, model_override, mode, cancel).await
        {
            let _ = bg.events.send(ServerEvent::Error {
                session_id: Some(id),
                message: format!("{err:#}"),
            });
        }
        bg.active_runs.lock().await.remove(&id);
    });

    (StatusCode::ACCEPTED, Json(user_msg)).into_response()
}

async fn abort_session(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let cancelled = if let Some(tok) = state.active_runs.lock().await.remove(&id) {
        tok.cancel();
        true
    } else {
        false
    };
    Json(serde_json::json!({ "cancelled": cancelled })).into_response()
}

async fn session_diff(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let Ok(session) = state.store.load(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut diffs = Vec::new();
    for msg in &session.messages {
        for part in &msg.parts {
            if let ditch_core::MessagePart::ToolCall { name, diff: Some(unified), .. } = part {
                diffs.push(FileDiff { path: name.clone(), unified: unified.clone() });
            }
        }
    }
    Json(diffs).into_response()
}

async fn list_models(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let cfg = state.config.read().await.clone();
    let Ok(client) = state.inference_client(&cfg) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "invalid inference client config").into_response();
    };
    match client.list_models().await {
        Ok(models) => Json(serde_json::json!({
            "active_model": cfg.model,
            "endpoint": cfg.api_base,
            "context_limit": cfg.context_limit,
            "models": models
        }))
        .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "active_model": cfg.model,
                "endpoint": cfg.api_base,
                "context_limit": cfg.context_limit,
                "models": [],
                "error": format!("{err:#}")
            })),
        )
            .into_response(),
    }
}

async fn list_providers(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    Json(state.providers.read().await.clone()).into_response()
}

async fn upsert_provider(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(_entry): Json<ProviderEntry>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    (
        StatusCode::FORBIDDEN,
        "external inference providers are disabled; only built-in ditch-engine is allowed",
    )
        .into_response()
}

async fn get_config(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let cfg = state.config.read().await;
    let mut v = serde_json::to_value(cfg.view()).unwrap_or_default();
    if let Some(obj) = v.as_object_mut() {
        obj.insert("auto_accept_permissions".into(), serde_json::json!(cfg.auto_accept_permissions));
        obj.insert("context_limit".into(), serde_json::json!(cfg.context_limit));
    }
    Json(v).into_response()
}

#[derive(Deserialize)]
struct UpdateConfigBody {
    api_base: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
    default_mode: Option<AgentMode>,
    auto_approve_reads: Option<bool>,
    auto_accept_permissions: Option<bool>,
    context_limit: Option<u64>,
    theme: Option<String>,
}

async fn update_config(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<UpdateConfigBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let mut cfg = state.config.write().await;
    if let Some(url) = body.api_base.filter(|u| !u.trim().is_empty()) {
        if url.trim() != ditch_core::BUILTIN_ENGINE_URI {
            return (
                StatusCode::FORBIDDEN,
                "external inference APIs are disabled; only ditch-engine://local is allowed",
            )
                .into_response();
        }
        cfg.api_base = ditch_core::BUILTIN_ENGINE_URI.to_owned();
    }
    if let Some(model) = body.model.filter(|m| !m.trim().is_empty()) {
        cfg.model = model.trim().to_owned();
    }
    if let Some(key) = body.api_key {
        cfg.api_key = if key.trim().is_empty() { None } else { Some(key) };
    }
    if let Some(mode) = body.default_mode {
        cfg.default_mode = mode;
    }
    if let Some(auto) = body.auto_approve_reads {
        cfg.auto_approve_reads = auto;
    }
    if let Some(auto_accept) = body.auto_accept_permissions {
        cfg.auto_accept_permissions = auto_accept;
    }
    if let Some(limit) = body.context_limit.filter(|&l| l >= 1024) {
        cfg.context_limit = limit;
    }
    if let Some(theme) = body.theme.filter(|t| matches!(t.as_str(), "dark" | "light" | "system")) {
        cfg.theme = theme;
    }
    let mut v = serde_json::to_value(cfg.view()).unwrap_or_default();
    if let Some(obj) = v.as_object_mut() {
        obj.insert("auto_accept_permissions".into(), serde_json::json!(cfg.auto_accept_permissions));
        obj.insert("context_limit".into(), serde_json::json!(cfg.context_limit));
    }
    Json(v).into_response()
}

async fn get_telemetry(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let cfg = state.config.read().await.clone();
    let inference_reachable = match state.inference_client(&cfg) {
        Ok(c) => c.list_models().await.is_ok(),
        Err(_) => false,
    };
    let snap = state.telemetry.lock().await.snapshot(
        &cfg.api_base,
        inference_reachable,
        Some(cfg.model),
    );
    Json(snap).into_response()
}

async fn list_approvals(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let map = state.approvals.lock().await;
    let pending: Vec<PendingApproval> = map
        .values()
        .filter(|e| e.resolved.is_none())
        .map(|e| e.info.clone())
        .collect();
    Json(pending).into_response()
}

#[derive(Deserialize)]
struct DecideApprovalBody {
    approved: bool,
    args_sha256: Option<String>,
}

async fn decide_approval(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<DecideApprovalBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let mut map = state.approvals.lock().await;
    let Some(entry) = map.get_mut(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some(prev) = entry.resolved {
        return if prev == body.approved {
            Json(serde_json::json!({ "id": id, "approved": prev })).into_response()
        } else {
            (StatusCode::CONFLICT, "approval already resolved with a different decision")
                .into_response()
        };
    }
    if let Some(ref digest) = body.args_sha256 {
        if digest != &entry.info.args_sha256 {
            return (StatusCode::CONFLICT, "approval args_sha256 mismatch").into_response();
        }
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    if now > entry.info.expires_at_unix_ms {
        entry.resolved = Some(false);
        if let Some(tx) = entry.tx.take() {
            let _ = tx.send(false);
        }
        return (StatusCode::GONE, "approval request expired").into_response();
    }
    entry.resolved = Some(body.approved);
    if let Some(tx) = entry.tx.take() {
        let _ = tx.send(body.approved);
    }
    Json(serde_json::json!({ "id": id, "approved": body.approved })).into_response()
}

async fn list_files(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let tools = state.tools.read().await.clone();
    let mut files = tools.list_project_files(1500);
    if let Some(q) = query.q.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        files.retain(|f| f.to_lowercase().contains(&q));
    }
    Json(files).into_response()
}

#[derive(Deserialize)]
struct FilePathQuery {
    path: String,
}

async fn read_file_content(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<FilePathQuery>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let tools = state.tools.read().await.clone();
    match tools.execute(ToolAction::ReadFile { path: query.path.clone() }, ditch_core::Approval::NotRequired) {
        Ok(out) => Json(serde_json::json!({ "path": query.path, "content": out.content })).into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, format!("{err:#}")).into_response(),
    }
}

async fn get_git_status(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let root = state.active_root().await;
    let info = tokio::task::spawn_blocking(move || git_info(&root)).await.unwrap_or_else(|_| {
        ditch_core::GitInfo { is_repo: false, branch: None, changes: Vec::new() }
    });
    Json(info).into_response()
}

#[derive(Deserialize, Default)]
struct DiffQuery {
    path: Option<String>,
}

async fn get_git_diff(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<DiffQuery>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let root = state.active_root().await;
    let path = query.path;
    match tokio::task::spawn_blocking(move || git_diff_path(&root, path.as_deref())).await {
        Ok(Ok(diff)) => Json(serde_json::json!({ "diff": diff })).into_response(),
        Ok(Err(err)) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn post_git_init(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let root = state.active_root().await;
    match tokio::task::spawn_blocking(move || git_init(&root)).await {
        Ok(Ok(message)) => {
            let root2 = state.active_root().await;
            let info = tokio::task::spawn_blocking(move || git_info(&root2)).await.ok();
            Json(serde_json::json!({ "message": message, "git": info })).into_response()
        }
        Ok(Err(err)) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn get_workspace_status(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let root = state.active_root().await;
    let status = tokio::task::spawn_blocking(move || workspace_status(&root)).await;
    match status {
        Ok(s) => Json(s).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn reload_workspace(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let root = state.active_root().await;
    let (_, wcfg) = ditch_core::load_workspace_config(&root);
    if !wcfg.providers.is_empty() {
        let mut providers = state.providers.write().await;
        for p in wcfg.providers {
            if let Some(ex) = providers.iter_mut().find(|x| x.id == p.id) {
                *ex = p;
            } else {
                providers.push(p);
            }
        }
    }
    if let Some(limit) = wcfg.context_limit {
        state.config.write().await.context_limit = limit;
    }
    let status = tokio::task::spawn_blocking(move || workspace_status(&root)).await;
    match status {
        Ok(s) => Json(s).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn init_project_agents_md(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let root = state.active_root().await;
    match tokio::task::spawn_blocking(move || write_agents_md(&root)).await {
        Ok(Ok((path, content))) => Json(serde_json::json!({
            "path": path.display().to_string(),
            "content": content
        }))
        .into_response(),
        Ok(Err(err)) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn list_projects(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let paths = state.projects.read().await.clone();
    let active = state.active_root().await;
    let entries: Vec<ProjectEntry> = paths
        .into_iter()
        .map(|p| {
            let g = git_info(&p);
            ProjectEntry {
                name: p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()),
                path: p.display().to_string(),
                is_git: g.is_repo,
                branch: g.branch,
            }
        })
        .collect();
    Json(serde_json::json!({
        "active": active.display().to_string(),
        "projects": entries
    }))
    .into_response()
}

#[derive(Deserialize)]
struct ProjectPathBody {
    path: String,
}

async fn add_project(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ProjectPathBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let trimmed = body.path.trim();
    let candidate = match std::fs::canonicalize(trimmed) {
        Ok(p) if p.is_dir() => p,
        _ => return (StatusCode::BAD_REQUEST, "path must be an existing directory").into_response(),
    };
    let mut projects = state.projects.write().await;
    if !projects.iter().any(|p| p == &candidate) {
        projects.push(candidate.clone());
    }
    drop(projects);
    let g = git_info(&candidate);
    Json(ProjectEntry {
        name: candidate.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| candidate.display().to_string()),
        path: candidate.display().to_string(),
        is_git: g.is_repo,
        branch: g.branch,
    })
    .into_response()
}

async fn select_project(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ProjectPathBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let executor = match ditch_core::ToolExecutor::new(body.path.trim()) {
        Ok(e) => e,
        Err(err) => return (StatusCode::BAD_REQUEST, format!("{err:#}")).into_response(),
    };
    let root = executor.root().to_path_buf();
    *state.tools.write().await = executor;
    let mut projects = state.projects.write().await;
    if !projects.iter().any(|p| p == &root) {
        projects.push(root.clone());
    }
    drop(projects);
    let g = git_info(&root);
    Json(serde_json::json!({
        "project_root": root.display().to_string(),
        "git": g
    }))
    .into_response()
}

#[derive(Deserialize)]
struct TerminalExecBody {
    command: String,
    shell: Option<String>,
}

async fn terminal_exec(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<TerminalExecBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let cmd_text = body.command.trim();
    if cmd_text.is_empty() {
        return (StatusCode::BAD_REQUEST, "command must not be empty").into_response();
    }
    let root = state.active_root().await;
    let shell_bin = match body.shell.as_deref() {
        Some("bash") => "bash",
        Some("zsh") => "zsh",
        Some("sh") => "sh",
        _ => "sh",
    };
    let started = Instant::now();
    let mut cmd = tokio::process::Command::new(shell_bin);
    cmd.arg("-c")
        .arg(cmd_text)
        .current_dir(&root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    };
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let status = match tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
        Err(_) => {
            let _ = child.kill().await;
            return (StatusCode::GATEWAY_TIMEOUT, "terminal command timed out after 30s").into_response();
        }
    };
    let mut out_buf = Vec::new();
    if let Some(mut s) = stdout.take() {
        let _ = s.read_to_end(&mut out_buf).await;
    }
    let mut err_buf = Vec::new();
    if let Some(mut s) = stderr.take() {
        let _ = s.read_to_end(&mut err_buf).await;
    }
    let mut output = String::from_utf8_lossy(&out_buf).into_owned();
    let stderr_str = String::from_utf8_lossy(&err_buf);
    if !stderr_str.is_empty() {
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&stderr_str);
    }
    if output.len() > 65_536 {
        output.truncate(65_536);
        output.push_str("\n...[output truncated]");
    }
    Json(serde_json::json!({
        "exit_code": status.code().unwrap_or(-1),
        "output": output,
        "duration_ms": started.elapsed().as_millis() as u64,
        "cwd": root.display().to_string(),
    }))
    .into_response()
}

async fn sse_events(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let rx = state.events.subscribe();
    let ready = ServerEvent::Ready { protocol_major: PROTOCOL_MAJOR, protocol_minor: PROTOCOL_MINOR };
    let initial = stream::once(async move {
        Ok::<Event, Infallible>(
            Event::default().data(serde_json::to_string(&ready).unwrap_or_default()),
        )
    });
    let live = stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let data = serde_json::to_string(&ev).unwrap_or_default();
                    return Some((Ok::<Event, Infallible>(Event::default().data(data)), rx));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return None,
            }
        }
    });
    Sse::new(initial.chain(live))
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response()
}

async fn ws_events(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: AppState) {
    let mut rx = state.events.subscribe();
    let ready = ServerEvent::Ready { protocol_major: PROTOCOL_MAJOR, protocol_minor: PROTOCOL_MINOR };
    if let Ok(json) = serde_json::to_string(&ready) {
        if socket.send(WsMessage::Text(json.into())).await.is_err() {
            return;
        }
    }
    loop {
        tokio::select! {
            ev = rx.recv() => match ev {
                Ok(event) => {
                    if let Ok(json) = serde_json::to_string(&event) {
                        if socket.send(WsMessage::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(WsMessage::Close(_))) | None => break,
                _ => continue,
            }
        }
    }
}

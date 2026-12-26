use crate::state::AppState;
use axum::{
    extract::{
        ws::{Message as WsMessage, WebSocket},
        ConnectInfo, Path, Query, State, WebSocketUpgrade,
    },
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, post},
    Json, Router,
};
use ditch_core::{
    git_diff_path, git_info, git_init, probe_gguf_file, run_agent_turn, scan_models_dir_with_opts,
    workspace_status, write_agents_md, AgentMode, FileDiff, HealthResponse, Message, MessageRole,
    PairingCompleteRequest, PendingApproval, ProjectEntry, ProviderEntry, ServerEvent, Session,
    ToolAction, PROTOCOL_MAJOR, PROTOCOL_MINOR,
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
    cors::{AllowOrigin, CorsLayer},
    services::{ServeDir, ServeFile},
};
use uuid::Uuid;

fn is_loopback_origin(origin: &str) -> bool {
    let trimmed = origin.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"));
    let Some(host_port) = rest else {
        return false;
    };
    let host = if let Some(after) = host_port.strip_prefix('[') {
        after.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

async fn csrf_guard(req: axum::extract::Request, next: Next) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_owned();
    let is_mutating = matches!(
        method,
        Method::POST | Method::PATCH | Method::PUT | Method::DELETE
    );
    if is_mutating && path != "/v1/pair/complete" {
        if let Some(origin) = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
        {
            if !is_loopback_origin(origin) {
                return (StatusCode::FORBIDDEN, "cross-origin mutation blocked").into_response();
            }
        }
        if let Some(sfs) = req
            .headers()
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
        {
            if sfs.eq_ignore_ascii_case("cross-site") {
                return (StatusCode::FORBIDDEN, "cross-site mutation blocked").into_response();
            }
        }
        let has_auth = req.headers().contains_key(header::AUTHORIZATION);
        let has_client_hdr = req
            .headers()
            .get("x-ditch-client")
            .and_then(|v| v.to_str().ok())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        // Require explicit custom header or bearer token on mutating requests to defeat simple browser CSRF.
        if !has_auth && !has_client_hdr {
            return (StatusCode::FORBIDDEN, "missing X-Ditch-Client header").into_response();
        }
    }
    next.run(req).await
}

pub fn build_router(state: AppState, static_dir: Option<PathBuf>) -> Router {
    let listen_port = state
        .listen_addr
        .rsplit(':')
        .next()
        .unwrap_or("4190")
        .to_owned();
    let api = Router::new()
        .route("/v1/health", get(health))
        .route("/v1/pair/start", post(pair_start))
        .route("/v1/pair/complete", post(pair_complete))
        .route("/v1/devices", get(list_devices))
        .route("/v1/devices/{id}", delete(revoke_device))
        .route("/v1/sessions", get(list_sessions).post(create_session))
        .route(
            "/v1/sessions/{id}",
            get(get_session)
                .patch(update_session)
                .delete(delete_session),
        )
        .route("/v1/sessions/{id}/messages", post(send_message))
        .route("/v1/sessions/{id}/abort", post(abort_session))
        .route("/v1/sessions/{id}/clear", post(clear_session))
        .route("/v1/sessions/{id}/btw", post(side_question))
        .route("/v1/sessions/{id}/diff", get(session_diff))
        .route("/v1/sessions/{id}/context", get(session_context))
        .route("/v1/sessions/{id}/compact", post(compact_session))
        .route("/v1/models", get(list_models))
        .route("/v1/models/dir", get(get_models_dir).post(set_models_dir))
        .route("/v1/models/select", post(select_model))
        .route("/v1/providers", get(list_providers).post(upsert_provider))
        .route("/v1/config", get(get_config).patch(update_config))
        .route("/v1/daemon/reload", post(daemon_reload))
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
        .layer(middleware::from_fn(csrf_guard))
        .with_state(state);

    let router = if let Some(dir) = static_dir.filter(|d| d.is_dir()) {
        let index = dir.join("index.html");
        api.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
    } else {
        api
    };

    let allowed_origins: Vec<String> = vec![
        format!("http://127.0.0.1:{listen_port}"),
        format!("http://localhost:{listen_port}"),
        format!("http://[::1]:{listen_port}"),
        "http://127.0.0.1:4190".into(),
        "http://localhost:4190".into(),
        "http://127.0.0.1:5173".into(),
        "http://localhost:5173".into(),
    ];
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            origin
                .to_str()
                .map(|o| allowed_origins.iter().any(|a| a == o))
                .unwrap_or(false)
        }))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("x-ditch-client"),
        ]);

    router.layer(cors)
}

async fn authorize(
    state: &AppState,
    addr: SocketAddr,
    headers: &HeaderMap,
) -> Result<(), Response> {
    if addr.ip().is_loopback() {
        return Ok(());
    }
    let Some(raw) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    else {
        return Err((StatusCode::UNAUTHORIZED, "missing bearer token").into_response());
    };
    let Some(token) = raw
        .strip_prefix("Bearer ")
        .or_else(|| raw.strip_prefix("bearer "))
    else {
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
            && !state.listen_addr.starts_with("localhost:")
            && !state.listen_addr.starts_with("[::1]:"),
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
        return (
            StatusCode::FORBIDDEN,
            "pairing codes can only be generated from loopback",
        )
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
    match state
        .auth
        .lock()
        .await
        .complete_pairing(&body.code, &body.device_name)
    {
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
    let res = if let Some(q) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        state.store.search(q)
    } else {
        state.store.list()
    };
    match res {
        Ok(sessions) => Json(sessions).into_response(),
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
    match state.store.delete(id) {
        Ok(()) => {
            let _ = state
                .events
                .send(ServerEvent::SessionDeleted { session_id: id });
            StatusCode::NO_CONTENT.into_response()
        }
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

async fn clear_session(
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
    let Ok(mut session) = state.store.load(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    session.messages.clear();
    session.compacted_count = 0;
    if let Err(err) = state.store.save(&session) {
        return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response();
    }
    let _ = state.events.send(ServerEvent::SessionUpdated {
        session_id: session.id,
        title: session.title.clone(),
        agent_mode: session.agent_mode,
        model: session.model.clone(),
    });
    Json(session).into_response()
}

#[derive(Deserialize)]
struct SideQuestionBody {
    question: String,
}

async fn side_question(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<SideQuestionBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let question = body.question.trim();
    if question.is_empty() {
        return (StatusCode::BAD_REQUEST, "question must not be empty").into_response();
    }
    let Ok(session) = state.store.load(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cfg = state.config.read().await.clone();
    let engine = state.engine.lock().await.clone();
    let Ok(client) = state.inference_client(&cfg, engine) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid inference client config",
        )
            .into_response();
    };
    let mut history = session.messages.clone();
    history.push(Message::new(
        MessageRole::User,
        format!("[Side question - do not mutate workspace]\n{question}"),
    ));
    match client
        .stream_complete(
            &history,
            session.model.as_deref(),
            &[],
            CancellationToken::new(),
            |_| {},
        )
        .await
    {
        Ok(summary) => Json(serde_json::json!({
            "answer": summary.text,
            "reasoning": summary.reasoning,
            "duration_ms": summary.duration_ms,
        }))
        .into_response(),
        Err(err) => (StatusCode::BAD_REQUEST, format!("{err:#}")).into_response(),
    }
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
            prompt.push_str(&format!(
                "\n\n--- Attached file: {rel} ---\n{}\n",
                out.content
            ));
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

    let cfg = state.config.read().await.clone();
    let shared_engine = state.engine.lock().await.clone();
    let Ok(client) = state.inference_client(&cfg, shared_engine) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid inference client config",
        )
            .into_response();
    };

    if let Some(prev) = state.active_runs.lock().await.remove(&id) {
        prev.cancel();
    }
    let cancel = CancellationToken::new();
    state.active_runs.lock().await.insert(id, cancel.clone());
    let mode = session.agent_mode;
    let model_override = body.model.or(session.model.clone());
    let bg = state.clone();

    tokio::spawn(async move {
        if let Err(err) = run_agent_turn(
            &bg,
            &bg.store,
            &client,
            &tools,
            id,
            model_override,
            mode,
            cancel,
        )
        .await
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
            if let ditch_core::MessagePart::ToolCall {
                name,
                diff: Some(unified),
                ..
            } = part
            {
                diffs.push(FileDiff {
                    path: name.clone(),
                    unified: unified.clone(),
                });
            }
        }
    }
    Json(diffs).into_response()
}

fn available_ram_bytes() -> u64 {
    ditch_core::NativeEngine::probe_capabilities()
        .map(|c| c.available_ram_bytes)
        .unwrap_or(0)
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
    let reserve_bytes = cfg.memory_reserve_mb.saturating_mul(1024 * 1024);
    if let Some(ref dir) = cfg.models_dir {
        let dir_path = PathBuf::from(dir);
        let avail = available_ram_bytes();
        let target_ctx = Some(cfg.context_limit.min(u32::MAX as u64) as u32);
        let kv_quant = cfg.kv_quant.clone();
        return match tokio::task::spawn_blocking(move || {
            scan_models_dir_with_opts(&dir_path, avail, reserve_bytes, target_ctx, &kv_quant)
        })
        .await
        {
            Ok(Ok(models)) => Json(serde_json::json!({
                "active_model": cfg.model,
                "endpoint": cfg.api_base,
                "context_limit": cfg.context_limit,
                "models_dir": cfg.models_dir,
                "selected_model_path": cfg.selected_model_path,
                "kv_quant": cfg.kv_quant,
                "models": models,
            }))
            .into_response(),
            Ok(Err(err)) => Json(serde_json::json!({
                "active_model": cfg.model,
                "endpoint": cfg.api_base,
                "context_limit": cfg.context_limit,
                "models_dir": cfg.models_dir,
                "selected_model_path": cfg.selected_model_path,
                "kv_quant": cfg.kv_quant,
                "models": [],
                "error": format!("{err:#}"),
            }))
            .into_response(),
            Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
        };
    }

    let shared_engine = state.engine.lock().await.clone();
    let Ok(client) = state.inference_client(&cfg, shared_engine) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid inference client config",
        )
            .into_response();
    };
    match client.list_models().await {
        Ok(models) => Json(serde_json::json!({
            "active_model": cfg.model,
            "endpoint": cfg.api_base,
            "context_limit": cfg.context_limit,
            "models_dir": cfg.models_dir,
            "selected_model_path": cfg.selected_model_path,
            "kv_quant": cfg.kv_quant,
            "models": models
        }))
        .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "active_model": cfg.model,
                "endpoint": cfg.api_base,
                "context_limit": cfg.context_limit,
                "models_dir": cfg.models_dir,
                "selected_model_path": cfg.selected_model_path,
                "kv_quant": cfg.kv_quant,
                "models": [],
                "error": format!("{err:#}")
            })),
        )
            .into_response(),
    }
}

async fn get_models_dir(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let cfg = state.config.read().await.clone();
    let Some(ref dir) = cfg.models_dir else {
        return Json(serde_json::json!({
            "models_dir": null,
            "selected_model_path": cfg.selected_model_path,
            "models": [],
        }))
        .into_response();
    };
    let dir_path = PathBuf::from(dir);
    let avail = available_ram_bytes();
    let reserve_bytes = cfg.memory_reserve_mb.saturating_mul(1024 * 1024);
    let target_ctx = Some(cfg.context_limit.min(u32::MAX as u64) as u32);
    let kv_quant = cfg.kv_quant.clone();
    match tokio::task::spawn_blocking(move || {
        scan_models_dir_with_opts(&dir_path, avail, reserve_bytes, target_ctx, &kv_quant)
    })
    .await
    {
        Ok(Ok(models)) => Json(serde_json::json!({
            "models_dir": cfg.models_dir,
            "selected_model_path": cfg.selected_model_path,
            "models": models,
        }))
        .into_response(),
        Ok(Err(err)) => Json(serde_json::json!({
            "models_dir": cfg.models_dir,
            "selected_model_path": cfg.selected_model_path,
            "models": [],
            "error": format!("{err:#}"),
        }))
        .into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

#[derive(Deserialize)]
struct ModelPathBody {
    path: String,
}

fn resolve_model_in_dir(
    models_dir: &str,
    raw_path: &str,
) -> Result<PathBuf, (StatusCode, &'static str)> {
    let Ok(canonical_dir) = std::fs::canonicalize(models_dir) else {
        return Err((
            StatusCode::BAD_REQUEST,
            "configured models_dir does not exist",
        ));
    };
    let raw = PathBuf::from(raw_path.trim());
    let candidate = if raw.is_absolute() {
        raw
    } else {
        canonical_dir.join(raw)
    };
    let Ok(canonical_model) = std::fs::canonicalize(&candidate) else {
        return Err((StatusCode::BAD_REQUEST, "invalid model path"));
    };
    // Enforce strict containment so traversal or escaping symlinks cannot select arbitrary files.
    if !canonical_model.starts_with(&canonical_dir) {
        return Err((
            StatusCode::FORBIDDEN,
            "model path escapes configured models_dir",
        ));
    }
    if !canonical_model.is_file() {
        return Err((StatusCode::BAD_REQUEST, "selected path is not a file"));
    }
    Ok(canonical_model)
}

async fn set_models_dir(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ModelPathBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let trimmed = body.path.trim();
    if trimmed.is_empty() {
        return (StatusCode::BAD_REQUEST, "path must not be empty").into_response();
    }
    let canonical = match std::fs::canonicalize(trimmed) {
        Ok(p) if p.is_dir() => p,
        Ok(_) => return (StatusCode::BAD_REQUEST, "path is not a directory").into_response(),
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                format!("invalid models directory: {err}"),
            )
                .into_response()
        }
    };
    let (reserve_bytes, target_ctx, kv_quant) = {
        let cfg = state.config.read().await;
        (
            cfg.memory_reserve_mb.saturating_mul(1024 * 1024),
            Some(cfg.context_limit.min(u32::MAX as u64) as u32),
            cfg.kv_quant.clone(),
        )
    };
    let avail = available_ram_bytes();
    let scan_path = canonical.clone();
    let models = match tokio::task::spawn_blocking(move || {
        scan_models_dir_with_opts(&scan_path, avail, reserve_bytes, target_ctx, &kv_quant)
    })
    .await
    {
        Ok(Ok(m)) => m,
        Ok(Err(err)) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")).into_response();
        }
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    };
    let canonical_str = canonical.display().to_string();
    {
        let mut cfg = state.config.write().await;
        let mut next = cfg.clone();
        next.models_dir = Some(canonical_str.clone());
        if let Err(err) = crate::config_store::save_config(&state.config_path, &next) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("failed saving config: {err}"),
            )
                .into_response();
        }
        *cfg = next;
    }
    Json(serde_json::json!({
        "models_dir": canonical_str,
        "models": models,
    }))
    .into_response()
}

async fn select_model(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ModelPathBody>,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let (models_dir, reserve_bytes) = {
        let cfg = state.config.read().await;
        (
            cfg.models_dir.clone(),
            cfg.memory_reserve_mb.saturating_mul(1024 * 1024),
        )
    };
    let Some(models_dir) = models_dir else {
        return (StatusCode::BAD_REQUEST, "models_dir is not configured").into_response();
    };
    let canonical_model = match resolve_model_in_dir(&models_dir, &body.path) {
        Ok(p) => p,
        Err((code, msg)) => return (code, msg).into_response(),
    };
    let avail = available_ram_bytes();
    let probe_path = canonical_model.clone();
    let model_info = match tokio::task::spawn_blocking(move || {
        probe_gguf_file(&probe_path, avail, reserve_bytes)
    })
    .await
    {
        Ok(Ok(info)) => info,
        Ok(Err(err)) => return (StatusCode::BAD_REQUEST, format!("{err:#}")).into_response(),
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    };
    let selected_path = canonical_model.display().to_string();
    let cfg_snapshot = {
        let mut cfg = state.config.write().await;
        let mut next = cfg.clone();
        next.selected_model_path = Some(selected_path.clone());
        next.model = model_info.name.clone();
        if let Err(err) = crate::config_store::save_config(&state.config_path, &next) {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("failed saving config: {err}"),
            )
                .into_response();
        }
        *cfg = next.clone();
        next
    };
    let (model_loaded, load_error, active_backend) = {
        let engine = {
            let mut guard = state.engine.lock().await;
            if guard.is_none() {
                match ditch_core::NativeEngine::new_with_options(
                    cfg_snapshot.dory_loops,
                    &cfg_snapshot.power_mode,
                    &cfg_snapshot.engine_backend,
                    Some(cfg_snapshot.memory_reserve_mb),
                    cfg_snapshot.ssd_offload,
                ) {
                    Ok(eng) => {
                        *state.last_engine_error.write().await = None;
                        *guard = Some(std::sync::Arc::new(eng));
                    }
                    Err(err) => {
                        let msg = format!("failed to initialize engine: {err:#}");
                        eprintln!("ditchd: {msg}");
                        *state.last_engine_error.write().await = Some(msg);
                    }
                }
            }
            guard.clone()
        };
        if let Some(eng) = engine {
            let max_ctx = cfg_snapshot
                .context_limit
                .clamp(ditch_core::MIN_CONTEXT_LIMIT, ditch_core::MAX_CONTEXT_LIMIT)
                as u32;
            let load_path = selected_path.clone();
            let kv_q = cfg_snapshot.kv_quant.clone();
            let eng_load = std::sync::Arc::clone(&eng);
            match tokio::task::spawn_blocking(move || {
                eng_load.load_model(&load_path, max_ctx, &kv_q)
            })
            .await
            {
                Ok(Ok(())) => {
                    *state.last_engine_error.write().await = None;
                    let backend = eng
                        .model_status()
                        .map(|s| s.active_backend)
                        .unwrap_or_else(|_| "cpu".into());
                    (true, None, backend)
                }
                Ok(Err(err)) => {
                    let msg = format!("{err:#}");
                    *state.last_engine_error.write().await = Some(msg.clone());
                    (false, Some(msg), "cpu".into())
                }
                Err(err) => {
                    let msg = err.to_string();
                    *state.last_engine_error.write().await = Some(msg.clone());
                    (false, Some(msg), "cpu".into())
                }
            }
        } else {
            let msg = state
                .last_engine_error
                .read()
                .await
                .clone()
                .unwrap_or_else(|| "failed to initialize native engine".into());
            (false, Some(msg), "cpu".into())
        }
    };
    Json(serde_json::json!({
        "active_model": model_info.name,
        "selected_model_path": selected_path,
        "model_loaded": model_loaded,
        "load_error": load_error,
        "active_backend": active_backend,
        "model_info": model_info,
    }))
    .into_response()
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

fn config_json(cfg: &crate::state::RuntimeConfig) -> serde_json::Value {
    let mut v = serde_json::to_value(cfg.view()).unwrap_or_default();
    if let Some(obj) = v.as_object_mut() {
        obj.insert(
            "auto_accept_permissions".into(),
            serde_json::json!(cfg.auto_accept_permissions),
        );
        obj.insert("context_limit".into(), serde_json::json!(cfg.context_limit));
        obj.insert(
            "engine_backend".into(),
            serde_json::json!(cfg.engine_backend),
        );
        obj.insert("power_mode".into(), serde_json::json!(cfg.power_mode));
        obj.insert("dory_loops".into(), serde_json::json!(cfg.dory_loops));
        obj.insert(
            "memory_reserve_mb".into(),
            serde_json::json!(cfg.memory_reserve_mb),
        );
        obj.insert("ssd_offload".into(), serde_json::json!(cfg.ssd_offload));
        obj.insert("models_dir".into(), serde_json::json!(cfg.models_dir));
        obj.insert(
            "selected_model_path".into(),
            serde_json::json!(cfg.selected_model_path),
        );
        obj.insert("kv_quant".into(), serde_json::json!(cfg.kv_quant));
    }
    v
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
    Json(config_json(&cfg)).into_response()
}

#[derive(Default, Deserialize)]
struct UpdateConfigBody {
    api_base: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
    default_mode: Option<AgentMode>,
    auto_approve_reads: Option<bool>,
    auto_accept_permissions: Option<bool>,
    context_limit: Option<u64>,
    theme: Option<String>,
    engine_backend: Option<String>,
    power_mode: Option<String>,
    dory_loops: Option<u8>,
    memory_reserve_mb: Option<u64>,
    ssd_offload: Option<bool>,
    models_dir: Option<String>,
    selected_model_path: Option<String>,
    kv_quant: Option<String>,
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
    let mut next = cfg.clone();
    if let Some(url) = body.api_base.filter(|u| !u.trim().is_empty()) {
        if url.trim() != ditch_core::BUILTIN_ENGINE_URI {
            return (
                StatusCode::FORBIDDEN,
                "external inference APIs are disabled; only ditch-engine://local is allowed",
            )
                .into_response();
        }
        next.api_base = ditch_core::BUILTIN_ENGINE_URI.to_owned();
    }
    if let Some(model) = body.model.filter(|m| !m.trim().is_empty()) {
        next.model = model.trim().to_owned();
    }
    if let Some(key) = body.api_key {
        next.api_key = if key.trim().is_empty() {
            None
        } else {
            Some(key)
        };
    }
    if let Some(mode) = body.default_mode {
        next.default_mode = mode;
    }
    if let Some(auto) = body.auto_approve_reads {
        next.auto_approve_reads = auto;
    }
    if let Some(auto_accept) = body.auto_accept_permissions {
        next.auto_accept_permissions = auto_accept;
    }
    if let Some(limit) = body.context_limit {
        if !(ditch_core::MIN_CONTEXT_LIMIT..=ditch_core::MAX_CONTEXT_LIMIT).contains(&limit) {
            return (
                StatusCode::BAD_REQUEST,
                format!(
                    "context_limit must be between {} and {}, got {limit}",
                    ditch_core::MIN_CONTEXT_LIMIT,
                    ditch_core::MAX_CONTEXT_LIMIT
                ),
            )
                .into_response();
        }
        next.context_limit = limit;
    }
    if let Some(theme) = body
        .theme
        .filter(|t| matches!(t.as_str(), "dark" | "light" | "system"))
    {
        next.theme = theme;
    }
    if let Some(backend) = body.engine_backend {
        let normalized = backend.trim().to_ascii_lowercase();
        if matches!(normalized.as_str(), "cuda" | "cublas" | "tensorrt") {
            return (
                StatusCode::BAD_REQUEST,
                format!("unsupported backend '{backend}': Ditch dGPU does not allow CUDA backends"),
            )
                .into_response();
        }
        if !matches!(
            normalized.as_str(),
            "auto" | "cpu" | "vulkan" | "mlx" | "npu"
        ) {
            return (
                StatusCode::BAD_REQUEST,
                format!("unknown backend '{backend}': expected auto, cpu, vulkan, mlx, or npu"),
            )
                .into_response();
        }
        next.engine_backend = normalized;
    }
    if let Some(mode) = body.power_mode {
        let normalized = mode.trim().to_ascii_lowercase();
        if !matches!(
            normalized.as_str(),
            "performance" | "balanced" | "battery" | "quiet"
        ) {
            return (
                StatusCode::BAD_REQUEST,
                format!("unknown power_mode '{mode}': expected performance, balanced, battery, or quiet"),
            )
                .into_response();
        }
        next.power_mode = normalized;
    }
    if let Some(loops) = body.dory_loops {
        if !(1..=4).contains(&loops) {
            return (
                StatusCode::BAD_REQUEST,
                format!("dory_loops must be between 1 and 4, got {loops}"),
            )
                .into_response();
        }
        next.dory_loops = loops;
    }
    if let Some(mb) = body.memory_reserve_mb {
        next.memory_reserve_mb = mb;
    }
    if let Some(offload) = body.ssd_offload {
        next.ssd_offload = offload;
    }
    if let Some(dir) = body.models_dir {
        let trimmed = dir.trim();
        if trimmed.is_empty() {
            next.models_dir = None;
        } else {
            let Ok(canonical) = std::fs::canonicalize(trimmed) else {
                return (StatusCode::BAD_REQUEST, "models_dir does not exist").into_response();
            };
            if !canonical.is_dir() {
                return (StatusCode::BAD_REQUEST, "models_dir is not a directory").into_response();
            }
            next.models_dir = Some(canonical.display().to_string());
        }
    }
    if let Some(selected) = body.selected_model_path {
        let trimmed = selected.trim();
        if trimmed.is_empty() {
            next.selected_model_path = None;
        } else {
            let Some(ref models_dir) = next.models_dir else {
                return (StatusCode::BAD_REQUEST, "models_dir is not configured").into_response();
            };
            match resolve_model_in_dir(models_dir, trimmed) {
                Ok(canonical_model) => {
                    next.selected_model_path = Some(canonical_model.display().to_string());
                }
                Err((code, msg)) => return (code, msg).into_response(),
            }
        }
    }
    if let Some(kv_quant) = body.kv_quant {
        let normalized = kv_quant.trim().to_ascii_lowercase();
        if !matches!(normalized.as_str(), "f32" | "f16" | "q8_0") {
            return (
                StatusCode::BAD_REQUEST,
                format!("unknown kv_quant '{kv_quant}': expected f32, f16, or q8_0"),
            )
                .into_response();
        }
        next.kv_quant = normalized;
    }
    if let Err(err) = next.inference_config().validate() {
        return (StatusCode::BAD_REQUEST, format!("{err:#}")).into_response();
    }
    if let Err(err) = crate::config_store::save_config(&state.config_path, &next) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed saving config: {err}"),
        )
            .into_response();
    }
    let rebuild_engine = next.engine_backend != cfg.engine_backend
        || next.dory_loops != cfg.dory_loops
        || next.memory_reserve_mb != cfg.memory_reserve_mb
        || next.ssd_offload != cfg.ssd_offload
        || next.kv_quant != cfg.kv_quant
        || next.power_mode != cfg.power_mode;
    let cfg_snapshot = next.clone();
    *cfg = next;
    let json = config_json(&cfg);
    drop(cfg);
    if rebuild_engine {
        rebuild_engine_with_model(&state, &cfg_snapshot).await;
    }
    Json(json).into_response()
}

async fn rebuild_engine_with_model(state: &AppState, cfg: &crate::state::RuntimeConfig) {
    let _rebuild_guard = state.engine_rebuild_mu.lock().await;
    let next_engine = match ditch_core::NativeEngine::new_with_options(
        cfg.dory_loops,
        &cfg.power_mode,
        &cfg.engine_backend,
        Some(cfg.memory_reserve_mb),
        cfg.ssd_offload,
    ) {
        Ok(eng) => {
            *state.last_engine_error.write().await = None;
            Some(std::sync::Arc::new(eng))
        }
        Err(err) => {
            let msg = format!("failed to rebuild engine: {err:#}");
            eprintln!("ditchd: {msg}");
            *state.last_engine_error.write().await = Some(msg);
            None
        }
    };
    if let (Some(ref eng), Some(ref selected)) = (&next_engine, &cfg.selected_model_path) {
        let eng_load = std::sync::Arc::clone(eng);
        let path_load = selected.clone();
        let max_ctx = cfg
            .context_limit
            .clamp(ditch_core::MIN_CONTEXT_LIMIT, ditch_core::MAX_CONTEXT_LIMIT)
            as u32;
        let kv_q = cfg.kv_quant.clone();
        match tokio::task::spawn_blocking(move || eng_load.load_model(&path_load, max_ctx, &kv_q))
            .await
        {
            Ok(Ok(())) => {
                *state.last_engine_error.write().await = None;
            }
            Ok(Err(err)) => {
                let msg = format!("failed to reload model '{selected}': {err:#}");
                eprintln!("ditchd: {msg}");
                *state.last_engine_error.write().await = Some(msg);
            }
            Err(err) => {
                let msg = format!("model reload task failed: {err}");
                eprintln!("ditchd: {msg}");
                *state.last_engine_error.write().await = Some(msg);
            }
        }
    }
    *state.engine.lock().await = next_engine;
}

async fn daemon_reload(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    let (loaded, warn) = crate::config_store::load_config_with_warning(&state.config_path);
    *state.config_warning.write().await = warn;
    let reloaded = loaded.unwrap_or_else(crate::state::RuntimeConfig::from_env);
    if let Err(err) = reloaded.inference_config().validate() {
        return (StatusCode::BAD_REQUEST, format!("{err:#}")).into_response();
    }
    *state.config.write().await = reloaded.clone();
    rebuild_engine_with_model(&state, &reloaded).await;
    Json(config_json(&reloaded)).into_response()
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
    let shared_engine = state.engine.lock().await.clone();
    let inference_reachable = match state.inference_client(&cfg, shared_engine) {
        Ok(c) => c.list_models().await.is_ok(),
        Err(_) => false,
    };
    let snap = state.telemetry.lock().await.snapshot(
        &cfg.api_base,
        inference_reachable,
        Some(cfg.model.clone()),
    );
    let mut v = serde_json::to_value(&snap).unwrap_or_default();
    if let Some(obj) = v.as_object_mut() {
        let caps = ditch_core::NativeEngine::probe_capabilities().ok();
        let hardware = ditch_core::NativeEngine::hardware_details().ok();
        let (native, model_status) = {
            let mut guard = state.engine.lock().await;
            if guard.is_none() {
                match ditch_core::NativeEngine::new_with_options(
                    cfg.dory_loops,
                    &cfg.power_mode,
                    &cfg.engine_backend,
                    Some(cfg.memory_reserve_mb),
                    cfg.ssd_offload,
                ) {
                    Ok(eng) => {
                        *state.last_engine_error.write().await = None;
                        *guard = Some(std::sync::Arc::new(eng));
                    }
                    Err(err) => {
                        let msg = format!("failed to initialize engine: {err:#}");
                        eprintln!("ditchd: {msg}");
                        *state.last_engine_error.write().await = Some(msg);
                    }
                }
            }
            (
                guard.as_ref().and_then(|e| e.telemetry().ok()),
                guard.as_ref().and_then(|e| e.model_status().ok()),
            )
        };
        let last_engine_error = state.last_engine_error.read().await.clone();
        let config_warning = state.config_warning.read().await.clone();
        let load_error = model_status
            .as_ref()
            .map(|s| s.last_error.clone())
            .filter(|e| !e.is_empty())
            .or(last_engine_error);
        obj.insert("config_warning".into(), serde_json::json!(config_warning));
        obj.insert("engine".into(), serde_json::json!({
            "backend": cfg.engine_backend,
            "power_mode": cfg.power_mode,
            "dory_loops": cfg.dory_loops,
            "memory_reserve_mb": cfg.memory_reserve_mb,
            "ssd_offload": cfg.ssd_offload,
            "models_dir": cfg.models_dir,
            "selected_model_path": cfg.selected_model_path,
            "kv_quant": cfg.kv_quant,
            "model_loaded": model_status.as_ref().map(|s| s.loaded).unwrap_or(false),
            "loaded_model_path": model_status.as_ref().map(|s| s.model_path.clone()).unwrap_or_default(),
            "load_error": load_error,
            "capabilities": caps,
            "hardware": hardware,
            "telemetry": native,
        }));
    }
    Json(v).into_response()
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
            (
                StatusCode::CONFLICT,
                "approval already resolved with a different decision",
            )
                .into_response()
        };
    }
    if let Some(ref digest) = body.args_sha256 {
        if digest != &entry.info.args_sha256 {
            return (StatusCode::CONFLICT, "approval args_sha256 mismatch").into_response();
        }
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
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
    if let Some(q) = query
        .q
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
    {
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
    match tools.execute(
        ToolAction::ReadFile {
            path: query.path.clone(),
        },
        ditch_core::Approval::NotRequired,
    ) {
        Ok(out) => {
            Json(serde_json::json!({ "path": query.path, "content": out.content })).into_response()
        }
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
    let info = tokio::task::spawn_blocking(move || git_info(&root))
        .await
        .unwrap_or_else(|_| ditch_core::GitInfo {
            is_repo: false,
            branch: None,
            changes: Vec::new(),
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
            let info = tokio::task::spawn_blocking(move || git_info(&root2))
                .await
                .ok();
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
    // Ignore workspace-supplied providers so external APIs can never bypass the built-in engine policy.
    if let Some(limit) = wcfg
        .context_limit
        .filter(|&l| (ditch_core::MIN_CONTEXT_LIMIT..=ditch_core::MAX_CONTEXT_LIMIT).contains(&l))
    {
        let mut cfg = state.config.write().await;
        let mut next = cfg.clone();
        next.context_limit = limit;
        if let Err(err) = crate::config_store::save_config(&state.config_path, &next) {
            eprintln!("ditchd: failed persisting reloaded workspace context_limit: {err}");
        } else {
            *cfg = next;
        }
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
    let entries: Vec<ProjectEntry> = tokio::task::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| {
                let g = git_info(&p);
                ProjectEntry {
                    name: p
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| p.display().to_string()),
                    path: p.display().to_string(),
                    is_git: g.is_repo,
                    branch: g.branch,
                }
            })
            .collect()
    })
    .await
    .unwrap_or_default();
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
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                "path must be an existing directory",
            )
                .into_response()
        }
    };
    let mut projects = state.projects.write().await;
    if !projects.iter().any(|p| p == &candidate) {
        projects.push(candidate.clone());
    }
    drop(projects);
    let g_path = candidate.clone();
    let g = tokio::task::spawn_blocking(move || git_info(&g_path))
        .await
        .unwrap_or_else(|_| ditch_core::GitInfo {
            is_repo: false,
            branch: None,
            changes: Vec::new(),
        });
    Json(ProjectEntry {
        name: candidate
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| candidate.display().to_string()),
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
    let g_root = root.clone();
    let g = tokio::task::spawn_blocking(move || git_info(&g_root))
        .await
        .unwrap_or_else(|_| ditch_core::GitInfo {
            is_repo: false,
            branch: None,
            changes: Vec::new(),
        });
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
    let mut cmd = if cfg!(windows) {
        let mut c = tokio::process::Command::new("cmd");
        c.arg("/C").arg(cmd_text);
        c
    } else {
        let mut c = tokio::process::Command::new(shell_bin);
        c.arg("-c").arg(cmd_text);
        c
    };
    cmd.current_dir(&root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    };
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    // Cap buffered bytes to avoid OOM while draining remaining output to prevent pipe deadlocks.
    let out_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(mut s) = stdout.take() {
            let cap = (65_536 + 1) as u64;
            let _ = (&mut s).take(cap).read_to_end(&mut buf).await;
            let _ = tokio::io::copy(&mut s, &mut tokio::io::sink()).await;
        }
        buf
    });
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr.take() {
            let cap = (65_536 + 1) as u64;
            let _ = (&mut s).take(cap).read_to_end(&mut buf).await;
            let _ = tokio::io::copy(&mut s, &mut tokio::io::sink()).await;
        }
        buf
    });
    let status = match tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response()
        }
        Err(_) => {
            let _ = child.kill().await;
            return (
                StatusCode::GATEWAY_TIMEOUT,
                "terminal command timed out after 30s",
            )
                .into_response();
        }
    };
    let out_buf = out_task.await.unwrap_or_default();
    let err_buf = err_task.await.unwrap_or_default();
    let mut output = String::from_utf8_lossy(&out_buf).into_owned();
    let stderr_str = String::from_utf8_lossy(&err_buf);
    if !stderr_str.is_empty() {
        if !output.is_empty() {
            output.push('\n');
        }
        output.push_str(&stderr_str);
    }
    if output.len() > 65_536 {
        let mut cut = 65_536;
        while cut > 0 && !output.is_char_boundary(cut) {
            cut -= 1;
        }
        output.truncate(cut);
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
    let ready = ServerEvent::Ready {
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
    };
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
    let ready = ServerEvent::Ready {
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthStore;
    use crate::state::{default_providers, RuntimeConfig};
    use ditch_core::{SessionStore, TelemetryCollector, ToolExecutor};
    use std::collections::HashMap;
    use std::sync::Arc;
    use tokio::sync::{broadcast, Mutex, RwLock};

    fn test_state(name: &str) -> (AppState, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ditch-routes-test-{name}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = SessionStore::new(dir.join("sessions")).unwrap();
        let tools = ToolExecutor::new(&dir).unwrap();
        let cfg = RuntimeConfig::from_env();
        let auth = AuthStore::open(dir.join("devices.json")).unwrap();
        let (events, _) = broadcast::channel(16);
        let state = AppState {
            store,
            tools: Arc::new(RwLock::new(tools)),
            projects: Arc::new(RwLock::new(vec![dir.clone()])),
            providers: Arc::new(RwLock::new(default_providers(
                &cfg.api_base,
                &cfg.model,
                false,
            ))),
            config: Arc::new(RwLock::new(cfg)),
            config_path: dir.join("config.json"),
            config_warning: Arc::new(RwLock::new(None)),
            engine: Arc::new(Mutex::new(None)),
            engine_rebuild_mu: Arc::new(Mutex::new(())),
            last_engine_error: Arc::new(RwLock::new(None)),
            auth: Arc::new(Mutex::new(auth)),
            telemetry: Arc::new(Mutex::new(TelemetryCollector::new())),
            events,
            active_runs: Arc::new(Mutex::new(HashMap::new())),
            approvals: Arc::new(Mutex::new(HashMap::new())),
            listen_addr: "127.0.0.1:4190".into(),
            started_at: Instant::now(),
        };
        (state, dir)
    }

    #[tokio::test]
    async fn config_round_trip_and_validation() {
        let (state, dir) = test_state("config");
        let addr: SocketAddr = "127.0.0.1:12345".parse().unwrap();

        let update_resp = update_config(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                engine_backend: Some("vulkan".into()),
                power_mode: Some("quiet".into()),
                dory_loops: Some(3),
                memory_reserve_mb: Some(1024),
                ssd_offload: Some(true),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(update_resp.status(), StatusCode::OK);

        let get_resp = get_config(State(state.clone()), ConnectInfo(addr), HeaderMap::new()).await;
        assert_eq!(get_resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(get_resp.into_body(), 16 * 1024)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["engine_backend"], "vulkan");
        assert_eq!(json["power_mode"], "quiet");
        assert_eq!(json["dory_loops"], 3);
        assert_eq!(json["memory_reserve_mb"], 1024);
        assert_eq!(json["ssd_offload"], true);

        let bad_cuda = update_config(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                engine_backend: Some("cuda".into()),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(bad_cuda.status(), StatusCode::BAD_REQUEST);

        let bad_loops = update_config(
            State(state),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                dory_loops: Some(5),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(bad_loops.status(), StatusCode::BAD_REQUEST);

        let _ = std::fs::remove_dir_all(dir);
    }

    fn write_tiny_gguf(path: &std::path::Path, arch: &str, name: &str) {
        let mut buf = Vec::new();
        let push_str = |b: &mut Vec<u8>, s: &str| {
            b.extend_from_slice(&(s.len() as u64).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        };
        buf.extend_from_slice(&0x4655_4747u32.to_le_bytes());
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&2u64.to_le_bytes());
        push_str(&mut buf, "general.architecture");
        buf.extend_from_slice(&8u32.to_le_bytes());
        push_str(&mut buf, arch);
        push_str(&mut buf, "general.name");
        buf.extend_from_slice(&8u32.to_le_bytes());
        push_str(&mut buf, name);
        std::fs::write(path, buf).unwrap();
    }

    #[tokio::test]
    async fn models_dir_select_traversal_and_kv_quant() {
        let (state, dir) = test_state("models");
        let outside = std::env::temp_dir().join(format!("ditch-routes-outside-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&outside).unwrap();
        let models_dir = dir.join("models");
        std::fs::create_dir_all(&models_dir).unwrap();
        let valid_model = models_dir.join("qwen3.gguf");
        let outside_model = outside.join("secret.gguf");
        write_tiny_gguf(&valid_model, "qwen3", "qwen3-test");
        write_tiny_gguf(&outside_model, "qwen3", "secret");

        let addr: SocketAddr = "127.0.0.1:12345".parse().unwrap();

        let set_resp = set_models_dir(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(ModelPathBody {
                path: models_dir.display().to_string(),
            }),
        )
        .await;
        assert_eq!(set_resp.status(), StatusCode::OK);
        let set_json: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(set_resp.into_body(), 64 * 1024)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(set_json["models"].as_array().unwrap().len(), 1);
        assert_eq!(set_json["models"][0]["family"], "qwen3");

        let select_resp = select_model(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(ModelPathBody {
                path: valid_model.display().to_string(),
            }),
        )
        .await;
        assert_eq!(select_resp.status(), StatusCode::OK);
        let sel_json: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(select_resp.into_body(), 64 * 1024)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(sel_json["active_model"], "qwen3-test");

        let escape_resp = select_model(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(ModelPathBody {
                path: outside_model.display().to_string(),
            }),
        )
        .await;
        assert_eq!(escape_resp.status(), StatusCode::FORBIDDEN);

        let traversal_resp = select_model(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(ModelPathBody {
                path: format!(
                    "../../{}/secret.gguf",
                    outside.file_name().unwrap().to_string_lossy()
                ),
            }),
        )
        .await;
        assert!(matches!(
            traversal_resp.status(),
            StatusCode::FORBIDDEN | StatusCode::BAD_REQUEST
        ));

        for valid_kv in ["f32", "f16", "q8_0"] {
            let resp = update_config(
                State(state.clone()),
                ConnectInfo(addr),
                HeaderMap::new(),
                Json(UpdateConfigBody {
                    kv_quant: Some(valid_kv.into()),
                    ..Default::default()
                }),
            )
            .await;
            assert_eq!(
                resp.status(),
                StatusCode::OK,
                "kv_quant={valid_kv} should succeed"
            );
        }
        let bad_kv = update_config(
            State(state),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                kv_quant: Some("int2".into()),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(bad_kv.status(), StatusCode::BAD_REQUEST);

        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(outside);
    }

    #[tokio::test]
    async fn patch_config_validates_selected_model_containment() {
        let (state, dir) = test_state("config-model-escape");
        let outside = std::env::temp_dir().join(format!("ditch-routes-cfg-out-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&outside).unwrap();
        let models_dir = dir.join("models");
        std::fs::create_dir_all(&models_dir).unwrap();
        let valid_model = models_dir.join("ok.gguf");
        let outside_model = outside.join("secret.gguf");
        write_tiny_gguf(&valid_model, "qwen3", "ok");
        write_tiny_gguf(&outside_model, "qwen3", "secret");

        let addr: SocketAddr = "127.0.0.1:12345".parse().unwrap();

        let unset_resp = update_config(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                selected_model_path: Some(valid_model.display().to_string()),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(unset_resp.status(), StatusCode::BAD_REQUEST);

        let set_resp = update_config(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                models_dir: Some(models_dir.display().to_string()),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(set_resp.status(), StatusCode::OK);

        let escape_resp = update_config(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                selected_model_path: Some(outside_model.display().to_string()),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(escape_resp.status(), StatusCode::FORBIDDEN);

        let ok_resp = update_config(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Json(UpdateConfigBody {
                selected_model_path: Some(valid_model.display().to_string()),
                power_mode: Some("quiet".into()),
                ..Default::default()
            }),
        )
        .await;
        assert_eq!(ok_resp.status(), StatusCode::OK);

        let tel_resp = get_telemetry(State(state), ConnectInfo(addr), HeaderMap::new()).await;
        assert_eq!(tel_resp.status(), StatusCode::OK);
        let tel_json: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(tel_resp.into_body(), 64 * 1024)
                .await
                .unwrap(),
        )
        .unwrap();
        assert!(
            tel_json["engine"]["hardware"]["physical_cores"]
                .as_u64()
                .unwrap()
                >= 1
        );
        assert_eq!(tel_json["engine"]["telemetry"]["power_mode"], "quiet");

        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(outside);
    }

    #[tokio::test]
    async fn router_csrf_guard_blocks_cross_origin_and_missing_header() {
        let (state, dir) = test_state("csrf-router");
        let app = build_router(state, None);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });

        async fn send_raw(addr: SocketAddr, req: &str) -> String {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            stream.write_all(req.as_bytes()).await.unwrap();
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).await.unwrap();
            String::from_utf8_lossy(&buf).into_owned()
        }

        let body = r#"{"command":"echo hi"}"#;
        let evil_origin = format!(
            "POST /v1/terminal/exec HTTP/1.1\r\nHost: {addr}\r\nOrigin: https://evil.example\r\nX-Ditch-Client: test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let resp = send_raw(addr, &evil_origin).await;
        assert!(
            resp.starts_with("HTTP/1.1 403"),
            "expected 403 for evil Origin, got: {resp}"
        );

        let cross_site = format!(
            "POST /v1/terminal/exec HTTP/1.1\r\nHost: {addr}\r\nSec-Fetch-Site: cross-site\r\nX-Ditch-Client: test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let resp = send_raw(addr, &cross_site).await;
        assert!(
            resp.starts_with("HTTP/1.1 403"),
            "expected 403 for cross-site, got: {resp}"
        );

        let missing_hdr = format!(
            "POST /v1/terminal/exec HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let resp = send_raw(addr, &missing_hdr).await;
        assert!(
            resp.starts_with("HTTP/1.1 403"),
            "expected 403 for missing client header, got: {resp}"
        );

        srv.abort();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn delete_session_removes_file_and_emits_event() {
        let (state, dir) = test_state("delete-session");
        let mut rx = state.events.subscribe();
        let s = state.store.create().unwrap();
        let addr = SocketAddr::from(([127, 0, 0, 1], 4190));

        let resp = delete_session(
            State(state.clone()),
            ConnectInfo(addr),
            HeaderMap::new(),
            Path(s.id),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::NO_CONTENT);
        assert!(state.store.load(s.id).is_err());

        let ev = rx.try_recv().unwrap();
        assert_eq!(ev, ServerEvent::SessionDeleted { session_id: s.id });

        let second = delete_session(
            State(state),
            ConnectInfo(addr),
            HeaderMap::new(),
            Path(s.id),
        )
        .await;
        assert_eq!(second.status(), StatusCode::NOT_FOUND);
        let _ = std::fs::remove_dir_all(dir);
    }
}

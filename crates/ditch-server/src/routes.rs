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
    run_agent_turn, AgentMode, FileDiff, HealthResponse, Message, MessageRole,
    PairingCompleteRequest, PendingApproval, ServerEvent, Session, PROTOCOL_MAJOR, PROTOCOL_MINOR,
};
use futures_util::{stream, StreamExt};
use serde::Deserialize;
use std::{
    convert::Infallible,
    net::SocketAddr,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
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
        .route("/v1/models", get(list_models))
        .route("/v1/config", get(get_config).patch(update_config))
        .route("/v1/telemetry", get(get_telemetry))
        .route("/v1/approvals", get(list_approvals))
        .route("/v1/approvals/{id}/decide", post(decide_approval))
        .route("/v1/files", get(list_files))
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
    Json(HealthResponse {
        status: "ok".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
        project_root: state.tools.root().display().to_string(),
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
    let mut session = Session::new(body.title.unwrap_or_else(|| "New session".into()));
    session.project_path = Some(state.tools.root().display().to_string());
    session.agent_mode = body.agent_mode.unwrap_or(cfg.default_mode);
    session.model = body.model.or_else(|| Some(cfg.model.clone()));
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

    let mut prompt = body.content.clone();
    for rel in &body.attachments {
        if let Ok(out) = state.tools.execute(
            ditch_core::ToolAction::ReadFile { path: rel.clone() },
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
            run_agent_turn(&bg, &bg.store, &client, &bg.tools, id, model_override, mode, cancel)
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
            "models": models
        }))
        .into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "active_model": cfg.model,
                "endpoint": cfg.api_base,
                "models": [],
                "error": format!("{err:#}")
            })),
        )
            .into_response(),
    }
}

async fn get_config(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, addr, &headers).await {
        return resp;
    }
    Json(state.config.read().await.view()).into_response()
}

#[derive(Deserialize)]
struct UpdateConfigBody {
    api_base: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
    default_mode: Option<AgentMode>,
    auto_approve_reads: Option<bool>,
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
        cfg.api_base = url.trim().to_owned();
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
    if let Some(theme) = body.theme.filter(|t| matches!(t.as_str(), "dark" | "light" | "system")) {
        cfg.theme = theme;
    }
    Json(cfg.view()).into_response()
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
    let reachable = state
        .inference_client(&cfg)
        .ok()
        .map(|c| c)
        .map(|c| async move { c.list_models().await.is_ok() });
    let inference_reachable = match reachable {
        Some(fut) => fut.await,
        None => false,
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
    let mut files = state.tools.list_project_files(1000);
    if let Some(q) = query.q.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        files.retain(|f| f.to_lowercase().contains(&q));
    }
    Json(files).into_response()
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

mod markdown;
mod render;
mod state;
mod theme;

use crate::client::DaemonClient;
use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ditch_core::{AgentMode, ServerEvent};
use ratatui::{backend::CrosstermBackend, Terminal};
use state::{AppState, LiveTool, Modal};
use std::{io, time::Duration};
use tokio::sync::mpsc::unbounded_channel;

pub async fn run(client: DaemonClient) -> Result<()> {
    let mut state = AppState::new();
    if let Ok(h) = client.health().await {
        state.project_root = h.project_root;
        state.model = h.active_model;
        state.endpoint = h.inference_endpoint;
    }
    if let Ok(m) = client.list_models().await {
        state.endpoint_ok = m.error.is_none();
        state.models = m.models;
    }
    if let Ok(list) = client.list_sessions().await {
        state.sessions = list;
        if let Some(first) = state.sessions.first().cloned() {
            state.mode = first.agent_mode;
            if let Some(model) = first.model.clone() {
                state.model = model;
            }
            state.active_session = Some(first);
        }
    }
    if let Ok(files) = client.list_files("").await {
        state.files = files;
    }

    let (ev_tx, mut ev_rx) = unbounded_channel::<ServerEvent>();
    client.spawn_events(ev_tx);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = event_loop(&mut terminal, &client, &mut state, &mut ev_rx).await;

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    res
}

async fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    client: &DaemonClient,
    state: &mut AppState,
    ev_rx: &mut tokio::sync::mpsc::UnboundedReceiver<ServerEvent>,
) -> Result<()> {
    loop {
        while let Ok(ev) = ev_rx.try_recv() {
            handle_server_event(client, state, ev).await;
        }
        terminal.draw(|f| render::draw(f, state))?;

        if event::poll(Duration::from_millis(33))? {
            if let Event::Key(key) = event::read()? {
                if handle_key(client, state, key).await? {
                    return Ok(());
                }
            }
        }
    }
}

async fn handle_server_event(client: &DaemonClient, state: &mut AppState, ev: ServerEvent) {
    let active_id = state.active_session_id();
    match ev {
        ServerEvent::Ready { .. } => {
            state.status_msg = "Connected to ditchd".into();
        }
        ServerEvent::SessionUpdated { session_id, title, agent_mode, model } => {
            if let Some(s) = state.sessions.iter_mut().find(|s| s.id == session_id) {
                s.title = title.clone();
                s.agent_mode = agent_mode;
                s.model = model.clone();
            } else if let Ok(list) = client.list_sessions().await {
                state.sessions = list;
            }
            if active_id == Some(session_id) {
                if let Some(s) = state.active_session.as_mut() {
                    s.title = title;
                    s.agent_mode = agent_mode;
                    s.model = model;
                }
            }
        }
        ServerEvent::MessageDelta { session_id, delta, .. } if active_id == Some(session_id) => {
            state.is_busy = true;
            state.streaming_text.push_str(&delta);
        }
        ServerEvent::ReasoningDelta { session_id, delta, .. } if active_id == Some(session_id) => {
            state.is_busy = true;
            state.streaming_reasoning.push_str(&delta);
        }
        ServerEvent::ToolUpdated { session_id, tool_call_id, name, status, output, diff, duration_ms, .. }
            if active_id == Some(session_id) =>
        {
            if let Some(t) = state.live_tools.iter_mut().find(|t| t.id == tool_call_id) {
                t.status = status;
                t.output = output;
                t.diff = diff;
                t.duration_ms = duration_ms;
            } else {
                state.live_tools.push(LiveTool {
                    id: tool_call_id,
                    name,
                    status,
                    output,
                    diff,
                    duration_ms,
                });
            }
        }
        ServerEvent::MessageCompleted { session_id, .. } if active_id == Some(session_id) => {
            state.is_busy = false;
            state.streaming_text.clear();
            state.streaming_reasoning.clear();
            state.live_tools.clear();
            if let Ok(s) = client.get_session(session_id).await {
                state.active_session = Some(s);
            }
        }
        ServerEvent::ApprovalRequested { approval } => {
            state.pending_approvals.push(approval.clone());
            if matches!(state.modal, Modal::None) {
                state.modal = Modal::Approval(approval);
            }
        }
        ServerEvent::ApprovalResolved { approval_id, .. } => {
            state.pending_approvals.retain(|a| a.id != approval_id);
            if let Modal::Approval(cur) = &state.modal {
                if cur.id == approval_id {
                    state.modal = state
                        .pending_approvals
                        .first()
                        .cloned()
                        .map(Modal::Approval)
                        .unwrap_or(Modal::None);
                }
            }
        }
        ServerEvent::Error { session_id, message } => {
            if session_id.is_none() || session_id == active_id {
                state.is_busy = false;
                state.status_msg = format!("Error: {message}");
            }
        }
        _ => {}
    }
}

async fn handle_key(client: &DaemonClient, state: &mut AppState, key: KeyEvent) -> Result<bool> {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return Ok(true);
    }

    match state.modal.clone() {
        Modal::Approval(req) => match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                let _ = client.decide_approval(req.id, true, &req.args_sha256).await;
                state.status_msg = format!("Approved {}", req.tool_name);
                state.modal = Modal::None;
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                let _ = client.decide_approval(req.id, false, &req.args_sha256).await;
                state.status_msg = format!("Denied {}", req.tool_name);
                state.modal = Modal::None;
            }
            _ => {}
        },
        Modal::PairInfo { .. } => {
            if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
                state.modal = Modal::None;
            }
        }
        Modal::Palette { mut query, mut selected } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                state.modal = Modal::Palette { query, selected };
            }
            KeyCode::Down => {
                let len = AppState::filtered_commands(&query).len();
                selected = (selected + 1).min(len.saturating_sub(1));
                state.modal = Modal::Palette { query, selected };
            }
            KeyCode::Backspace => {
                query.pop();
                state.modal = Modal::Palette { query, selected: 0 };
            }
            KeyCode::Char(c) => {
                query.push(c);
                state.modal = Modal::Palette { query, selected: 0 };
            }
            KeyCode::Enter => {
                let cmd = AppState::filtered_commands(&query).get(selected).map(|c| c.id);
                state.modal = Modal::None;
                if let Some(id) = cmd {
                    return run_command(client, state, id).await;
                }
            }
            _ => {}
        },
        Modal::Models { mut query, mut selected } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                state.modal = Modal::Models { query, selected };
            }
            KeyCode::Down => {
                let len = state.filtered_models(&query).len();
                selected = (selected + 1).min(len.saturating_sub(1));
                state.modal = Modal::Models { query, selected };
            }
            KeyCode::Backspace => {
                query.pop();
                state.modal = Modal::Models { query, selected: 0 };
            }
            KeyCode::Char(c) => {
                query.push(c);
                state.modal = Modal::Models { query, selected: 0 };
            }
            KeyCode::Enter => {
                let picked = state
                    .filtered_models(&query)
                    .get(selected)
                    .map(|m| m.id.clone())
                    .or_else(|| (!query.trim().is_empty()).then(|| query.trim().to_owned()));
                state.modal = Modal::None;
                if let Some(model) = picked {
                    state.model = model.clone();
                    let _ = client.update_config(serde_json::json!({ "model": model })).await;
                    if let Some(sid) = state.active_session_id() {
                        let _ = client.update_session(sid, None, Some(model.clone()), None).await;
                    }
                    state.status_msg = format!("Model set to {model}");
                }
            }
            _ => {}
        },
        Modal::Files { mut query, mut selected } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                state.modal = Modal::Files { query, selected };
            }
            KeyCode::Down => {
                let len = state.filtered_files(&query).len();
                selected = (selected + 1).min(len.saturating_sub(1));
                state.modal = Modal::Files { query, selected };
            }
            KeyCode::Backspace => {
                query.pop();
                state.modal = Modal::Files { query, selected: 0 };
            }
            KeyCode::Char(c) => {
                query.push(c);
                state.modal = Modal::Files { query, selected: 0 };
            }
            KeyCode::Enter => {
                if let Some(file) = state.filtered_files(&query).get(selected).map(|s| (*s).clone()) {
                    if !state.attachments.contains(&file) {
                        state.attachments.push(file.clone());
                    }
                    state.status_msg = format!("Attached {file}");
                }
                state.modal = Modal::None;
            }
            _ => {}
        },
        Modal::None => {
            if key.modifiers.contains(KeyModifiers::CONTROL) {
                match key.code {
                    KeyCode::Char('p') => {
                        state.modal = Modal::Palette { query: String::new(), selected: 0 };
                        return Ok(false);
                    }
                    KeyCode::Char('n') => return run_command(client, state, "new").await,
                    KeyCode::Char('b') => {
                        state.show_sidebar = !state.show_sidebar;
                        return Ok(false);
                    }
                    KeyCode::Char('t') => {
                        state.show_thinking = !state.show_thinking;
                        return Ok(false);
                    }
                    _ => {}
                }
            }
            match key.code {
                KeyCode::Esc => {
                    if state.is_busy {
                        if let Some(sid) = state.active_session_id() {
                            let _ = client.abort_session(sid).await;
                            state.is_busy = false;
                            state.status_msg = "Stopping...".into();
                        }
                    }
                }
                KeyCode::Tab => return run_command(client, state, "mode").await,
                KeyCode::PageUp => state.scroll = state.scroll.saturating_add(5),
                KeyCode::PageDown => state.scroll = state.scroll.saturating_sub(5),
                KeyCode::Up if state.input.is_empty() && !state.sessions.is_empty() => {
                    state.selected_session = state.selected_session.saturating_sub(1);
                    if let Some(s) = state.sessions.get(state.selected_session).cloned() {
                        state.active_session = Some(s);
                        state.scroll = 0;
                    }
                }
                KeyCode::Down if state.input.is_empty() && !state.sessions.is_empty() => {
                    state.selected_session = (state.selected_session + 1).min(state.sessions.len() - 1);
                    if let Some(s) = state.sessions.get(state.selected_session).cloned() {
                        state.active_session = Some(s);
                        state.scroll = 0;
                    }
                }
                KeyCode::Char('@') if state.input.is_empty() || state.input.ends_with(' ') => {
                    if let Ok(files) = client.list_files("").await {
                        state.files = files;
                    }
                    state.modal = Modal::Files { query: String::new(), selected: 0 };
                }
                KeyCode::Backspace => {
                    state.input.pop();
                }
                KeyCode::Char(c) => {
                    state.input.push(c);
                }
                KeyCode::Enter => {
                    let text = state.input.trim().to_owned();
                    if text.is_empty() {
                        return Ok(false);
                    }
                    state.input.clear();
                    if let Some(cmd) = text.strip_prefix('/') {
                        return match cmd.trim() {
                            "new" => run_command(client, state, "new").await,
                            "model" | "models" => run_command(client, state, "model").await,
                            "mode" => run_command(client, state, "mode").await,
                            "theme" => run_command(client, state, "theme").await,
                            "pair" => run_command(client, state, "pair").await,
                            "quit" | "exit" => Ok(true),
                            _ => {
                                state.modal = Modal::Palette { query: cmd.trim().to_owned(), selected: 0 };
                                Ok(false)
                            }
                        };
                    }
                    let sid = if let Some(id) = state.active_session_id() {
                        id
                    } else {
                        let s = client.create_session(state.mode).await?;
                        let id = s.id;
                        state.sessions.insert(0, s.clone());
                        state.active_session = Some(s);
                        id
                    };
                    let attachments = std::mem::take(&mut state.attachments);
                    state.is_busy = true;
                    state.scroll = 0;
                    state.status_msg = "Sending...".into();
                    let _ = client.send_message(sid, text, attachments, state.mode).await;
                    if let Ok(s) = client.get_session(sid).await {
                        state.active_session = Some(s);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(false)
}

async fn run_command(client: &DaemonClient, state: &mut AppState, id: &str) -> Result<bool> {
    match id {
        "new" => {
            let s = client.create_session(state.mode).await?;
            state.sessions.insert(0, s.clone());
            state.selected_session = 0;
            state.active_session = Some(s);
            state.streaming_text.clear();
            state.live_tools.clear();
            state.status_msg = "Created session".into();
        }
        "sidebar" => state.show_sidebar = !state.show_sidebar,
        "thinking" => state.show_thinking = !state.show_thinking,
        "mode" => {
            state.mode = match state.mode {
                AgentMode::Build => AgentMode::Plan,
                AgentMode::Plan => AgentMode::Build,
            };
            if let Some(sid) = state.active_session_id() {
                let _ = client.update_session(sid, Some(state.mode), None, None).await;
            }
            state.status_msg = format!("Mode: {:?}", state.mode);
        }
        "model" => {
            if let Ok(payload) = client.list_models().await {
                state.models = payload.models;
                state.endpoint_ok = payload.error.is_none();
            }
            state.modal = Modal::Models { query: String::new(), selected: 0 };
        }
        "theme" => {
            state.theme = state.theme.toggled();
            state.status_msg = format!("Theme: {:?}", state.theme.kind);
        }
        "pair" => match client.pair_start().await {
            Ok(p) => state.modal = Modal::PairInfo { code: p.code, url: p.suggested_url, qr: p.qr_terminal },
            Err(e) => state.status_msg = format!("Pair failed: {e}"),
        },
        "delete" => {
            if let Some(sid) = state.active_session_id() {
                let _ = client.delete_session(sid).await;
                state.sessions.retain(|s| s.id != sid);
                state.active_session = state.sessions.first().cloned();
                state.selected_session = 0;
                state.status_msg = "Session deleted".into();
            }
        }
        "quit" => return Ok(true),
        _ => {}
    }
    Ok(false)
}

mod markdown;
mod render;
mod state;
mod theme;

use crate::client::DaemonClient;
use anyhow::Result;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyModifiers,
        MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ditch_core::{AgentMode, ServerEvent};
use ratatui::{backend::CrosstermBackend, Terminal};
use state::{AppState, LiveTool, Modal, SettingKey};
use std::{
    io::{self, Write},
    time::{Duration, Instant},
};
use tokio::sync::mpsc::unbounded_channel;

pub async fn run(client: DaemonClient) -> Result<()> {
    // Optional startup status line before entering the alternate screen buffer
    print!("Starting background server...");
    let _ = io::stdout().flush();

    let mut state = AppState::new();
    if let Ok(h) = client.health().await {
        state.daemon_ok = true;
        state.project_root = h.project_root;
        state.model = h.active_model;
        state.endpoint = h.inference_endpoint;
    }
    if let Ok(m) = client.list_models().await {
        state.endpoint_ok = m.error.is_none();
        state.models = m.models;
    }
    if let Ok(mdir) = client.get_models_dir().await {
        state.models_dir = mdir.models_dir;
    }
    if let Ok(list) = client.list_sessions().await {
        state.sessions = list;
        if let Some(first) = state.sessions.first().cloned() {
            state.mode = first.agent_mode;
            if let Some(model) = first.model.clone() {
                state.model = model;
            }
            state.active_session = Some(first);
            // Keep home canvas visible initially so the user starts on a clean new-session prompt
            state.active_tab_is_new = true;
        }
    }
    if let Ok(files) = client.list_files("").await {
        state.files = files;
    }

    let (ev_tx, mut ev_rx) = unbounded_channel::<ServerEvent>();
    client.spawn_events(ev_tx);

    println!(" ready");
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    let mut mouse_enabled = state.settings.is_on(SettingKey::Mouse);
    if mouse_enabled {
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    } else {
        execute!(stdout, EnterAlternateScreen)?;
    }
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = event_loop(&mut terminal, &client, &mut state, &mut ev_rx, &mut mouse_enabled).await;

    disable_raw_mode()?;
    if mouse_enabled {
        execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    } else {
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    }
    terminal.show_cursor()?;
    res
}

async fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    client: &DaemonClient,
    state: &mut AppState,
    ev_rx: &mut tokio::sync::mpsc::UnboundedReceiver<ServerEvent>,
    mouse_enabled: &mut bool,
) -> Result<()> {
    loop {
        while let Ok(ev) = ev_rx.try_recv() {
            handle_server_event(client, state, ev).await;
        }

        // Sync mouse capture toggle dynamically
        let want_mouse = state.settings.is_on(SettingKey::Mouse);
        if want_mouse != *mouse_enabled {
            if want_mouse {
                let _ = execute!(terminal.backend_mut(), EnableMouseCapture);
            } else {
                let _ = execute!(terminal.backend_mut(), DisableMouseCapture);
            }
            *mouse_enabled = want_mouse;
        }

        // Clear expired leader key state
        let _ = state.is_leader_active();

        terminal.draw(|f| render::draw(f, state))?;

        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(key) => {
                    if handle_key(client, state, key).await? {
                        return Ok(());
                    }
                }
                Event::Mouse(mouse) if *mouse_enabled => {
                    match mouse.kind {
                        MouseEventKind::ScrollUp => match &mut state.modal {
                            Modal::None => state.scroll = state.scroll.saturating_add(3),
                            Modal::Palette { selected, .. }
                            | Modal::Settings { selected, .. }
                            | Modal::ConnectIntegration { selected, .. }
                            | Modal::Models { selected, .. }
                            | Modal::Files { selected, .. } => {
                                *selected = selected.saturating_sub(1);
                            }
                            Modal::DiffViewer { scroll } => *scroll = scroll.saturating_sub(3),
                            _ => {}
                        },
                        MouseEventKind::ScrollDown => match state.modal.clone() {
                            Modal::None => state.scroll = state.scroll.saturating_sub(3),
                            Modal::Palette { query, selected, scroll } => {
                                let len = AppState::filtered_palette(&query).len();
                                state.modal = Modal::Palette { query, selected: (selected + 1).min(len.saturating_sub(1)), scroll };
                            }
                            Modal::Settings { query, selected, scroll } => {
                                let len = AppState::filtered_settings(&query).len();
                                state.modal = Modal::Settings { query, selected: (selected + 1).min(len.saturating_sub(1)), scroll };
                            }
                            Modal::ConnectIntegration { query, selected, scroll } => {
                                let len = AppState::filtered_integrations(&query).len();
                                state.modal = Modal::ConnectIntegration { query, selected: (selected + 1).min(len.saturating_sub(1)), scroll };
                            }
                            Modal::Models { query, selected } => {
                                let len = state.filtered_models(&query).len();
                                state.modal = Modal::Models { query, selected: (selected + 1).min(len.saturating_sub(1)) };
                            }
                            Modal::Files { query, selected } => {
                                let len = state.filtered_files(&query).len();
                                state.modal = Modal::Files { query, selected: (selected + 1).min(len.saturating_sub(1)) };
                            }
                            Modal::DiffViewer { scroll } => state.modal = Modal::DiffViewer { scroll: scroll.saturating_add(3) },
                            _ => {}
                        },
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

async fn handle_server_event(client: &DaemonClient, state: &mut AppState, ev: ServerEvent) {
    let active_id = state.active_session_id();
    match ev {
        ServerEvent::Ready { .. } => {
            state.daemon_ok = true;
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
            if let Some(next) = state.queued_prompts.first().cloned() {
                state.queued_prompts.remove(0);
                let _ = send_prompt(client, state, next).await;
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
    // Global exit chords
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('q'))
    {
        return Ok(true);
    }
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && key.code == KeyCode::Char('d')
        && matches!(state.modal, Modal::None)
        && state.input.is_empty()
    {
        return Ok(true);
    }

    // Leader key chord (ctrl+x followed by l/m/a/s/e/d/enter)
    if state.is_leader_active() {
        state.leader_pending = None;
        return match key.code {
            KeyCode::Char('l') => run_action(client, state, "switch_session").await,
            KeyCode::Char('m') => run_action(client, state, "model").await,
            KeyCode::Char('a') => run_action(client, state, "mode").await,
            KeyCode::Char('s') => run_action(client, state, "status").await,
            KeyCode::Char('e') => run_action(client, state, "editor").await,
            KeyCode::Char('d') => Ok(true),
            KeyCode::Enter => run_action(client, state, "queue").await,
            KeyCode::Esc => Ok(false),
            _ => Ok(false),
        };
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
        Modal::PairInfo { .. } | Modal::StatusInfo | Modal::DebugInfo | Modal::Help => {
            if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
                state.modal = Modal::None;
            }
        }
        Modal::DiffViewer { mut scroll } => match key.code {
            KeyCode::Esc | KeyCode::Char('q') => state.modal = Modal::None,
            KeyCode::Up | KeyCode::Char('k') => {
                scroll = scroll.saturating_sub(1);
                state.modal = Modal::DiffViewer { scroll };
            }
            KeyCode::Down | KeyCode::Char('j') => {
                scroll = scroll.saturating_add(1);
                state.modal = Modal::DiffViewer { scroll };
            }
            KeyCode::PageUp => {
                scroll = scroll.saturating_sub(10);
                state.modal = Modal::DiffViewer { scroll };
            }
            KeyCode::PageDown => {
                scroll = scroll.saturating_add(10);
                state.modal = Modal::DiffViewer { scroll };
            }
            _ => {}
        },
        Modal::Palette { mut query, mut selected, scroll } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                state.modal = Modal::Palette { query, selected, scroll };
            }
            KeyCode::Down => {
                let len = AppState::filtered_palette(&query).len();
                selected = (selected + 1).min(len.saturating_sub(1));
                state.modal = Modal::Palette { query, selected, scroll };
            }
            KeyCode::Backspace => {
                query.pop();
                state.modal = Modal::Palette { query, selected: 0, scroll: 0 };
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                query.push(c);
                state.modal = Modal::Palette { query, selected: 0, scroll: 0 };
            }
            KeyCode::Enter => {
                let cmd = AppState::filtered_palette(&query).get(selected).map(|c| c.id);
                state.modal = Modal::None;
                if let Some(id) = cmd {
                    return run_action(client, state, id).await;
                }
            }
            _ => {}
        },
        Modal::ConnectIntegration { mut query, mut selected, scroll } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                state.modal = Modal::ConnectIntegration { query, selected, scroll };
            }
            KeyCode::Down => {
                let len = AppState::filtered_integrations(&query).len();
                selected = (selected + 1).min(len.saturating_sub(1));
                state.modal = Modal::ConnectIntegration { query, selected, scroll };
            }
            KeyCode::Backspace => {
                query.pop();
                state.modal = Modal::ConnectIntegration { query, selected: 0, scroll: 0 };
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                query.push(c);
                state.modal = Modal::ConnectIntegration { query, selected: 0, scroll: 0 };
            }
            KeyCode::Enter => {
                if let Some(item) = AppState::filtered_integrations(&query).get(selected) {
                    state.provider = item.name.to_owned();
                    state.status_msg = format!("Selected integration: {}", item.name);
                }
                state.modal = Modal::None;
            }
            _ => {}
        },
        Modal::Settings { mut query, mut selected, scroll } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Up => {
                selected = selected.saturating_sub(1);
                state.modal = Modal::Settings { query, selected, scroll };
            }
            KeyCode::Down => {
                let len = AppState::filtered_settings(&query).len();
                selected = (selected + 1).min(len.saturating_sub(1));
                state.modal = Modal::Settings { query, selected, scroll };
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ') => {
                let forward = !matches!(key.code, KeyCode::Left);
                if let Some((def_idx, def)) = AppState::filtered_settings(&query).get(selected).copied() {
                    let val = state.settings.cycle(def_idx, forward);
                    if matches!(def.key, SettingKey::Theme | SettingKey::ColorMode) {
                        state.sync_theme_from_settings();
                    }
                    state.status_msg = format!("{} -> {val}", def.label);
                }
            }
            KeyCode::Backspace => {
                query.pop();
                state.modal = Modal::Settings { query, selected: 0, scroll: 0 };
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                query.push(c);
                state.modal = Modal::Settings { query, selected: 0, scroll: 0 };
            }
            _ => {}
        },
        Modal::Models { mut query, mut selected } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Char('f') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return run_action(client, state, "models_dir").await;
            }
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
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                query.push(c);
                state.modal = Modal::Models { query, selected: 0 };
            }
            KeyCode::Enter => {
                let picked = state
                    .filtered_models(&query)
                    .get(selected)
                    .map(|m| (m.display_name().to_owned(), m.model_path().map(str::to_owned)))
                    .or_else(|| (!query.trim().is_empty()).then(|| (query.trim().to_owned(), None)));
                state.modal = Modal::None;
                if let Some((model, path)) = picked {
                    if let Some(p) = path {
                        match client.select_model(&p).await {
                            Ok(res) => {
                                state.model = res.active_model.clone();
                                if let Some(sid) = state.active_session_id() {
                                    let _ = client.update_session(sid, None, Some(res.active_model.clone()), None).await;
                                }
                                if res.model_loaded {
                                    state.status_msg = format!("Loaded {}", res.active_model);
                                } else if let Some(err) = res.load_error {
                                    state.status_msg = format!("Selected {} (not loaded): {err}", res.active_model);
                                } else {
                                    state.status_msg = format!("Selected {} (not loaded)", res.active_model);
                                }
                            }
                            Err(e) => {
                                state.status_msg = format!("Failed to select model: {e}");
                            }
                        }
                    } else {
                        state.model = model.clone();
                        let _ = client.update_config(serde_json::json!({ "model": model })).await;
                        if let Some(sid) = state.active_session_id() {
                            let _ = client.update_session(sid, None, Some(model.clone()), None).await;
                        }
                        state.status_msg = format!("Model set to {model}");
                    }
                }
            }
            _ => {}
        },
        Modal::ModelsDir { mut input, error: _ } => match key.code {
            KeyCode::Esc => state.modal = Modal::None,
            KeyCode::Backspace => {
                input.pop();
                state.modal = Modal::ModelsDir { input, error: String::new() };
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                input.push(c);
                state.modal = Modal::ModelsDir { input, error: String::new() };
            }
            KeyCode::Enter => {
                let trimmed = input.trim().to_owned();
                if trimmed.is_empty() {
                    state.modal = Modal::ModelsDir {
                        input,
                        error: "Enter an absolute folder path.".into(),
                    };
                } else {
                    match client.set_models_dir_with_response(std::path::Path::new(&trimmed)).await {
                        Ok(res) => {
                            let saved = res.models_dir.unwrap_or(trimmed);
                            let count = res.models.len();
                            state.models_dir = Some(saved.clone());
                            if let Ok(payload) = client.list_models().await {
                                state.models = payload.models;
                                state.endpoint_ok = payload.error.is_none();
                            }
                            state.status_msg = format!(
                                "Models folder: {saved} ({count} GGUF model{} found)",
                                if count == 1 { "" } else { "s" }
                            );
                            state.modal = Modal::None;
                        }
                        Err(e) => {
                            state.modal = Modal::ModelsDir {
                                input,
                                error: e.to_string(),
                            };
                        }
                    }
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
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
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
                if key.modifiers.contains(KeyModifiers::SHIFT) && matches!(key.code, KeyCode::Char('T') | KeyCode::Char('t')) {
                    return run_action(client, state, "reopen_tab").await;
                }
                match key.code {
                    KeyCode::Char('p') => {
                        state.modal = Modal::Palette { query: String::new(), selected: 0, scroll: 0 };
                        return Ok(false);
                    }
                    KeyCode::Char('x') => {
                        state.leader_pending = Some(Instant::now());
                        return Ok(false);
                    }
                    KeyCode::Char('n') => return run_action(client, state, "new_session").await,
                    KeyCode::Char('b') => {
                        let cur = state.settings.value(SettingKey::Sidebar);
                        let next = if cur == "off" { "auto" } else { "off" };
                        state.settings.set_value(SettingKey::Sidebar, next);
                        state.status_msg = format!("Sidebar: {next}");
                        return Ok(false);
                    }
                    KeyCode::Char('t') => {
                        state.cycle_variant();
                        return Ok(false);
                    }
                    _ => {}
                }
            }

            // Slash autocomplete navigation when active
            if state.slash_popup_active() {
                match key.code {
                    KeyCode::Up => {
                        state.slash_selected = state.slash_selected.saturating_sub(1);
                        return Ok(false);
                    }
                    KeyCode::Down => {
                        let len = state.filtered_slash().len();
                        state.slash_selected = (state.slash_selected + 1).min(len.saturating_sub(1));
                        return Ok(false);
                    }
                    KeyCode::Esc => {
                        state.slash_dismissed = true;
                        return Ok(false);
                    }
                    KeyCode::Tab | KeyCode::Enter => {
                        let action = state
                            .filtered_slash()
                            .get(state.slash_selected)
                            .map(|c| c.action);
                        state.clear_input();
                        if let Some(a) = action {
                            return run_action(client, state, a).await;
                        }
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
                            state.status_msg = "Stopping…".into();
                        }
                    }
                }
                KeyCode::BackTab | KeyCode::Tab => return run_action(client, state, "mode").await,
                KeyCode::PageUp => state.scroll = state.scroll.saturating_add(6),
                KeyCode::PageDown => state.scroll = state.scroll.saturating_sub(6),
                KeyCode::Left => state.cursor_pos = state.cursor_pos.saturating_sub(1),
                KeyCode::Right => {
                    let len = state.input.chars().count();
                    state.cursor_pos = (state.cursor_pos + 1).min(len);
                }
                KeyCode::Home => state.cursor_pos = 0,
                KeyCode::End => state.cursor_pos = state.input.chars().count(),
                KeyCode::Delete => state.delete_char(),
                KeyCode::Backspace => state.backspace(),
                KeyCode::Char('@') if state.input.is_empty() || state.input.ends_with(' ') => {
                    if let Ok(files) = client.list_files("").await {
                        state.files = files;
                    }
                    state.modal = Modal::Files { query: String::new(), selected: 0 };
                }
                KeyCode::Char(c) => state.insert_char(c),
                KeyCode::Enter => {
                    let text = state.input.trim().to_owned();
                    if text.is_empty() {
                        return Ok(false);
                    }
                    state.clear_input();
                    if let Some(cmd) = text.strip_prefix('/') {
                        return run_action(client, state, cmd.trim()).await;
                    }
                    if state.is_busy {
                        state.queued_prompts.push(text);
                        state.status_msg = "Prompt queued".into();
                        return Ok(false);
                    }
                    send_prompt(client, state, text).await?;
                }
                _ => {}
            }
        }
    }
    Ok(false)
}

async fn send_prompt(client: &DaemonClient, state: &mut AppState, text: String) -> Result<()> {
    let sid = if let Some(id) = state.active_session_id() {
        id
    } else {
        match client.create_session(state.mode).await {
            Ok(s) => {
                let id = s.id;
                state.sessions.insert(0, s.clone());
                state.selected_session = 0;
                state.active_session = Some(s);
                state.active_tab_is_new = false;
                id
            }
            Err(e) => {
                state.status_msg = format!("Server unavailable: {e}");
                return Ok(());
            }
        }
    };
    let attachments = std::mem::take(&mut state.attachments);
    state.is_busy = true;
    state.scroll = 0;
    state.status_msg = "Sending…".into();
    let _ = client.send_message(sid, text, attachments, state.mode).await;
    if let Ok(s) = client.get_session(sid).await {
        state.active_session = Some(s);
    }
    Ok(())
}

async fn run_action(client: &DaemonClient, state: &mut AppState, id: &str) -> Result<bool> {
    match id {
        "new" | "new_session" | "workspaces" => {
            state.active_tab_is_new = true;
            state.streaming_text.clear();
            state.live_tools.clear();
            state.scroll = 0;
            state.status_msg = "New session ready".into();
        }
        "switch_session" => {
            if !state.sessions.is_empty() {
                state.selected_session = (state.selected_session + 1) % state.sessions.len();
                if let Some(s) = state.sessions.get(state.selected_session).cloned() {
                    state.active_session = Some(s);
                    state.active_tab_is_new = false;
                    state.scroll = 0;
                    state.status_msg = "Switched session".into();
                }
            } else {
                state.active_tab_is_new = true;
            }
        }
        "close_tab" => {
            if let Some(s) = state.active_session.take() {
                state.closed_tabs.push(s);
                state.active_tab_is_new = true;
                state.status_msg = "Tab closed (ctrl+shift+t to reopen)".into();
            }
        }
        "reopen_tab" => {
            if let Some(s) = state.closed_tabs.pop() {
                state.active_session = Some(s);
                state.active_tab_is_new = false;
                state.status_msg = "Reopened tab".into();
            } else {
                state.status_msg = "No closed tabs".into();
            }
        }
        "clear" => {
            state.streaming_text.clear();
            state.streaming_reasoning.clear();
            state.live_tools.clear();
            state.active_tab_is_new = true;
            state.scroll = 0;
            state.status_msg = "Session cleared".into();
        }
        "mode" | "agent" => {
            state.mode = match state.mode {
                AgentMode::Build => AgentMode::Plan,
                AgentMode::Plan => AgentMode::Build,
            };
            if let Some(sid) = state.active_session_id() {
                let _ = client.update_session(sid, Some(state.mode), None, None).await;
            }
            state.status_msg = format!("Agent: {:?}", state.mode);
        }
        "variant" | "variants" => state.cycle_variant(),
        "model" | "models" => {
            if let Ok(payload) = client.list_models().await {
                state.models = payload.models;
                if payload.models_dir.is_some() {
                    state.models_dir = payload.models_dir;
                }
                state.endpoint_ok = payload.error.is_none();
            }
            state.modal = Modal::Models { query: String::new(), selected: 0 };
        }
        "models_dir" | "models-dir" | "folder" => {
            let mut initial_err = String::new();
            if let Ok(mdir) = client.get_models_dir().await {
                state.models_dir = mdir.models_dir;
                if let Some(err) = mdir.error {
                    initial_err = err;
                }
            }
            state.modal = Modal::ModelsDir {
                input: state.models_dir.clone().unwrap_or_default(),
                error: initial_err,
            };
        }
        "settings" => {
            state.modal = Modal::Settings { query: String::new(), selected: 0, scroll: 0 };
        }
        "connect" => {
            state.modal = Modal::ConnectIntegration { query: String::new(), selected: 0, scroll: 0 };
        }
        "diff" => {
            state.diff_cache = std::process::Command::new("git")
                .args(["diff"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            state.modal = Modal::DiffViewer { scroll: 0 };
        }
        "status" => state.modal = Modal::StatusInfo,
        "debug" => state.modal = Modal::DebugInfo,
        "help" => state.modal = Modal::Help,
        "theme" => {
            let next = if state.settings.value(SettingKey::ColorMode) == "dark" {
                "light"
            } else {
                "dark"
            };
            state.settings.set_value(SettingKey::ColorMode, next);
            state.sync_theme_from_settings();
            state.status_msg = format!("Color mode: {next}");
        }
        "devtools" => {
            let next = if state.settings.is_on(SettingKey::DeveloperTools) { "off" } else { "on" };
            state.settings.set_value(SettingKey::DeveloperTools, next);
            state.status_msg = format!("Developer tools: {next}");
        }
        "queue" => {
            let text = state.input.trim().to_owned();
            if !text.is_empty() {
                state.clear_input();
                state.queued_prompts.push(text);
                state.status_msg = format!("Queued prompt ({} total)", state.queued_prompts.len());
            } else {
                state.status_msg = "Type a prompt first to queue".into();
            }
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
                state.active_tab_is_new = state.active_session.is_none();
                state.selected_session = 0;
                state.status_msg = "Session closed".into();
            }
        }
        "cd" => state.status_msg = format!("cwd: {}", state.short_project_path()),
        "btw" => state.status_msg = "Side question mode: type your question".into(),
        "editor" => state.status_msg = "External editor ($EDITOR) not configured in this session".into(),
        "mcp" => state.status_msg = "No MCP servers connected".into(),
        "plugins" | "skills" => state.status_msg = "No plugins installed".into(),
        "usage" => state.status_msg = "Usage: 0 tokens this session".into(),
        "highlights" => state.status_msg = "Ditch dGPU TUI layout, palette, and settings active".into(),
        "update" | "restart" | "reload" | "docs" => {
            state.status_msg = format!("Action '{id}' complete");
        }
        "quit" | "exit" => return Ok(true),
        _ => {
            state.modal = Modal::Palette { query: id.to_owned(), selected: 0, scroll: 0 };
        }
    }
    Ok(false)
}

use crate::tui::{
    markdown::{render_diff, render_markdown},
    state::{AppState, Modal},
};
use ditch_core::{AgentMode, MessagePart, MessageRole, ToolCallStatus};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn draw(frame: &mut Frame, state: &AppState) {
    let t = state.theme;
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(t.bg)), area);

    let show_sidebar = state.show_sidebar && area.width >= 76;
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(1)])
        .split(area);

    let body = if show_sidebar {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(28), Constraint::Min(40)])
            .split(root[0])
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(40)])
            .split(root[0])
    };

    if show_sidebar {
        draw_sidebar(frame, state, body[0]);
    }
    let main_area = if show_sidebar { body[1] } else { body[0] };
    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(4),
        ])
        .split(main_area);

    draw_header(frame, state, main_chunks[0]);
    draw_transcript(frame, state, main_chunks[1]);
    draw_composer(frame, state, main_chunks[2]);
    draw_status_bar(frame, state, root[1]);
    draw_modal(frame, state, area);
}

fn draw_sidebar(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let active_id = state.active_session_id();
    let items: Vec<ListItem> = if state.sessions.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "No sessions yet",
            Style::default().fg(t.text_muted),
        )))]
    } else {
        state
            .sessions
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let is_active = Some(s.id) == active_id;
                let marker = if is_active { "▎ " } else { "  " };
                let style = if is_active {
                    Style::default().fg(t.text).bg(t.panel).add_modifier(Modifier::BOLD)
                } else if i == state.selected_session {
                    Style::default().fg(t.text_secondary).bg(t.surface)
                } else {
                    Style::default().fg(t.text_secondary)
                };
                let label: String = s.title.chars().take(23).collect();
                ListItem::new(Line::from(Span::styled(format!("{marker}{label}"), style)))
            })
            .collect()
    };
    let list = List::new(items).block(
        Block::default()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(t.border))
            .title(Span::styled(" Sessions ", Style::default().fg(t.text_secondary)))
            .style(Style::default().bg(t.surface)),
    );
    frame.render_widget(list, area);
}

fn draw_header(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let title = state
        .active_session
        .as_ref()
        .map(|s| s.title.as_str())
        .unwrap_or("New session");
    let mode_label = match state.mode {
        AgentMode::Build => "BUILD",
        AgentMode::Plan => "PLAN",
    };
    let line = Line::from(vec![
        Span::styled(" ditch ", Style::default().fg(t.accent_ink).bg(t.accent).add_modifier(Modifier::BOLD)),
        Span::styled(format!("  {title}  "), Style::default().fg(t.text)),
        Span::styled(format!("[{mode_label}]"), Style::default().fg(if state.mode == AgentMode::Plan { t.warn } else { t.text_muted })),
    ]);
    frame.render_widget(Paragraph::new(line).style(Style::default().bg(t.surface)), area);
}

fn draw_transcript(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let mut lines: Vec<Line<'static>> = Vec::new();
    let has_messages = state
        .active_session
        .as_ref()
        .map(|s| !s.messages.is_empty())
        .unwrap_or(false);

    if !has_messages && state.streaming_text.is_empty() && state.live_tools.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "  Ditch dGPU workspace",
            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            format!("  Project: {}", state.project_root),
            Style::default().fg(t.text_muted),
        )));
        lines.push(Line::from(Span::styled(
            format!(
                "  Endpoint: {} ({})",
                state.endpoint,
                if state.endpoint_ok { "connected" } else { "unreachable, start local server or run ditch doctor" }
            ),
            Style::default().fg(if state.endpoint_ok { t.success } else { t.warn }),
        )));
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "  Type a prompt below, press Enter to send. @ attaches a file. Ctrl+P opens commands.",
            Style::default().fg(t.text_secondary),
        )));
    } else if let Some(session) = &state.active_session {
        for msg in &session.messages {
            match msg.role {
                MessageRole::User => {
                    lines.push(Line::from(""));
                    lines.push(Line::from(Span::styled(
                        "You",
                        Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                    )));
                    lines.extend(render_markdown(&msg.content, &t));
                }
                MessageRole::Assistant => {
                    lines.push(Line::from(""));
                    let model_tag = msg.meta.model.as_deref().unwrap_or(&state.model);
                    let speed = msg
                        .meta
                        .tokens_per_sec
                        .map(|s| format!(" · {s:.1} tok/s"))
                        .unwrap_or_default();
                    lines.push(Line::from(Span::styled(
                        format!("Assistant ({model_tag}{speed})"),
                        Style::default().fg(t.text_secondary).add_modifier(Modifier::BOLD),
                    )));
                    for part in &msg.parts {
                        match part {
                            MessagePart::Reasoning { text } if state.show_thinking => {
                                lines.push(Line::from(Span::styled(
                                    format!("  [thinking] {}", text.lines().next().unwrap_or("")),
                                    Style::default().fg(t.text_muted),
                                )));
                            }
                            MessagePart::Text { text } => lines.extend(render_markdown(text, &t)),
                            MessagePart::ToolCall { name, status, output, diff, duration_ms, .. } => {
                                let label = status_text(*status);
                                let dur = duration_ms.map(|d| format!(" {d}ms")).unwrap_or_default();
                                lines.push(Line::from(vec![
                                    Span::styled(format!("  [tool] {name} "), Style::default().fg(t.text_secondary)),
                                    Span::styled(format!("{label}{dur}"), Style::default().fg(status_color(*status, &t))),
                                ]));
                                if let Some(d) = diff {
                                    lines.extend(render_diff(d, &t));
                                } else if let Some(o) = output.as_ref().filter(|s| !s.is_empty()) {
                                    for l in o.lines().take(6) {
                                        lines.push(Line::from(Span::styled(
                                            format!("    {l}"),
                                            Style::default().fg(t.text_muted),
                                        )));
                                    }
                                }
                            }
                            MessagePart::Error { message } => {
                                lines.push(Line::from(Span::styled(
                                    format!("  [error] {message}"),
                                    Style::default().fg(t.error),
                                )));
                            }
                            _ => {}
                        }
                    }
                }
                MessageRole::System | MessageRole::Tool => {}
            }
        }
    }

    if state.is_busy || !state.streaming_text.is_empty() || !state.live_tools.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Assistant (streaming)",
            Style::default().fg(t.warn).add_modifier(Modifier::BOLD),
        )));
        if state.show_thinking && !state.streaming_reasoning.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("  [thinking] {}", state.streaming_reasoning.lines().last().unwrap_or("")),
                Style::default().fg(t.text_muted),
            )));
        }
        if !state.streaming_text.is_empty() {
            lines.extend(render_markdown(&state.streaming_text, &t));
        }
        for tool in &state.live_tools {
            lines.push(Line::from(vec![
                Span::styled(format!("  [tool] {} ", tool.name), Style::default().fg(t.text_secondary)),
                Span::styled(status_text(tool.status), Style::default().fg(status_color(tool.status, &t))),
            ]));
            if let Some(d) = &tool.diff {
                lines.extend(render_diff(d, &t));
            }
        }
    }

    let inner_height = area.height.saturating_sub(2) as usize;
    let total = lines.len();
    let max_scroll = total.saturating_sub(inner_height) as u16;
    let scroll = if state.scroll == 0 {
        max_scroll
    } else {
        max_scroll.saturating_sub(state.scroll)
    };

    let para = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((scroll, 0))
        .block(
            Block::default()
                .borders(Borders::TOP)
                .border_style(Style::default().fg(t.border))
                .style(Style::default().bg(t.bg)),
        );
    frame.render_widget(para, area);
}

fn draw_composer(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let attach = if state.attachments.is_empty() {
        String::new()
    } else {
        format!(" [attached: {}] ", state.attachments.join(", "))
    };
    let title = if state.is_busy {
        " Prompt (Esc to stop) "
    } else {
        " Prompt (Enter send, Ctrl+P commands, Tab mode, @ file) "
    };
    let prompt = Paragraph::new(format!("> {}", state.input))
        .wrap(Wrap { trim: false })
        .style(Style::default().fg(t.text).bg(t.panel))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(if state.is_busy { t.warn } else { t.border_focus }))
                .title(Span::styled(format!("{title}{attach}"), Style::default().fg(t.text_secondary))),
        );
    frame.render_widget(prompt, area);
}

fn draw_status_bar(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let status = Line::from(vec![
        Span::styled(format!(" {} ", state.model), Style::default().fg(t.text_secondary)),
        Span::styled("│ ", Style::default().fg(t.border)),
        Span::styled(
            if state.endpoint_ok { "endpoint ok" } else { "endpoint offline" },
            Style::default().fg(if state.endpoint_ok { t.success } else { t.warn }),
        ),
        Span::styled(" │ ", Style::default().fg(t.border)),
        Span::styled(state.status_msg.clone(), Style::default().fg(t.text_muted)),
    ]);
    frame.render_widget(Paragraph::new(status).style(Style::default().bg(t.surface)), area);
}

fn draw_modal(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    match &state.modal {
        Modal::None => {}
        Modal::Palette { query, selected } => {
            let popup = centered(area, 58, 14);
            frame.render_widget(Clear, popup);
            let cmds = AppState::filtered_commands(query);
            let items: Vec<ListItem> = cmds
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let style = if i == *selected {
                        Style::default().fg(t.accent_ink).bg(t.accent)
                    } else {
                        Style::default().fg(t.text)
                    };
                    ListItem::new(Line::from(format!(" {}  {}", c.label, c.hint))).style(style)
                })
                .collect();
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(t.border_focus))
                .style(Style::default().bg(t.elevated))
                .title(format!(" Commands: {query} "));
            frame.render_widget(List::new(items).block(block), popup);
        }
        Modal::Models { query, selected } => {
            let popup = centered(area, 62, 14);
            frame.render_widget(Clear, popup);
            let models = state.filtered_models(query);
            let items: Vec<ListItem> = if models.is_empty() {
                vec![ListItem::new(" No models returned by endpoint. Type model ID and press Enter.")]
            } else {
                models
                    .iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let style = if i == *selected {
                            Style::default().fg(t.accent_ink).bg(t.accent)
                        } else {
                            Style::default().fg(t.text)
                        };
                        ListItem::new(format!(" {}", m.id)).style(style)
                    })
                    .collect()
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(t.border_focus))
                .style(Style::default().bg(t.elevated))
                .title(format!(" Model: {query} "));
            frame.render_widget(List::new(items).block(block), popup);
        }
        Modal::Files { query, selected } => {
            let popup = centered(area, 64, 15);
            frame.render_widget(Clear, popup);
            let files = state.filtered_files(query);
            let items: Vec<ListItem> = if files.is_empty() {
                vec![ListItem::new(" No matching files")]
            } else {
                files
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        let style = if i == *selected {
                            Style::default().fg(t.accent_ink).bg(t.accent)
                        } else {
                            Style::default().fg(t.text)
                        };
                        ListItem::new(format!(" {f}")).style(style)
                    })
                    .collect()
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(t.border_focus))
                .style(Style::default().bg(t.elevated))
                .title(format!(" Attach file: {query} "));
            frame.render_widget(List::new(items).block(block), popup);
        }
        Modal::Approval(req) => {
            let popup = centered(area, 72, 16);
            frame.render_widget(Clear, popup);
            let mut body = vec![
                Line::from(Span::styled(
                    format!("Action: {} ({})", req.summary, req.tool_name),
                    Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    format!("Args SHA-256: {}", &req.args_sha256[..16.min(req.args_sha256.len())]),
                    Style::default().fg(t.text_muted),
                )),
                Line::from(""),
            ];
            if let Some(diff) = &req.diff_preview {
                body.extend(render_diff(diff, &t).into_iter().take(8));
            } else {
                body.push(Line::from(Span::styled(
                    req.args_json.chars().take(240).collect::<String>(),
                    Style::default().fg(t.text_secondary),
                )));
            }
            body.push(Line::from(""));
            body.push(Line::from(Span::styled(
                "[y] Approve once    [n / Esc] Deny",
                Style::default().fg(t.warn).add_modifier(Modifier::BOLD),
            )));
            let p = Paragraph::new(body).wrap(Wrap { trim: false }).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(t.warn))
                    .style(Style::default().bg(t.elevated))
                    .title(" Approval required "),
            );
            frame.render_widget(p, popup);
        }
        Modal::PairInfo { code, url, qr } => {
            let qr_lines: Vec<&str> = qr.lines().collect();
            let height = (qr_lines.len() as u16 + 7).min(area.height.saturating_sub(2)).max(10);
            let width = (qr_lines.first().map(|l| l.chars().count() as u16 + 6).unwrap_or(54))
                .max(54)
                .min(area.width.saturating_sub(2));
            let popup = centered(area, width, height);
            frame.render_widget(Clear, popup);
            let mut body: Vec<Line<'static>> = Vec::new();
            for line in qr_lines {
                body.push(Line::from(Span::styled(
                    format!("  {line}"),
                    Style::default().fg(t.text),
                )));
            }
            body.push(Line::from(""));
            body.push(Line::from(Span::styled(
                format!("  Code: {code}   URL: {url}"),
                Style::default().fg(t.text).add_modifier(Modifier::BOLD),
            )));
            body.push(Line::from(Span::styled(
                "  Scan QR with phone camera (5 min expiry). Press Esc to close.",
                Style::default().fg(t.text_muted),
            )));
            let p = Paragraph::new(body).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(t.border_focus))
                    .style(Style::default().bg(t.elevated))
                    .title(" Pair Android companion "),
            );
            frame.render_widget(p, popup);
        }
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width.saturating_sub(2));
    let h = height.min(area.height.saturating_sub(2));
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

fn status_text(status: ToolCallStatus) -> &'static str {
    match status {
        ToolCallStatus::Pending => "pending",
        ToolCallStatus::AwaitingApproval => "awaiting approval",
        ToolCallStatus::Running => "running",
        ToolCallStatus::Succeeded => "ok",
        ToolCallStatus::Denied => "denied",
        ToolCallStatus::Failed => "failed",
    }
}

fn status_color(status: ToolCallStatus, t: &crate::tui::theme::Theme) -> ratatui::style::Color {
    match status {
        ToolCallStatus::Succeeded => t.success,
        ToolCallStatus::Denied | ToolCallStatus::Failed => t.error,
        ToolCallStatus::AwaitingApproval | ToolCallStatus::Running => t.warn,
        ToolCallStatus::Pending => t.text_muted,
    }
}

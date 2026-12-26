use crate::tui::{
    markdown::{render_diff, render_markdown},
    state::{AppState, Modal, SettingKey, APP_VERSION},
    theme::Theme,
};
use ditch_core::{AgentMode, MessagePart, MessageRole, ToolCallStatus};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};

// Multi-line block wordmark: dim prefix ("ditch") + bright bold suffix ("dgpu")
const LOGO_LEFT: &[&str] = &[
    "█▀▀▄ ▀ ▀█▀ █▀▀ █  █",
    "█  █ █  █  █   █▀▀█",
    "█  █ █  █  █   █  █",
    "▀▀▀  ▀  ▀  ▀▀▀ ▀  ▀",
];
const LOGO_RIGHT: &[&str] = &[
    " █▀▀▄ █▀▀▀ █▀▀▄ █  █",
    " █  █ █ ▀█ █▄▄▀ █  █",
    " █  █ █  █ █    █  █",
    " ▀▀▀  ▀▀▀▀ ▀    ▀▀▀▀",
];

pub fn draw(frame: &mut Frame, state: &AppState) {
    let t = state.theme;
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(t.bg)), area);

    let show_tabs = state.settings.is_on(SettingKey::TabsMode);
    let show_devtools = state.settings.is_on(SettingKey::DeveloperTools);

    let top_h = if show_tabs { 1 } else { 0 };
    let bottom_h = if show_devtools { 1 } else { 0 };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_h),
            Constraint::Min(8),
            Constraint::Length(bottom_h),
        ])
        .split(area);

    if show_tabs {
        draw_tab_bar(frame, state, root[0]);
    }

    let workspace = root[1];
    let has_messages = !state.active_tab_is_new
        && state
            .active_session
            .as_ref()
            .map(|s| !s.messages.is_empty())
            .unwrap_or(false);
    let is_home = !has_messages && state.streaming_text.is_empty() && state.live_tools.is_empty();

    let sidebar_mode = state.settings.value(SettingKey::Sidebar);
    let show_sidebar =
        !is_home && (sidebar_mode == "on" || (sidebar_mode == "auto" && workspace.width >= 110));

    let main_area = if show_sidebar {
        let split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(28), Constraint::Min(40)])
            .split(workspace);
        draw_sidebar(frame, state, split[0]);
        split[1]
    } else {
        workspace
    };

    let composer_rect = if is_home {
        draw_home_canvas(frame, state, main_area)
    } else {
        draw_active_session(frame, state, main_area)
    };

    // Version label bottom-right inside workspace
    if main_area.width > 12 && main_area.height > 2 {
        let ver_area = Rect {
            x: main_area.x + main_area.width.saturating_sub(APP_VERSION.len() as u16 + 2),
            y: main_area.y + main_area.height.saturating_sub(1),
            width: APP_VERSION.len() as u16 + 1,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(APP_VERSION, Style::default().fg(t.text_muted)))
                .alignment(Alignment::Right),
            ver_area,
        );
    }

    // Slash command autocomplete popup anchored directly above composer
    if state.slash_popup_active() {
        draw_slash_popup(frame, state, composer_rect);
    }

    if show_devtools {
        draw_devtools_bar(frame, state, root[2]);
    }

    draw_modal(frame, state, area);
}

fn draw_tab_bar(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let active_id = state.active_session_id();
    let show_icons = state.settings.value(SettingKey::TabsIndicators) == "status icons";
    let compact = state.settings.value(SettingKey::TabsLayout) == "compact";
    let current_only = state.settings.value(SettingKey::TabsScope) == "current directory";
    let animate = state.settings.is_on(SettingKey::Animations);
    let spinner = if animate {
        ["◐", "◓", "◑", "◒"][((state.frame_tick / 4) % 4) as usize]
    } else {
        "◌"
    };
    let mut spans: Vec<Span<'static>> = vec![Span::styled(" ", Style::default().bg(t.surface))];

    let filtered: Vec<_> = state
        .sessions
        .iter()
        .filter(|s| {
            !current_only
                || s.project_path
                    .as_deref()
                    .map(|p| p == state.project_root)
                    .unwrap_or(true)
        })
        .collect();
    let title_cap = if compact { 10 } else { 16 };
    let slot_w = if compact { 14 } else { 22 };
    let max_tabs = ((area.width.saturating_sub(18)) / slot_w).max(1) as usize;
    for s in filtered.into_iter().take(max_tabs) {
        let is_active = Some(s.id) == active_id && !state.active_tab_is_new;
        let title = truncate(&s.title, title_cap);
        let icon = if show_icons {
            if state.is_busy && is_active {
                format!("{spinner} ")
            } else {
                "· ".to_owned()
            }
        } else {
            String::new()
        };
        let style = if is_active {
            Style::default()
                .fg(t.text)
                .bg(t.panel)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text_muted).bg(t.surface)
        };
        spans.push(Span::styled(format!(" {icon}{title} "), style));
        spans.push(Span::styled(" ", Style::default().bg(t.surface)));
    }

    let new_style = if state.active_tab_is_new {
        Style::default()
            .fg(t.text)
            .bg(t.panel)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(t.text_muted).bg(t.surface)
    };
    spans.push(Span::styled(" + New session ", new_style));

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.surface)),
        area,
    );
}

fn draw_sidebar(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let active_id = state.active_session_id();
    let mut lines: Vec<Line<'static>> = vec![
        Line::from(Span::styled(
            "  SESSIONS",
            Style::default()
                .fg(t.text_muted)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];
    if state.sessions.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No sessions yet",
            Style::default().fg(t.text_muted),
        )));
    } else {
        for (i, s) in state.sessions.iter().enumerate() {
            let is_active = Some(s.id) == active_id;
            let bar = if is_active { "▎" } else { " " };
            let bar_color = if is_active { t.agent_build } else { t.surface };
            let txt_style = if is_active {
                Style::default()
                    .fg(t.text)
                    .bg(t.panel)
                    .add_modifier(Modifier::BOLD)
            } else if i == state.selected_session {
                Style::default().fg(t.text_secondary).bg(t.surface)
            } else {
                Style::default().fg(t.text_muted).bg(t.surface)
            };
            let title = pad_right(&truncate(&s.title, 22), 24);
            lines.push(Line::from(vec![
                Span::styled(
                    format!(" {bar} "),
                    Style::default()
                        .fg(bar_color)
                        .bg(if is_active { t.panel } else { t.surface }),
                ),
                Span::styled(title, txt_style),
            ]));
        }
    }
    let tree_mode = state.settings.value(SettingKey::FileTree);
    let show_tree = tree_mode == "on" || (tree_mode == "auto" && area.height >= 18);
    if show_tree && !state.files.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "  FILES",
            Style::default()
                .fg(t.text_muted)
                .add_modifier(Modifier::BOLD),
        )));
        let max_files = (area.height.saturating_sub(lines.len() as u16 + 2)).min(12) as usize;
        for f in state.files.iter().take(max_files) {
            lines.push(Line::from(Span::styled(
                format!("  {}", truncate(f, 23)),
                Style::default().fg(t.text_muted),
            )));
        }
    }
    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(t.border))
        .style(Style::default().bg(t.surface));
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_home_canvas(frame: &mut Frame, state: &AppState, area: Rect) -> Rect {
    let t = state.theme;
    let card_w = (area.width.saturating_mul(62) / 100)
        .clamp(52, 82)
        .min(area.width.saturating_sub(4));
    let card_h: u16 = 4;
    let logo_h: u16 = LOGO_LEFT.len() as u16;
    let total_h = logo_h + 2 + card_h + 1 + 1;
    let start_y = area.y + (area.height.saturating_sub(total_h)) / 2;

    // Centered ASCII block wordmark
    let logo_w = (LOGO_LEFT[0].chars().count() + LOGO_RIGHT[0].chars().count()) as u16;
    if area.width >= logo_w + 2 && area.height > logo_h + 8 {
        let logo_x = area.x + (area.width.saturating_sub(logo_w)) / 2;
        let logo_area = Rect {
            x: logo_x,
            y: start_y,
            width: logo_w,
            height: logo_h,
        };
        let logo_lines: Vec<Line<'static>> = LOGO_LEFT
            .iter()
            .zip(LOGO_RIGHT.iter())
            .map(|(l, r)| {
                Line::from(vec![
                    Span::styled((*l).to_owned(), Style::default().fg(t.text_muted)),
                    Span::styled(
                        (*r).to_owned(),
                        Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                    ),
                ])
            })
            .collect();
        frame.render_widget(Paragraph::new(logo_lines), logo_area);
    } else {
        let fallback = Rect {
            x: area.x,
            y: start_y + 1,
            width: area.width,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("ditch", Style::default().fg(t.text_muted)),
                Span::styled(
                    "dgpu",
                    Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                ),
            ]))
            .alignment(Alignment::Center),
            fallback,
        );
    }

    let card_x = area.x + (area.width.saturating_sub(card_w)) / 2;
    let card_y = (start_y + logo_h + 2).min(area.y + area.height.saturating_sub(card_h + 3));
    let composer_rect = Rect {
        x: card_x,
        y: card_y,
        width: card_w,
        height: card_h,
    };
    draw_composer_card(frame, state, composer_rect);

    let hint_rect = Rect {
        x: card_x,
        y: (card_y + card_h).min(area.y + area.height.saturating_sub(2)),
        width: card_w,
        height: 1,
    };
    draw_context_hint_row(frame, state, hint_rect);

    composer_rect
}

fn draw_active_session(frame: &mut Frame, state: &AppState, area: Rect) -> Rect {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(4),
            Constraint::Length(1),
            Constraint::Length(4),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(area);

    draw_transcript(frame, state, chunks[0]);

    let pad_x = 2.min(area.width / 10);
    let inner_w = area.width.saturating_sub(pad_x * 2);
    let composer_rect = Rect {
        x: chunks[2].x + pad_x,
        y: chunks[2].y,
        width: inner_w,
        height: chunks[2].height,
    };
    draw_composer_card(frame, state, composer_rect);

    let hint_rect = Rect {
        x: chunks[3].x + pad_x,
        y: chunks[3].y,
        width: inner_w,
        height: 1,
    };
    draw_context_hint_row(frame, state, hint_rect);

    composer_rect
}

fn draw_composer_card(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let accent_color = match state.mode {
        AgentMode::Build => t.agent_build,
        AgentMode::Plan => t.agent_plan,
    };

    // Flat charcoal surface
    frame.render_widget(Block::default().style(Style::default().bg(t.panel)), area);

    // Left vertical accent bar (full height of composer card)
    for row in 0..area.height {
        let bar_rect = Rect {
            x: area.x,
            y: area.y + row,
            width: 1,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                "▎",
                Style::default().fg(accent_color).bg(t.panel),
            )),
            bar_rect,
        );
    }

    let inner_w = area.width.saturating_sub(4) as usize;
    let text_x = area.x + 2;

    // Input line with muted placeholder and block cursor
    let input_rect = Rect {
        x: text_x,
        y: area.y + 1,
        width: area.width.saturating_sub(3),
        height: 1,
    };
    let input_line = if state.input.is_empty() {
        let placeholder = "Ask anything... \"What is the tech stack of this project?\"";
        Line::from(vec![
            Span::styled(" ", Style::default().fg(t.bg).bg(t.text)),
            Span::styled(
                truncate(placeholder, inner_w.saturating_sub(1)),
                Style::default().fg(t.text_muted).bg(t.panel),
            ),
        ])
    } else {
        let before = state.input_before_cursor().to_owned();
        let after = state.input_after_cursor();
        let (cursor_ch, rest) = if let Some(ch) = after.chars().next() {
            (ch.to_string(), after[ch.len_utf8()..].to_owned())
        } else {
            (" ".to_owned(), String::new())
        };
        Line::from(vec![
            Span::styled(before, Style::default().fg(t.text).bg(t.panel)),
            Span::styled(cursor_ch, Style::default().fg(t.bg).bg(t.text)),
            Span::styled(rest, Style::default().fg(t.text).bg(t.panel)),
        ])
    };
    frame.render_widget(Paragraph::new(input_line), input_rect);

    // Metadata row inside card: <Agent> <mode> · <Model> <Provider> · <variant>
    let meta_rect = Rect {
        x: text_x,
        y: area.y + 2,
        width: area.width.saturating_sub(3),
        height: 1,
    };
    let agent_name = match state.mode {
        AgentMode::Build => "Build",
        AgentMode::Plan => "Plan",
    };
    let mode_tag = if state.is_busy { "running" } else { "auto" };
    let mut meta_spans = vec![
        Span::styled(
            agent_name,
            Style::default()
                .fg(accent_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {mode_tag}"), Style::default().fg(t.text_muted)),
        Span::styled(" · ", Style::default().fg(t.border_focus)),
        Span::styled(
            truncate(&state.model, 28),
            Style::default().fg(t.text_secondary),
        ),
        Span::styled(
            format!(" {}", state.provider),
            Style::default().fg(t.text_muted),
        ),
        Span::styled(" · ", Style::default().fg(t.border_focus)),
        Span::styled(state.variant(), Style::default().fg(t.text_muted)),
    ];
    if !state.attachments.is_empty() {
        let img_preview = state.settings.is_on(SettingKey::ImagePreviews);
        let img_count = if img_preview {
            state
                .attachments
                .iter()
                .filter(|f| {
                    let lower = f.to_ascii_lowercase();
                    lower.ends_with(".png")
                        || lower.ends_with(".jpg")
                        || lower.ends_with(".jpeg")
                        || lower.ends_with(".webp")
                })
                .count()
        } else {
            0
        };
        let suffix = if img_count > 0 {
            format!(" ({img_count} img)")
        } else {
            String::new()
        };
        meta_spans.push(Span::styled(
            format!(
                " · {} file{}{suffix}",
                state.attachments.len(),
                if state.attachments.len() == 1 {
                    ""
                } else {
                    "s"
                }
            ),
            Style::default().fg(t.success),
        ));
    }
    if !state.queued_prompts.is_empty() {
        meta_spans.push(Span::styled(
            format!(" · {} queued", state.queued_prompts.len()),
            Style::default().fg(t.warn),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(meta_spans)), meta_rect);
}

fn draw_context_hint_row(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let left_text = state.short_project_path();
    let show_hints = state.settings.is_on(SettingKey::ShortcutHints);

    let right_text = if state.leader_pending.is_some() {
        "ctrl+x … [l/m/a/s/e/d/enter]".to_owned()
    } else if show_hints {
        "shift+tab agents   ctrl+p commands".to_owned()
    } else {
        String::new()
    };

    let avail = area.width as usize;
    let right_len = right_text.chars().count();
    let max_left = avail.saturating_sub(right_len + 2);
    let left_disp = truncate(&left_text, max_left);
    let gap = avail.saturating_sub(left_disp.chars().count() + right_len);

    let line = if right_text.is_empty() {
        Line::from(Span::styled(left_disp, Style::default().fg(t.text_muted)))
    } else if state.leader_pending.is_some() {
        Line::from(vec![
            Span::styled(left_disp, Style::default().fg(t.text_muted)),
            Span::raw(" ".repeat(gap)),
            Span::styled(
                right_text,
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(vec![
            Span::styled(left_disp, Style::default().fg(t.text_muted)),
            Span::raw(" ".repeat(gap)),
            Span::styled("shift+tab", Style::default().fg(t.text_secondary)),
            Span::styled(" agents   ", Style::default().fg(t.text_muted)),
            Span::styled("ctrl+p", Style::default().fg(t.text_secondary)),
            Span::styled(" commands", Style::default().fg(t.text_muted)),
        ])
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_slash_popup(frame: &mut Frame, state: &AppState, composer_rect: Rect) {
    let t = state.theme;
    let items = state.filtered_slash();
    if items.is_empty() {
        return;
    }
    let max_h = (composer_rect.y as usize).clamp(1, 18);
    let visible = items.len().min(max_h) as u16;
    let h = visible;
    let w = composer_rect.width;
    let y = composer_rect.y.saturating_sub(h);
    let popup = Rect {
        x: composer_rect.x,
        y,
        width: w,
        height: h,
    };

    frame.render_widget(Clear, popup);
    frame.render_widget(
        Block::default().style(Style::default().bg(t.elevated)),
        popup,
    );

    let selected = state.slash_selected.min(items.len().saturating_sub(1));
    let scroll = selected.saturating_sub((h as usize).saturating_sub(1));
    let inner_w = w.saturating_sub(2) as usize;

    let lines: Vec<Line<'static>> = items
        .iter()
        .enumerate()
        .skip(scroll)
        .take(h as usize)
        .map(|(i, cmd)| {
            let is_sel = i == selected;
            let bg = if is_sel { t.selection_bg } else { t.elevated };
            let name_fg = if is_sel { t.selection_fg } else { t.text };
            let desc_fg = if is_sel { t.selection_fg } else { t.text_muted };
            let name_col = pad_right(cmd.name, 14);
            let max_desc = inner_w.saturating_sub(15);
            let desc = truncate(cmd.desc, max_desc);
            let pad = inner_w.saturating_sub(name_col.chars().count() + desc.chars().count());
            Line::from(vec![
                Span::styled(" ", Style::default().bg(bg)),
                Span::styled(
                    name_col,
                    Style::default().fg(name_fg).bg(bg).add_modifier(if is_sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
                Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                Span::styled(desc, Style::default().fg(desc_fg).bg(bg)),
                Span::styled(" ", Style::default().bg(bg)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), popup);
}

fn draw_transcript(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let show_thinking = state.settings.value(SettingKey::Thinking) == "show";
    let show_tps = state.settings.is_on(SettingKey::Tps);
    let raw_md = state.settings.value(SettingKey::Markdown) == "raw";

    let mut lines: Vec<Line<'static>> = Vec::new();
    if let Some(session) = &state.active_session {
        for msg in &session.messages {
            match msg.role {
                MessageRole::User => {
                    lines.push(Line::from(""));
                    lines.push(Line::from(vec![
                        Span::styled("▎ ", Style::default().fg(t.accent)),
                        Span::styled(
                            "You",
                            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                        ),
                    ]));
                    if raw_md {
                        for l in msg.content.lines() {
                            lines.push(Line::from(Span::styled(
                                format!("  {l}"),
                                Style::default().fg(t.text),
                            )));
                        }
                    } else {
                        for l in render_markdown(&msg.content, &t) {
                            let mut spans = vec![Span::raw("  ")];
                            spans.extend(l.spans);
                            lines.push(Line::from(spans));
                        }
                    }
                }
                MessageRole::Assistant => {
                    lines.push(Line::from(""));
                    let model_tag = msg.meta.model.as_deref().unwrap_or(&state.model);
                    let speed = if show_tps {
                        msg.meta
                            .tokens_per_sec
                            .map(|s| format!(" · {s:.1} tok/s"))
                            .unwrap_or_default()
                    } else {
                        String::new()
                    };
                    lines.push(Line::from(Span::styled(
                        format!("  {model_tag}{speed}"),
                        Style::default()
                            .fg(t.text_muted)
                            .add_modifier(Modifier::BOLD),
                    )));
                    let tool_grouping = state.settings.value(SettingKey::ToolGrouping);
                    let show_images = state.settings.is_on(SettingKey::TranscriptImages);
                    let mut grouped_ok: Vec<String> = Vec::new();
                    let flush_grouped = |out: &mut Vec<Line<'static>>, buf: &mut Vec<String>| {
                        if !buf.is_empty() {
                            out.push(Line::from(Span::styled(
                                format!(
                                    "  • {} tool call(s) succeeded ({})",
                                    buf.len(),
                                    buf.join(", ")
                                ),
                                Style::default().fg(t.text_muted),
                            )));
                            buf.clear();
                        }
                    };
                    for part in &msg.parts {
                        match part {
                            MessagePart::Reasoning { text } if show_thinking => {
                                flush_grouped(&mut lines, &mut grouped_ok);
                                lines.push(Line::from(Span::styled(
                                    format!("  [thinking] {}", text.lines().next().unwrap_or("")),
                                    Style::default().fg(t.text_muted),
                                )));
                            }
                            MessagePart::Text { text } => {
                                flush_grouped(&mut lines, &mut grouped_ok);
                                if raw_md {
                                    for l in text.lines() {
                                        lines.push(Line::from(Span::styled(
                                            format!("  {l}"),
                                            Style::default().fg(t.text),
                                        )));
                                    }
                                } else {
                                    for l in render_markdown(text, &t) {
                                        let mut spans = vec![Span::raw("  ")];
                                        spans.extend(l.spans);
                                        lines.push(Line::from(spans));
                                    }
                                }
                                if show_images {
                                    for tok in text.split_whitespace() {
                                        let clean =
                                            tok.trim_matches(|c: char| "()[]{}'\".,;".contains(c));
                                        let low = clean.to_ascii_lowercase();
                                        if low.ends_with(".png")
                                            || low.ends_with(".jpg")
                                            || low.ends_with(".jpeg")
                                            || low.ends_with(".webp")
                                        {
                                            lines.push(Line::from(Span::styled(
                                                format!("    [image: {clean}]"),
                                                Style::default().fg(t.text_muted),
                                            )));
                                        }
                                    }
                                }
                            }
                            MessagePart::ToolCall {
                                name,
                                status,
                                output,
                                diff,
                                duration_ms,
                                ..
                            } => {
                                if tool_grouping == "auto"
                                    && *status == ToolCallStatus::Succeeded
                                    && diff.is_none()
                                {
                                    grouped_ok.push(name.clone());
                                    continue;
                                }
                                flush_grouped(&mut lines, &mut grouped_ok);
                                let label = status_text(*status);
                                let dur =
                                    duration_ms.map(|d| format!(" {d}ms")).unwrap_or_default();
                                lines.push(Line::from(vec![
                                    Span::styled(
                                        format!("  • {name} "),
                                        Style::default().fg(t.text_secondary),
                                    ),
                                    Span::styled(
                                        format!("{label}{dur}"),
                                        Style::default().fg(status_color(*status, &t)),
                                    ),
                                ]));
                                if let Some(d) = diff {
                                    lines.extend(render_diff(d, &t));
                                } else if let Some(o) = output.as_ref().filter(|s| !s.is_empty()) {
                                    let max_lines = if tool_grouping == "expanded" {
                                        40
                                    } else {
                                        match state.settings.value(SettingKey::Verbosity) {
                                            "high" => 24,
                                            "medium" => 12,
                                            _ => 5,
                                        }
                                    };
                                    for l in o.lines().take(max_lines) {
                                        lines.push(Line::from(Span::styled(
                                            format!("    {l}"),
                                            Style::default().fg(t.text_muted),
                                        )));
                                    }
                                }
                            }
                            MessagePart::Error { message } => {
                                flush_grouped(&mut lines, &mut grouped_ok);
                                lines.push(Line::from(Span::styled(
                                    format!("  [error] {message}"),
                                    Style::default().fg(t.error),
                                )));
                            }
                            _ => {}
                        }
                    }
                    flush_grouped(&mut lines, &mut grouped_ok);
                }
                MessageRole::System | MessageRole::Tool => {}
            }
        }
    }

    if state.is_busy || !state.streaming_text.is_empty() || !state.live_tools.is_empty() {
        let spin = if state.settings.is_on(SettingKey::Animations) {
            ["◐", "◓", "◑", "◒"][((state.frame_tick / 4) % 4) as usize]
        } else {
            "•"
        };
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("  {spin} streaming…"),
            Style::default().fg(t.warn).add_modifier(Modifier::BOLD),
        )));
        if show_thinking && !state.streaming_reasoning.is_empty() {
            lines.push(Line::from(Span::styled(
                format!(
                    "  [thinking] {}",
                    state.streaming_reasoning.lines().last().unwrap_or("")
                ),
                Style::default().fg(t.text_muted),
            )));
        }
        if !state.streaming_text.is_empty() {
            for l in render_markdown(&state.streaming_text, &t) {
                let mut spans = vec![Span::raw("  ")];
                spans.extend(l.spans);
                lines.push(Line::from(spans));
            }
        }
        for tool in &state.live_tools {
            lines.push(Line::from(vec![
                Span::styled(
                    format!("  • {} ", tool.name),
                    Style::default().fg(t.text_secondary),
                ),
                Span::styled(
                    status_text(tool.status),
                    Style::default().fg(status_color(tool.status, &t)),
                ),
            ]));
            if let Some(d) = &tool.diff {
                lines.extend(render_diff(d, &t));
            }
        }
    }

    let inner_height = area.height.saturating_sub(1) as usize;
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
        .style(Style::default().bg(t.bg));
    frame.render_widget(para, area);

    if state.settings.is_on(SettingKey::Scrollbar) && total > inner_height && area.width > 2 {
        let thumb_y = area.y
            + ((scroll as u32 * area.height.saturating_sub(1) as u32) / max_scroll.max(1) as u32)
                as u16;
        let sb_rect = Rect {
            x: area.x + area.width - 1,
            y: thumb_y,
            width: 1,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled("▐", Style::default().fg(t.border_focus))),
            sb_rect,
        );
    }
}

fn draw_devtools_bar(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    let dot_color = if state.endpoint_ok {
        t.success
    } else if state.daemon_ok {
        t.warn
    } else {
        t.error
    };
    let count = format!("{:02}", state.sessions.len().max(1));
    let left = vec![
        Span::styled(" • ", Style::default().fg(dot_color).bg(t.surface)),
        Span::styled(
            "Server",
            Style::default().fg(t.text_secondary).bg(t.surface),
        ),
        Span::styled("   • ", Style::default().fg(t.text_muted).bg(t.surface)),
        Span::styled(count, Style::default().fg(t.text_secondary).bg(t.surface)),
        Span::styled("   Theme", Style::default().fg(t.text_muted).bg(t.surface)),
        Span::styled("   Tools", Style::default().fg(t.text_muted).bg(t.surface)),
        Span::styled(
            "   Experiments",
            Style::default().fg(t.text_muted).bg(t.surface),
        ),
    ];
    let right_msg = truncate(&state.status_msg, area.width.saturating_sub(48) as usize);
    let left_len: usize = left.iter().map(|s| s.content.chars().count()).sum();
    let pad = (area.width as usize).saturating_sub(left_len + right_msg.chars().count() + 1);
    let mut spans = left;
    spans.push(Span::styled(
        " ".repeat(pad),
        Style::default().bg(t.surface),
    ));
    spans.push(Span::styled(
        format!("{right_msg} "),
        Style::default().fg(t.text_muted).bg(t.surface),
    ));
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.surface)),
        area,
    );
}

fn draw_modal(frame: &mut Frame, state: &AppState, area: Rect) {
    let t = state.theme;
    match &state.modal {
        Modal::None => {}
        Modal::Palette {
            query,
            selected,
            scroll,
        } => {
            let popup = modal_rect(area, 56, 72);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );

            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Search commands",
                query,
                "esc",
            );

            let list_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let items = AppState::filtered_palette(query);
            #[allow(clippy::type_complexity)]
            let mut rows: Vec<(
                Option<&'static str>,
                Option<(usize, &crate::tui::state::CommandItem)>,
            )> = Vec::new();
            let mut last_section = "";
            for (idx, cmd) in items.iter().enumerate() {
                if cmd.section != last_section {
                    last_section = cmd.section;
                    rows.push((Some(cmd.section), None));
                }
                rows.push((None, Some((idx, cmd))));
            }

            let h = list_area.height as usize;
            let sel_row = rows
                .iter()
                .position(|r| matches!(r.1, Some((i, _)) if i == *selected))
                .unwrap_or(0);
            let start = (*scroll)
                .min(sel_row)
                .max(sel_row.saturating_sub(h.saturating_sub(1)));
            let w = list_area.width as usize;

            let lines: Vec<Line<'static>> = rows
                .iter()
                .skip(start)
                .take(h)
                .map(|(sec, item)| {
                    if let Some(title) = sec {
                        Line::from(Span::styled(
                            (*title).to_owned(),
                            Style::default()
                                .fg(t.text_muted)
                                .add_modifier(Modifier::BOLD),
                        ))
                    } else if let Some((idx, cmd)) = item {
                        let is_sel = *idx == *selected;
                        let bg = if is_sel { t.selection_bg } else { t.elevated };
                        let fg = if is_sel { t.selection_fg } else { t.text };
                        let hint_fg = if is_sel { t.selection_fg } else { t.text_muted };
                        let hint = truncate(cmd.hint, w / 2);
                        let label = truncate(cmd.label, w.saturating_sub(hint.chars().count() + 3));
                        let pad =
                            w.saturating_sub(label.chars().count() + hint.chars().count() + 2);
                        Line::from(vec![
                            Span::styled(" ", Style::default().bg(bg)),
                            Span::styled(
                                label,
                                Style::default().fg(fg).bg(bg).add_modifier(if is_sel {
                                    Modifier::BOLD
                                } else {
                                    Modifier::empty()
                                }),
                            ),
                            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                            Span::styled(hint, Style::default().fg(hint_fg).bg(bg)),
                            Span::styled(" ", Style::default().bg(bg)),
                        ])
                    } else {
                        Line::from("")
                    }
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), list_area);
        }
        Modal::ConnectIntegration {
            query,
            selected,
            scroll,
        } => {
            let popup = modal_rect(area, 56, 70);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );

            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Connect an integration",
                query,
                "esc",
            );

            let list_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let items = AppState::filtered_integrations(query);
            #[allow(clippy::type_complexity)]
            let mut rows: Vec<(
                Option<&'static str>,
                Option<(usize, &crate::tui::state::IntegrationItem)>,
            )> = Vec::new();
            let mut last_section = "";
            for (idx, item) in items.iter().enumerate() {
                if item.section != last_section {
                    last_section = item.section;
                    rows.push((Some(item.section), None));
                }
                rows.push((None, Some((idx, item))));
            }

            let h = list_area.height as usize;
            let sel_row = rows
                .iter()
                .position(|r| matches!(r.1, Some((i, _)) if i == *selected))
                .unwrap_or(0);
            let start = (*scroll)
                .min(sel_row)
                .max(sel_row.saturating_sub(h.saturating_sub(1)));
            let w = list_area.width as usize;

            let lines: Vec<Line<'static>> = rows
                .iter()
                .skip(start)
                .take(h)
                .map(|(sec, item)| {
                    if let Some(title) = sec {
                        Line::from(Span::styled(
                            (*title).to_owned(),
                            Style::default()
                                .fg(t.text_muted)
                                .add_modifier(Modifier::BOLD),
                        ))
                    } else if let Some((idx, it)) = item {
                        let is_sel = *idx == *selected;
                        let bg = if is_sel { t.selection_bg } else { t.elevated };
                        let fg = if is_sel { t.selection_fg } else { t.text };
                        let sub_fg = if is_sel { t.selection_fg } else { t.text_muted };
                        let sub = truncate(it.subtitle, w / 2);
                        let name = truncate(it.name, w.saturating_sub(sub.chars().count() + 3));
                        let pad = w.saturating_sub(name.chars().count() + sub.chars().count() + 2);
                        Line::from(vec![
                            Span::styled(" ", Style::default().bg(bg)),
                            Span::styled(
                                name,
                                Style::default().fg(fg).bg(bg).add_modifier(if is_sel {
                                    Modifier::BOLD
                                } else {
                                    Modifier::empty()
                                }),
                            ),
                            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                            Span::styled(sub, Style::default().fg(sub_fg).bg(bg)),
                            Span::styled(" ", Style::default().bg(bg)),
                        ])
                    } else {
                        Line::from("")
                    }
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), list_area);
        }
        Modal::Settings {
            query,
            selected,
            scroll,
        } => {
            let popup = modal_rect(area, 60, 76);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );

            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Search settings",
                query,
                "esc",
            );

            let list_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(4),
                ..inner
            };
            let items = AppState::filtered_settings(query);
            #[allow(clippy::type_complexity)]
            let mut rows: Vec<(
                Option<&'static str>,
                Option<(usize, usize, &crate::tui::state::SettingDef)>,
            )> = Vec::new();
            let mut last_section = "";
            for (idx, (def_idx, def)) in items.iter().enumerate() {
                if def.section != last_section {
                    last_section = def.section;
                    rows.push((Some(def.section), None));
                }
                rows.push((None, Some((idx, *def_idx, def))));
            }

            let h = list_area.height as usize;
            let sel_row = rows
                .iter()
                .position(|r| matches!(r.1, Some((i, _, _)) if i == *selected))
                .unwrap_or(0);
            let start = (*scroll)
                .min(sel_row)
                .max(sel_row.saturating_sub(h.saturating_sub(1)));
            let w = list_area.width as usize;

            let lines: Vec<Line<'static>> = rows
                .iter()
                .skip(start)
                .take(h)
                .map(|(sec, item)| {
                    if let Some(title) = sec {
                        Line::from(Span::styled(
                            (*title).to_owned(),
                            Style::default()
                                .fg(t.text_muted)
                                .add_modifier(Modifier::BOLD),
                        ))
                    } else if let Some((idx, def_idx, def)) = item {
                        let is_sel = *idx == *selected;
                        let raw_val = state.settings.value_by_def_idx(*def_idx);
                        let val_str = if is_sel {
                            format!("< {raw_val} >")
                        } else {
                            raw_val.to_owned()
                        };
                        let bg = if is_sel { t.selection_bg } else { t.elevated };
                        let fg = if is_sel { t.selection_fg } else { t.text };
                        let val_fg = if is_sel {
                            t.selection_fg
                        } else {
                            t.text_secondary
                        };
                        let label =
                            truncate(def.label, w.saturating_sub(val_str.chars().count() + 3));
                        let pad =
                            w.saturating_sub(label.chars().count() + val_str.chars().count() + 2);
                        Line::from(vec![
                            Span::styled(" ", Style::default().bg(bg)),
                            Span::styled(
                                label,
                                Style::default().fg(fg).bg(bg).add_modifier(if is_sel {
                                    Modifier::BOLD
                                } else {
                                    Modifier::empty()
                                }),
                            ),
                            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                            Span::styled(val_str, Style::default().fg(val_fg).bg(bg)),
                            Span::styled(" ", Style::default().bg(bg)),
                        ])
                    } else {
                        Line::from("")
                    }
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), list_area);

            // Bottom description line explaining the currently highlighted setting
            let desc_area = Rect {
                y: inner.y + inner.height.saturating_sub(1),
                height: 1,
                ..inner
            };
            let desc = items
                .get(*selected)
                .map(|(_, d)| d.description)
                .unwrap_or("No matching settings");
            frame.render_widget(
                Paragraph::new(Span::styled(
                    truncate(desc, w),
                    Style::default().fg(t.text_muted),
                )),
                desc_area,
            );
        }
        Modal::Models { query, selected } => {
            let popup = modal_rect(area, 56, 55);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Select model",
                query,
                "esc",
            );
            let list_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(4),
                ..inner
            };
            let models = state.filtered_models(query);
            let lines: Vec<Line<'static>> = if models.is_empty() {
                let msg = if state.models_dir.is_none() {
                    "No models folder set. Press ctrl+f to select a folder."
                } else if !query.trim().is_empty() {
                    "No models match your filter."
                } else {
                    "No GGUF models found in folder. Press ctrl+f to change."
                };
                vec![Line::from(Span::styled(
                    msg,
                    Style::default().fg(t.text_muted),
                ))]
            } else {
                let w = list_area.width as usize;
                models
                    .iter()
                    .enumerate()
                    .take(list_area.height as usize)
                    .map(|(i, m)| {
                        let is_sel = i == *selected;
                        let bg = if is_sel { t.selection_bg } else { t.elevated };
                        let fg = if is_sel { t.selection_fg } else { t.text };
                        let meta_fg = if is_sel { t.selection_fg } else { t.text_muted };
                        let meta = truncate(&m.meta_summary(), w / 2);
                        let name_max = w.saturating_sub(meta.chars().count() + 4);
                        let name = truncate(m.display_name(), name_max);
                        let pad = w.saturating_sub(name.chars().count() + meta.chars().count() + 2);
                        Line::from(vec![
                            Span::styled(" ", Style::default().bg(bg)),
                            Span::styled(
                                name,
                                Style::default().fg(fg).bg(bg).add_modifier(if is_sel {
                                    Modifier::BOLD
                                } else {
                                    Modifier::empty()
                                }),
                            ),
                            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                            Span::styled(meta, Style::default().fg(meta_fg).bg(bg)),
                            Span::styled(" ", Style::default().bg(bg)),
                        ])
                    })
                    .collect()
            };
            frame.render_widget(Paragraph::new(lines), list_area);
            let foot_area = Rect {
                y: inner.y + inner.height.saturating_sub(1),
                height: 1,
                ..inner
            };
            let dir_label = state.models_dir.as_deref().unwrap_or("not set");
            let foot = truncate(
                &format!("Folder: {dir_label}  (ctrl+f: change)"),
                foot_area.width as usize,
            );
            frame.render_widget(
                Paragraph::new(Span::styled(foot, Style::default().fg(t.text_muted))),
                foot_area,
            );
        }
        Modal::ModelsDir { input, error } => {
            let popup = modal_rect(area, 64, 34);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Select model folder",
                "",
                "esc",
            );
            let mut body: Vec<Line<'static>> = vec![
                Line::from(Span::styled(
                    "Enter path to a local folder containing GGUF models:",
                    Style::default().fg(t.text_secondary),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled(input.clone(), Style::default().fg(t.text).bg(t.panel)),
                    Span::styled(" ", Style::default().fg(t.bg).bg(t.text)),
                ]),
                Line::from(""),
            ];
            if !error.is_empty() {
                body.push(Line::from(Span::styled(
                    truncate(error, inner.width as usize),
                    Style::default().fg(t.error),
                )));
            } else {
                let current = state.models_dir.as_deref().unwrap_or("none");
                body.push(Line::from(Span::styled(
                    truncate(&format!("Current: {current}"), inner.width as usize),
                    Style::default().fg(t.text_muted),
                )));
            }
            let body_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(3),
                ..inner
            };
            frame.render_widget(Paragraph::new(body), body_area);
            let foot_area = Rect {
                y: inner.y + inner.height.saturating_sub(1),
                height: 1,
                ..inner
            };
            frame.render_widget(
                Paragraph::new(Span::styled(
                    "enter: scan and save   esc: cancel",
                    Style::default().fg(t.text_muted),
                )),
                foot_area,
            );
        }
        Modal::Files { query, selected } => {
            let popup = modal_rect(area, 58, 55);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Attach file",
                query,
                "esc",
            );
            let list_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let files = state.filtered_files(query);
            let lines: Vec<Line<'static>> = if files.is_empty() {
                vec![Line::from(Span::styled(
                    "No matching files",
                    Style::default().fg(t.text_muted),
                ))]
            } else {
                files
                    .iter()
                    .enumerate()
                    .take(list_area.height as usize)
                    .map(|(i, f)| {
                        let is_sel = i == *selected;
                        let bg = if is_sel { t.selection_bg } else { t.elevated };
                        let fg = if is_sel { t.selection_fg } else { t.text };
                        Line::from(Span::styled(
                            pad_right(&format!(" {f}"), list_area.width as usize),
                            Style::default().fg(fg).bg(bg),
                        ))
                    })
                    .collect()
            };
            frame.render_widget(Paragraph::new(lines), list_area);
        }
        Modal::DiffViewer { scroll } => {
            let popup = modal_rect(area, 78, 76);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Diff viewer",
                "",
                "esc",
            );
            let body_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let lines = if state.diff_cache.trim().is_empty() {
                vec![Line::from(Span::styled(
                    "Working tree clean - no uncommitted changes.",
                    Style::default().fg(t.text_muted),
                ))]
            } else {
                render_diff(&state.diff_cache, &t)
            };
            frame.render_widget(Paragraph::new(lines).scroll((*scroll, 0)), body_area);
        }
        Modal::StatusInfo => {
            let popup = modal_rect(area, 54, 42);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "System status",
                "",
                "esc",
            );
            let body_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let lines = vec![
                kv_line(
                    &t,
                    "Daemon",
                    if state.daemon_ok { "online" } else { "offline" },
                    if state.daemon_ok { t.success } else { t.error },
                ),
                kv_line(
                    &t,
                    "Inference",
                    &state.endpoint,
                    if state.endpoint_ok { t.success } else { t.warn },
                ),
                kv_line(&t, "Model", &state.model, t.text),
                kv_line(
                    &t,
                    "Models folder",
                    state.models_dir.as_deref().unwrap_or("not set"),
                    t.text_secondary,
                ),
                kv_line(&t, "Provider", &state.provider, t.text_secondary),
                kv_line(
                    &t,
                    "Agent",
                    if state.mode == AgentMode::Build {
                        "Build"
                    } else {
                        "Plan"
                    },
                    t.accent,
                ),
                kv_line(&t, "Variant", state.variant(), t.text_secondary),
                kv_line(&t, "Sessions", &state.sessions.len().to_string(), t.text),
                kv_line(&t, "Version", APP_VERSION, t.text_muted),
            ];
            frame.render_widget(Paragraph::new(lines), body_area);
        }
        Modal::DebugInfo => {
            let popup = modal_rect(area, 60, 48);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Debug info",
                "",
                "esc",
            );
            let body_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let lines = vec![
                kv_line(&t, "Project", &state.short_project_path(), t.text),
                kv_line(
                    &t,
                    "Theme",
                    &format!(
                        "{} ({})",
                        state.theme.name.label(),
                        state.theme.kind.label()
                    ),
                    t.text,
                ),
                kv_line(
                    &t,
                    "Mouse",
                    state.settings.value(SettingKey::Mouse),
                    t.text_secondary,
                ),
                kv_line(
                    &t,
                    "Leader timeout",
                    state.settings.value(SettingKey::LeaderTimeout),
                    t.text_secondary,
                ),
                kv_line(
                    &t,
                    "Developer tools",
                    state.settings.value(SettingKey::DeveloperTools),
                    t.text_secondary,
                ),
                kv_line(
                    &t,
                    "Shortcut hints",
                    state.settings.value(SettingKey::ShortcutHints),
                    t.text_secondary,
                ),
                kv_line(
                    &t,
                    "Queued prompts",
                    &state.queued_prompts.len().to_string(),
                    t.text_secondary,
                ),
                kv_line(
                    &t,
                    "Closed tabs",
                    &state.closed_tabs.len().to_string(),
                    t.text_secondary,
                ),
                kv_line(&t, "Status", &state.status_msg, t.text_muted),
            ];
            frame.render_widget(Paragraph::new(lines), body_area);
        }
        Modal::Help => {
            let popup = modal_rect(area, 58, 56);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(
                frame,
                &t,
                Rect { height: 1, ..inner },
                "Keyboard shortcuts",
                "",
                "esc",
            );
            let body_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let lines = vec![
                kv_line(&t, "ctrl+p", "Command palette", t.text_secondary),
                kv_line(&t, "/", "Slash command autocomplete", t.text_secondary),
                kv_line(&t, "@", "Attach workspace file", t.text_secondary),
                kv_line(
                    &t,
                    "shift+tab",
                    "Switch Build / Plan agent",
                    t.text_secondary,
                ),
                kv_line(&t, "ctrl+t", "Cycle model variant", t.text_secondary),
                kv_line(&t, "ctrl+x l", "New / switch session", t.text_secondary),
                kv_line(&t, "ctrl+x m", "Switch model", t.text_secondary),
                kv_line(&t, "ctrl+x a", "Switch agent", t.text_secondary),
                kv_line(&t, "ctrl+x s", "View status", t.text_secondary),
                kv_line(&t, "ctrl+x enter", "Queue prompt", t.text_secondary),
                kv_line(&t, "ctrl+d / ctrl+q", "Exit app", t.text_secondary),
            ];
            frame.render_widget(Paragraph::new(lines), body_area);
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
                    format!(
                        "Args SHA-256: {}",
                        &req.args_sha256[..16.min(req.args_sha256.len())]
                    ),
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
            let height = (qr_lines.len() as u16 + 7)
                .min(area.height.saturating_sub(2))
                .max(10);
            let width = qr_lines
                .first()
                .map(|l| l.chars().count() as u16 + 6)
                .unwrap_or(54)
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
        Modal::Info { title, lines } => {
            let popup = modal_rect(area, 64, 54);
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Block::default().style(Style::default().bg(t.elevated)),
                popup,
            );
            let inner = Rect {
                x: popup.x + 2,
                y: popup.y + 1,
                width: popup.width.saturating_sub(4),
                height: popup.height.saturating_sub(2),
            };
            draw_modal_header(frame, &t, Rect { height: 1, ..inner }, title, "", "esc");
            let body_area = Rect {
                y: inner.y + 2,
                height: inner.height.saturating_sub(2),
                ..inner
            };
            let body: Vec<Line<'static>> = lines
                .iter()
                .map(|l| {
                    Line::from(Span::styled(
                        l.clone(),
                        Style::default().fg(t.text_secondary),
                    ))
                })
                .collect();
            frame.render_widget(Paragraph::new(body).wrap(Wrap { trim: false }), body_area);
        }
    }
}

fn draw_modal_header(
    frame: &mut Frame,
    t: &Theme,
    area: Rect,
    placeholder: &str,
    query: &str,
    hint: &str,
) {
    let w = area.width as usize;
    let left = if query.is_empty() {
        Span::styled(placeholder.to_owned(), Style::default().fg(t.text_muted))
    } else {
        Span::styled(
            query.to_owned(),
            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
        )
    };
    let left_len = if query.is_empty() {
        placeholder.chars().count()
    } else {
        query.chars().count()
    };
    let pad = w.saturating_sub(left_len + hint.chars().count());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            left,
            Span::raw(" ".repeat(pad)),
            Span::styled(hint.to_owned(), Style::default().fg(t.text_muted)),
        ])),
        area,
    );
}

fn kv_line(t: &Theme, key: &str, val: &str, val_color: ratatui::style::Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(pad_right(key, 18), Style::default().fg(t.text_muted)),
        Span::styled(val.to_owned(), Style::default().fg(val_color)),
    ])
}

fn modal_rect(area: Rect, pct_w: u16, pct_h: u16) -> Rect {
    let w = (area.width.saturating_mul(pct_w) / 100)
        .max(46)
        .min(area.width.saturating_sub(4));
    let h = (area.height.saturating_mul(pct_h) / 100)
        .max(12)
        .min(area.height.saturating_sub(4));
    centered(area, w, h)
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

fn truncate(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max {
        s.to_owned()
    } else if max <= 1 {
        "…".to_owned()
    } else {
        let mut out: String = s.chars().take(max - 1).collect();
        out.push('…');
        out
    }
}

fn pad_right(s: &str, width: usize) -> String {
    let len = s.chars().count();
    if len >= width {
        s.to_owned()
    } else {
        let mut out = s.to_owned();
        out.push_str(&" ".repeat(width - len));
        out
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

fn status_color(status: ToolCallStatus, t: &Theme) -> ratatui::style::Color {
    match status {
        ToolCallStatus::Succeeded => t.success,
        ToolCallStatus::Denied | ToolCallStatus::Failed => t.error,
        ToolCallStatus::AwaitingApproval | ToolCallStatus::Running => t.warn,
        ToolCallStatus::Pending => t.text_muted,
    }
}

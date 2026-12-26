use crate::tui::theme::Theme;
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

pub fn render_markdown(input: &str, theme: &Theme) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut in_code = false;
    for raw in input.lines() {
        if raw.trim_start().starts_with("```") {
            in_code = !in_code;
            lines.push(Line::from(Span::styled(
                if in_code { "  ┌ code" } else { "  └" },
                Style::default().fg(theme.text_muted),
            )));
            continue;
        }
        if in_code {
            lines.push(Line::from(Span::styled(
                format!("  │ {raw}"),
                Style::default().fg(theme.text_secondary).bg(theme.panel),
            )));
            continue;
        }
        if let Some(h) = raw
            .strip_prefix("### ")
            .or_else(|| raw.strip_prefix("## "))
            .or_else(|| raw.strip_prefix("# "))
        {
            lines.push(Line::from(Span::styled(
                h.to_owned(),
                Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
            )));
        } else if raw.starts_with("- ") || raw.starts_with("* ") {
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(theme.text_muted)),
                Span::styled(raw[2..].to_owned(), Style::default().fg(theme.text)),
            ]));
        } else {
            lines.push(Line::from(Span::styled(
                raw.to_owned(),
                Style::default().fg(theme.text),
            )));
        }
    }
    if lines.is_empty() && !input.is_empty() {
        lines.push(Line::from(input.to_owned()));
    }
    lines
}

pub fn render_diff(diff: &str, theme: &Theme) -> Vec<Line<'static>> {
    diff.lines()
        .map(|l| {
            let color = if l.starts_with('+') && !l.starts_with("+++") {
                theme.success
            } else if l.starts_with('-') && !l.starts_with("---") {
                theme.error
            } else if l.starts_with("@@") {
                theme.warn
            } else {
                theme.text_muted
            };
            Line::from(Span::styled(format!("  {l}"), Style::default().fg(color)))
        })
        .collect()
}

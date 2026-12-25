use anyhow::Result;
use crossterm::{event::{self, Event, KeyCode, KeyEventKind, KeyModifiers}, execute, terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen}};
use ditch_core::{InferenceClient, InferenceConfig, Message, MessageRole, Session, SessionStore};
use ratatui::{layout::{Constraint, Direction, Layout}, style::{Color, Modifier, Style}, text::{Line, Span}, widgets::{Block, Borders, List, ListItem, Paragraph, Wrap}, Terminal};
use std::{io, time::Duration};

struct TerminalGuard;
impl TerminalGuard {
    fn enter() -> Result<Self> { enable_raw_mode()?; execute!(io::stdout(), EnterAlternateScreen)?; Ok(Self) }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) { let _ = disable_raw_mode(); let _ = execute!(io::stdout(), LeaveAlternateScreen); }
}
pub fn run(store: SessionStore) -> Result<()> {
    let _guard = TerminalGuard::enter()?;
    let mut terminal = Terminal::new(ratatui::backend::CrosstermBackend::new(io::stdout()))?;
    let mut session = match store.list()?.into_iter().next() { Some(s) => s, None => store.create()? };
    let mut input = String::new();
    let mut status = "Ready · Ctrl+N new session · Enter send · Esc quit".to_owned();
    let runtime = tokio::runtime::Runtime::new()?;
    let client = InferenceClient::new(InferenceConfig::default())?;
    loop {
        let messages = session.messages.iter().map(|m| {
            let (role, color) = match m.role { MessageRole::User => ("YOU", Color::Cyan), MessageRole::Assistant => ("DITCH", Color::Green), MessageRole::System => ("SYSTEM", Color::Yellow) };
            ListItem::new(vec![Line::from(Span::styled(role, Style::default().fg(color).add_modifier(Modifier::BOLD))), Line::from(m.content.as_str()), Line::from("")])
        }).collect::<Vec<_>>();
        terminal.draw(|frame| {
            let areas = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(3), Constraint::Min(5), Constraint::Length(5), Constraint::Length(1)]).split(frame.area());
            frame.render_widget(Paragraph::new(Line::from(vec![Span::styled(" DITCH ", Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)), Span::raw(format!("  {}  ·  {}", session.title, session.id))])).block(Block::default().borders(Borders::BOTTOM)), areas[0]);
            frame.render_widget(List::new(messages).block(Block::default().title(" Conversation ").borders(Borders::ALL)), areas[1]);
            frame.render_widget(Paragraph::new(input.as_str()).wrap(Wrap { trim: false }).block(Block::default().title(" Prompt · Enter to send ").borders(Borders::ALL)), areas[2]);
            frame.render_widget(Paragraph::new(status.as_str()).style(Style::default().fg(Color::DarkGray)), areas[3]);
        })?;
        if !event::poll(Duration::from_millis(100))? { continue; }
        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press { continue; }
            match key.code {
                KeyCode::Esc => break,
                KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => { session = store.create()?; status = "Created a new local session".into(); }
                KeyCode::Enter if !key.modifiers.contains(KeyModifiers::SHIFT) => {
                    let prompt = input.trim().to_owned();
                    if prompt.is_empty() { continue; }
                    input.clear();
                    session.push(Message::new(MessageRole::User, prompt));
                    store.save(&session)?;
                    status = "Waiting for local inference endpoint…".into();
                    match runtime.block_on(client.complete(&session.messages)) {
                        Ok(answer) => { session.push(Message::new(MessageRole::Assistant, answer)); store.save(&session)?; status = "Response saved".into(); }
                        Err(error) => status = format!("Inference unavailable: {error:#}"),
                    }
                }
                KeyCode::Backspace => { input.pop(); }
                KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => input.push(c),
                _ => {}
            }
        }
    }
    Ok(())
}

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ditch_core::{AuditEvent, InferenceClient, InferenceConfig, Message, MessageRole, Session, SessionStore, Task, WorkspaceStore};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Terminal,
};
use std::{
    io,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

struct TerminalGuard;
impl TerminalGuard {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;
        Ok(Self)
    }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

pub fn run(store: SessionStore) -> Result<()> {
    let _guard = TerminalGuard::enter()?;
    let mut terminal = Terminal::new(ratatui::backend::CrosstermBackend::new(io::stdout()))?;
    let mut session = match store.list()?.into_iter().next() {
        Some(session) => session,
        None => store.create()?,
    };
    let mut input = String::new();
    let mut task_input = String::new();
    let mut task_input_mode = false;
    let workspace = WorkspaceStore::open(store.root().parent().unwrap_or(store.root()).join("workspace.jsonl"))?;
    let mut status = "Ready · Ctrl+N session · Ctrl+T task · Ctrl+P next · Ctrl+Shift+P previous · Enter send · Esc quit".to_owned();
    let client = InferenceClient::new(InferenceConfig::default())?;
    let mut response_rx: Option<Receiver<Result<String, String>>> = None;
    let mut pending = false;

    loop {
        if let Some(result) = response_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            response_rx = None;
            pending = false;
            match result {
                Ok(answer) => {
                    session.push(Message::new(MessageRole::Assistant, answer));
                    store.save(&session)?;
                    status = "Response saved locally".into();
                }
                Err(error) => status = format!("Inference unavailable: {error}"),
            }
        }

        let messages = session.messages.iter().map(|message| {
            let (role, color) = match message.role {
                MessageRole::User => ("YOU", Color::Cyan),
                MessageRole::Assistant => ("DITCH", Color::Green),
                MessageRole::System => ("SYSTEM", Color::Yellow),
            };
            ListItem::new(vec![
                Line::from(Span::styled(role, Style::default().fg(color).add_modifier(Modifier::BOLD))),
                Line::from(message.content.as_str()),
                Line::from(""),
            ])
        }).collect::<Vec<_>>();

        terminal.draw(|frame| {
            let columns=Layout::default().direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(30),Constraint::Percentage(70)]).split(frame.area());
            let sidebar=Layout::default().direction(Direction::Vertical)
                .constraints([Constraint::Length(3),Constraint::Min(4)]).split(columns[0]);
            let main=Layout::default().direction(Direction::Vertical)
                .constraints([Constraint::Length(3),Constraint::Min(5),Constraint::Length(5),Constraint::Length(1)]).split(columns[1]);
            let task_items=workspace.tasks().unwrap_or_default().into_iter().filter(|task|task.session_id==session.id)
                .map(|task|ListItem::new(format!("{:?} · {}",task.status,task.title))).collect::<Vec<_>>();
            frame.render_widget(Paragraph::new(" DITCH / TASKS ").block(Block::default().borders(Borders::ALL)),sidebar[0]);
            frame.render_widget(List::new(task_items).block(Block::default().title(" Local tasks ").borders(Borders::ALL)),sidebar[1]);
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(" DITCH ", Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Span::raw(format!("  {}  ·  {}", session.title, session.id)),
                ])).block(Block::default().borders(Borders::BOTTOM)),
                main[0],
            );
            frame.render_widget(
                List::new(messages).block(Block::default().title(" Conversation ").borders(Borders::ALL)),
                main[1],
            );
            let prompt_title=if task_input_mode {" New task · Enter saves · Esc cancels "}
                else if pending {" Request running "} else {" Prompt · Enter to send · Ctrl+T new task "};
            let prompt_text=if task_input_mode {task_input.as_str()} else {input.as_str()};
            frame.render_widget(Paragraph::new(prompt_text).wrap(Wrap{trim:false})
                .block(Block::default().title(prompt_title).borders(Borders::ALL)),main[2]);
            frame.render_widget(Paragraph::new(status.as_str()).style(Style::default().fg(Color::DarkGray)),main[3]);
        })?;

        if !event::poll(Duration::from_millis(100))? {
            continue;
        }
        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if task_input_mode {
                match key.code {
                    KeyCode::Esc=>{task_input_mode=false;task_input.clear();status="Task creation cancelled".into();},
                    KeyCode::Enter=>{
                        let title=task_input.trim().to_owned();
                        if !title.is_empty() {
                            let task=Task::new(session.id,title,"Created from the terminal workspace");
                            match workspace.save_task(&task) {
                                Ok(())=>{let _=workspace.record_event(&AuditEvent::new("local-user","task.created","task",Some(task.id),&task.title));status=format!("Task saved: {}",task.title);},
                                Err(error)=>status=format!("Could not save task: {error:#}"),
                            }
                        } else {status="Task title cannot be empty".into();}
                        task_input.clear();task_input_mode=false;
                    },
                    KeyCode::Backspace=>{task_input.pop();},
                    KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL)=>task_input.push(ch),
                    _=>{}
                }
                continue;
            }
            match key.code {
                KeyCode::Esc => break,
                KeyCode::Char('t') if key.modifiers.contains(KeyModifiers::CONTROL) && !pending => {
                    task_input_mode=true;task_input.clear();status="Enter a task title; this creates a local record only".into();
                },
                KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) && !pending => {
                    session = store.create()?;
                    status = "Created a new local session".into();
                }
                KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) && !pending => {
                    let sessions = store.list()?;
                    if sessions.len() > 1 {
                        let current = sessions.iter().position(|item| item.id == session.id).unwrap_or(0);
                        let next = (current + 1) % sessions.len();
                        session = sessions[next].clone();
                        status = format!("Switched to session: {}", session.title);
                    } else {
                        status = "No other saved sessions".into();
                    }
                }
                KeyCode::Char('P') if key.modifiers.contains(KeyModifiers::CONTROL) && !pending => {
                    let sessions = store.list()?;
                    if sessions.len() > 1 {
                        let current = sessions.iter().position(|item| item.id == session.id).unwrap_or(0);
                        let previous = if current == 0 { sessions.len() - 1 } else { current - 1 };
                        session = sessions[previous].clone();
                        status = format!("Switched to session: {}", session.title);
                    } else {
                        status = "No other saved sessions".into();
                    }
                }
                KeyCode::Enter if !key.modifiers.contains(KeyModifiers::SHIFT) && !pending => {
                    let prompt = input.trim().to_owned();
                    if prompt.is_empty() {
                        continue;
                    }
                    input.clear();
                    session.push(Message::new(MessageRole::User, prompt));
                    store.save(&session)?;
                    status = "Waiting for inference endpoint…".into();

                    let client = client.clone();
                    let history = session.messages.clone();
                    let (tx, rx) = mpsc::channel();
                    response_rx = Some(rx);
                    pending = true;
                    std::thread::spawn(move || {
                        let result = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .map_err(|error| format!("Could not initialize request executor: {error}"))
                            .and_then(|runtime| runtime.block_on(client.complete(&history)).map_err(|error| format!("{error:#}")));
                        let _ = tx.send(result);
                    });
                }
                KeyCode::Backspace if !pending => {
                    input.pop();
                }
                KeyCode::Char(character) if !pending && !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    input.push(character);
                }
                _ => {}
            }
        }
    }
    Ok(())
}

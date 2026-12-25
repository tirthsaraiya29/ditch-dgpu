use crate::tui::theme::Theme;
use ditch_core::{AgentMode, ModelInfo, PendingApproval, Session, ToolCallStatus};
use uuid::Uuid;

#[derive(Clone, Debug)]
pub enum Modal {
    None,
    Palette { query: String, selected: usize },
    Models { query: String, selected: usize },
    Files { query: String, selected: usize },
    Approval(PendingApproval),
    PairInfo { code: String, url: String, qr: String },
}

#[derive(Clone, Debug)]
pub struct CommandItem {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

pub const COMMANDS: &[CommandItem] = &[
    CommandItem { id: "new", label: "New session", hint: "Ctrl+N" },
    CommandItem { id: "sidebar", label: "Toggle session sidebar", hint: "Ctrl+B" },
    CommandItem { id: "mode", label: "Switch Build / Plan mode", hint: "Tab" },
    CommandItem { id: "model", label: "Select model", hint: "/model" },
    CommandItem { id: "theme", label: "Toggle dark / light theme", hint: "/theme" },
    CommandItem { id: "thinking", label: "Toggle reasoning blocks", hint: "Ctrl+T" },
    CommandItem { id: "pair", label: "Generate mobile pairing code", hint: "/pair" },
    CommandItem { id: "delete", label: "Delete current session", hint: "" },
    CommandItem { id: "quit", label: "Quit", hint: "Ctrl+C" },
];

pub struct LiveTool {
    pub id: String,
    pub name: String,
    pub status: ToolCallStatus,
    pub output: Option<String>,
    pub diff: Option<String>,
    pub duration_ms: Option<u64>,
}

pub struct AppState {
    pub sessions: Vec<Session>,
    pub selected_session: usize,
    pub active_session: Option<Session>,
    pub input: String,
    pub attachments: Vec<String>,
    pub mode: AgentMode,
    pub model: String,
    pub endpoint: String,
    pub endpoint_ok: bool,
    pub models: Vec<ModelInfo>,
    pub files: Vec<String>,
    pub streaming_text: String,
    pub streaming_reasoning: String,
    pub live_tools: Vec<LiveTool>,
    pub is_busy: bool,
    pub show_sidebar: bool,
    pub show_thinking: bool,
    pub scroll: u16,
    pub modal: Modal,
    pub status_msg: String,
    pub theme: Theme,
    pub pending_approvals: Vec<PendingApproval>,
    pub project_root: String,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            sessions: Vec::new(),
            selected_session: 0,
            active_session: None,
            input: String::new(),
            attachments: Vec::new(),
            mode: AgentMode::Build,
            model: "local-model".into(),
            endpoint: "http://127.0.0.1:8080/v1".into(),
            endpoint_ok: false,
            models: Vec::new(),
            files: Vec::new(),
            streaming_text: String::new(),
            streaming_reasoning: String::new(),
            live_tools: Vec::new(),
            is_busy: false,
            show_sidebar: true,
            show_thinking: true,
            scroll: 0,
            modal: Modal::None,
            status_msg: "Ready".into(),
            theme: Theme::dark(),
            pending_approvals: Vec::new(),
            project_root: String::new(),
        }
    }

    pub fn active_session_id(&self) -> Option<Uuid> {
        self.active_session.as_ref().map(|s| s.id)
    }

    pub fn filtered_commands(query: &str) -> Vec<&'static CommandItem> {
        let q = query.trim().to_lowercase();
        COMMANDS
            .iter()
            .filter(|c| q.is_empty() || c.label.to_lowercase().contains(&q) || c.id.contains(&q))
            .collect()
    }

    pub fn filtered_models(&self, query: &str) -> Vec<&ModelInfo> {
        let q = query.trim().to_lowercase();
        self.models
            .iter()
            .filter(|m| q.is_empty() || m.id.to_lowercase().contains(&q))
            .collect()
    }

    pub fn filtered_files(&self, query: &str) -> Vec<&String> {
        let q = query.trim().to_lowercase();
        self.files
            .iter()
            .filter(|f| q.is_empty() || f.to_lowercase().contains(&q))
            .take(40)
            .collect()
    }
}

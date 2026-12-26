use crate::client::ModelListEntry;
use crate::tui::theme::{Theme, ThemeKind, ThemeName};
use ditch_core::{AgentMode, PendingApproval, Session, ToolCallStatus};
use std::time::Instant;
use uuid::Uuid;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const VARIANTS: &[&str] = &["low", "medium", "high", "auto"];

#[derive(Clone, Debug)]
pub enum Modal {
    None,
    Palette {
        query: String,
        selected: usize,
        scroll: usize,
    },
    Settings {
        query: String,
        selected: usize,
        scroll: usize,
    },
    ConnectIntegration {
        query: String,
        selected: usize,
        scroll: usize,
    },
    Models {
        query: String,
        selected: usize,
    },
    ModelsDir {
        input: String,
        error: String,
    },
    Files {
        query: String,
        selected: usize,
    },
    DiffViewer {
        scroll: u16,
    },
    StatusInfo,
    DebugInfo,
    Help,
    Approval(PendingApproval),
    PairInfo {
        code: String,
        url: String,
        qr: String,
    },
    Info {
        title: String,
        lines: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct SlashCommand {
    pub name: &'static str,
    pub desc: &'static str,
    pub action: &'static str,
}

pub const SLASH_COMMANDS: &[SlashCommand] = &[
    SlashCommand {
        name: "/agent",
        desc: "Switch active agent mode",
        action: "mode",
    },
    SlashCommand {
        name: "/btw",
        desc: "Ask a side question without cluttering transcript",
        action: "btw",
    },
    SlashCommand {
        name: "/cd",
        desc: "Show or switch working directory",
        action: "cd",
    },
    SlashCommand {
        name: "/clear",
        desc: "Clear current session view",
        action: "clear",
    },
    SlashCommand {
        name: "/connect",
        desc: "Connect an integration or provider",
        action: "connect",
    },
    SlashCommand {
        name: "/debug",
        desc: "View debug info and runtime state",
        action: "debug",
    },
    SlashCommand {
        name: "/delete",
        desc: "Delete active session",
        action: "delete",
    },
    SlashCommand {
        name: "/diff",
        desc: "Open git diff viewer",
        action: "diff",
    },
    SlashCommand {
        name: "/editor",
        desc: "Open prompt in external editor",
        action: "editor",
    },
    SlashCommand {
        name: "/exit",
        desc: "Exit the app",
        action: "quit",
    },
    SlashCommand {
        name: "/extension",
        desc: "Manage plugins and extensions",
        action: "plugins",
    },
    SlashCommand {
        name: "/mcp",
        desc: "Inspect configured MCP servers",
        action: "mcp",
    },
    SlashCommand {
        name: "/models",
        desc: "Switch active model",
        action: "model",
    },
    SlashCommand {
        name: "/models-dir",
        desc: "Select local GGUF models folder",
        action: "models_dir",
    },
    SlashCommand {
        name: "/settings",
        desc: "Open settings",
        action: "settings",
    },
    SlashCommand {
        name: "/variants",
        desc: "Cycle model reasoning variant",
        action: "variant",
    },
    SlashCommand {
        name: "/workspaces",
        desc: "Manage workspaces and sessions",
        action: "new",
    },
];

#[derive(Clone, Copy, Debug)]
pub struct CommandItem {
    pub id: &'static str,
    pub section: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

pub const PALETTE_COMMANDS: &[CommandItem] = &[
    // Suggested
    CommandItem {
        id: "new",
        section: "Suggested",
        label: "Switch session",
        hint: "ctrl+x l",
    },
    CommandItem {
        id: "model",
        section: "Suggested",
        label: "Switch model",
        hint: "ctrl+x m",
    },
    CommandItem {
        id: "models_dir",
        section: "Suggested",
        label: "Select model folder",
        hint: "/models-dir",
    },
    CommandItem {
        id: "settings",
        section: "Suggested",
        label: "Open settings",
        hint: "",
    },
    // VCS
    CommandItem {
        id: "diff",
        section: "VCS",
        label: "Open diff viewer",
        hint: "",
    },
    // System
    CommandItem {
        id: "usage",
        section: "System",
        label: "Usage statistics",
        hint: "",
    },
    CommandItem {
        id: "plugins",
        section: "System",
        label: "Plugins",
        hint: "",
    },
    CommandItem {
        id: "highlights",
        section: "System",
        label: "Show release highlights",
        hint: "",
    },
    CommandItem {
        id: "status",
        section: "System",
        label: "View status",
        hint: "ctrl+x s",
    },
    CommandItem {
        id: "update",
        section: "System",
        label: "Update Ditch",
        hint: "",
    },
    CommandItem {
        id: "pair",
        section: "System",
        label: "Pair mobile",
        hint: "",
    },
    CommandItem {
        id: "restart",
        section: "System",
        label: "Restart service",
        hint: "",
    },
    CommandItem {
        id: "reload",
        section: "System",
        label: "Reload configuration",
        hint: "",
    },
    CommandItem {
        id: "debug",
        section: "System",
        label: "View debug info",
        hint: "",
    },
    CommandItem {
        id: "theme",
        section: "System",
        label: "Switch theme",
        hint: "",
    },
    CommandItem {
        id: "help",
        section: "System",
        label: "Help",
        hint: "",
    },
    CommandItem {
        id: "docs",
        section: "System",
        label: "Open docs",
        hint: "",
    },
    CommandItem {
        id: "quit",
        section: "System",
        label: "Exit the app",
        hint: "ctrl+x d, ctrl+d, ctrl+q",
    },
    CommandItem {
        id: "devtools",
        section: "System",
        label: "Toggle console",
        hint: "",
    },
    // Session
    CommandItem {
        id: "btw",
        section: "Session",
        label: "Ask a side question",
        hint: "One-shot answer from the session",
    },
    CommandItem {
        id: "editor",
        section: "Session",
        label: "Open editor",
        hint: "ctrl+x e",
    },
    CommandItem {
        id: "workspaces",
        section: "Session",
        label: "Manage workspaces",
        hint: "",
    },
    CommandItem {
        id: "new_session",
        section: "Session",
        label: "New session",
        hint: "",
    },
    CommandItem {
        id: "clear",
        section: "Session",
        label: "Clear session",
        hint: "",
    },
    CommandItem {
        id: "copy",
        section: "Session",
        label: "Copy last assistant reply",
        hint: "",
    },
    CommandItem {
        id: "delete",
        section: "Session",
        label: "Close session or project",
        hint: "",
    },
    CommandItem {
        id: "close_tab",
        section: "Session",
        label: "Close tab",
        hint: "",
    },
    CommandItem {
        id: "reopen_tab",
        section: "Session",
        label: "Reopen closed tab",
        hint: "ctrl+shift+t",
    },
    // Prompt
    CommandItem {
        id: "queue",
        section: "Prompt",
        label: "Queue prompt",
        hint: "ctrl+x enter",
    },
    CommandItem {
        id: "skills",
        section: "Prompt",
        label: "Skills",
        hint: "",
    },
    // Agent
    CommandItem {
        id: "mode",
        section: "Agent",
        label: "Switch agent",
        hint: "ctrl+x a",
    },
    CommandItem {
        id: "mcp",
        section: "Agent",
        label: "MCP servers",
        hint: "",
    },
    CommandItem {
        id: "variant",
        section: "Agent",
        label: "Variant cycle",
        hint: "ctrl+t",
    },
    // Integration
    CommandItem {
        id: "connect",
        section: "Integration",
        label: "Connect an integration",
        hint: "",
    },
];

#[derive(Clone, Copy, Debug)]
pub struct IntegrationItem {
    pub section: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
}

pub const INTEGRATIONS: &[IntegrationItem] = &[IntegrationItem {
    section: "Built-in",
    name: "Ditch dGPU Engine",
    subtitle: "In-process native runtime (external APIs disabled)",
}];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingKey {
    // Appearance
    Theme,
    ColorMode,
    Animations,
    // Session
    Sidebar,
    Scrollbar,
    ScrollOnSend,
    Thinking,
    Markdown,
    ToolGrouping,
    Verbosity,
    TranscriptImages,
    Tps,
    NewSessionLocation,
    Permissions,
    // Tabs
    TabsMode,
    TabsScope,
    TabsLayout,
    TabsIndicators,
    // Explorer
    FileTree,
    SinglePatch,
    // Input
    ScrollSpeed,
    Acceleration,
    Mouse,
    EditorContext,
    LargePastes,
    ImagePreviews,
    ShortcutHints,
    LeaderTimeout,
    // Alerts
    Notifications,
    Sounds,
    Volume,
    ReleaseHighlights,
    // Terminal
    WindowTitle,
    CopyBehavior,
    // Debug / Developer
    DeveloperTools,
}

#[derive(Clone, Copy, Debug)]
pub struct SettingDef {
    pub key: SettingKey,
    pub section: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub options: &'static [&'static str],
    pub default_idx: usize,
}

pub const SETTINGS_DEFS: &[SettingDef] = &[
    // Appearance
    SettingDef {
        key: SettingKey::Theme,
        section: "Appearance",
        label: "Theme",
        description: "Color theme used across the interface",
        options: &["ditch", "minimal", "nord"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::ColorMode,
        section: "Appearance",
        label: "Color mode",
        description: "Light or dark terminal surface palette",
        options: &["dark", "light"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Animations,
        section: "Appearance",
        label: "Animations",
        description: "Enable subtle transitions and spinner frames",
        options: &["on", "off"],
        default_idx: 0,
    },
    // Session
    SettingDef {
        key: SettingKey::Sidebar,
        section: "Session",
        label: "Sidebar",
        description: "Whether the sidebar shows when there is room",
        options: &["auto", "on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Scrollbar,
        section: "Session",
        label: "Scrollbar",
        description: "Show a minimal scrollbar indicator in long transcripts",
        options: &["off", "on"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::ScrollOnSend,
        section: "Session",
        label: "Scroll on send",
        description: "Scroll behavior after sending a prompt",
        options: &["jump to latest", "keep position"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Thinking,
        section: "Session",
        label: "Thinking",
        description: "Show or hide model reasoning blocks",
        options: &["hide", "show"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Markdown,
        section: "Session",
        label: "Markdown",
        description: "Render formatted markdown or raw source",
        options: &["rendered", "raw"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::ToolGrouping,
        section: "Session",
        label: "Tool grouping",
        description: "How consecutive tool calls are grouped",
        options: &["auto", "flat", "expanded"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Verbosity,
        section: "Session",
        label: "Verbosity",
        description: "Level of detail shown for tool output",
        options: &["low", "medium", "high"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::TranscriptImages,
        section: "Session",
        label: "Transcript images",
        description: "Render image previews inline in transcripts",
        options: &["off", "on"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Tps,
        section: "Session",
        label: "TPS",
        description: "Show tokens-per-second throughput on responses",
        options: &["on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::NewSessionLocation,
        section: "Session",
        label: "New session location",
        description: "Directory new sessions start in",
        options: &["launch directory", "project root", "ask"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Permissions,
        section: "Session",
        label: "Permissions",
        description: "How tool approval prompts are handled",
        options: &["auto accept", "prompt", "strict"],
        default_idx: 1,
    },
    // Tabs
    SettingDef {
        key: SettingKey::TabsMode,
        section: "Tabs",
        label: "Mode",
        description: "Show session tab bar at the top of the workspace",
        options: &["on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::TabsScope,
        section: "Tabs",
        label: "Scope",
        description: "Which sessions appear in the tab bar",
        options: &["current directory", "all projects"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::TabsLayout,
        section: "Tabs",
        label: "Layout",
        description: "Orientation of session tabs",
        options: &["horizontal", "compact"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::TabsIndicators,
        section: "Tabs",
        label: "Indicators",
        description: "Decorations displayed on each tab",
        options: &["status icons", "minimal", "off"],
        default_idx: 0,
    },
    // Explorer
    SettingDef {
        key: SettingKey::FileTree,
        section: "Explorer",
        label: "File tree",
        description: "Show project file tree in the explorer pane",
        options: &["auto", "on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::SinglePatch,
        section: "Explorer",
        label: "Single patch",
        description: "Combine multi-file edits into a single unified diff",
        options: &["on", "off"],
        default_idx: 0,
    },
    // Input
    SettingDef {
        key: SettingKey::ScrollSpeed,
        section: "Input",
        label: "Scroll speed",
        description: "Lines scrolled per mouse wheel tick",
        options: &["1.50", "2.50", "3.50", "5.00"],
        default_idx: 2,
    },
    SettingDef {
        key: SettingKey::Acceleration,
        section: "Input",
        label: "Acceleration",
        description: "Accelerate scrolling during rapid wheel input",
        options: &["off", "on"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Mouse,
        section: "Input",
        label: "Mouse",
        description: "Enable mouse wheel scrolling and click support",
        options: &["on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::EditorContext,
        section: "Input",
        label: "Editor context",
        description: "Whether your editor's selection is added to prompts",
        options: &["on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::LargePastes,
        section: "Input",
        label: "Large pastes",
        description: "Collapse large pasted blocks into compact chips",
        options: &["compact", "expand"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::ImagePreviews,
        section: "Input",
        label: "Image attachment count",
        description: "Show count badge for attached images in the composer",
        options: &["off", "on"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::ShortcutHints,
        section: "Input",
        label: "Shortcut hints",
        description: "Show inline keybinding hints beneath the composer",
        options: &["on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::LeaderTimeout,
        section: "Input",
        label: "Leader timeout",
        description: "Time window to complete a ctrl+x chord",
        options: &["1000 ms", "2000 ms", "3000 ms", "5000 ms"],
        default_idx: 1,
    },
    // Alerts
    SettingDef {
        key: SettingKey::Notifications,
        section: "Alerts",
        label: "Notifications",
        description: "Send terminal bell or desktop notifications",
        options: &["off", "on"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Sounds,
        section: "Alerts",
        label: "Sounds",
        description: "Play subtle audio cues on completion or approval",
        options: &["off", "on"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::Volume,
        section: "Alerts",
        label: "Volume",
        description: "Output volume for audio notifications",
        options: &["0%", "25%", "45%", "75%", "100%"],
        default_idx: 2,
    },
    SettingDef {
        key: SettingKey::ReleaseHighlights,
        section: "Alerts",
        label: "Release highlights",
        description: "Show new feature notes after updates",
        options: &["on", "off"],
        default_idx: 0,
    },
    // Terminal
    SettingDef {
        key: SettingKey::WindowTitle,
        section: "Terminal",
        label: "Window title",
        description: "Update terminal title with active session name",
        options: &["on", "off"],
        default_idx: 0,
    },
    SettingDef {
        key: SettingKey::CopyBehavior,
        section: "Terminal",
        label: "Copy behavior",
        description: "Clipboard mechanism used for copy actions",
        options: &["both", "osc52", "native"],
        default_idx: 0,
    },
    // Debug / Developer
    SettingDef {
        key: SettingKey::DeveloperTools,
        section: "Debug / Developer",
        label: "Developer tools",
        description: "Whether the developer tools bar is shown",
        options: &["on", "off"],
        default_idx: 0,
    },
];

impl SettingKey {
    pub fn config_key(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::ColorMode => "color_mode",
            Self::Animations => "animations",
            Self::Sidebar => "sidebar",
            Self::Scrollbar => "scrollbar",
            Self::ScrollOnSend => "scroll_on_send",
            Self::Thinking => "thinking",
            Self::Markdown => "markdown",
            Self::ToolGrouping => "tool_grouping",
            Self::Verbosity => "verbosity",
            Self::TranscriptImages => "transcript_images",
            Self::Tps => "tps",
            Self::NewSessionLocation => "new_session_location",
            Self::Permissions => "permissions",
            Self::TabsMode => "tabs_mode",
            Self::TabsScope => "tabs_scope",
            Self::TabsLayout => "tabs_layout",
            Self::TabsIndicators => "tabs_indicators",
            Self::FileTree => "file_tree",
            Self::SinglePatch => "single_patch",
            Self::ScrollSpeed => "scroll_speed",
            Self::Acceleration => "acceleration",
            Self::Mouse => "mouse",
            Self::EditorContext => "editor_context",
            Self::LargePastes => "large_pastes",
            Self::ImagePreviews => "image_previews",
            Self::ShortcutHints => "shortcut_hints",
            Self::LeaderTimeout => "leader_timeout",
            Self::Notifications => "notifications",
            Self::Sounds => "sounds",
            Self::Volume => "volume",
            Self::ReleaseHighlights => "release_highlights",
            Self::WindowTitle => "window_title",
            Self::CopyBehavior => "copy_behavior",
            Self::DeveloperTools => "developer_tools",
        }
    }
}

pub struct SettingsState {
    indices: Vec<usize>,
}

impl SettingsState {
    pub fn new() -> Self {
        Self {
            indices: SETTINGS_DEFS.iter().map(|d| d.default_idx).collect(),
        }
    }

    pub fn to_map(&self) -> std::collections::BTreeMap<String, String> {
        let mut map = std::collections::BTreeMap::new();
        for (i, def) in SETTINGS_DEFS.iter().enumerate() {
            map.insert(
                def.key.config_key().to_owned(),
                def.options[self.indices[i] % def.options.len()].to_owned(),
            );
        }
        map
    }

    pub fn apply_map(&mut self, map: &std::collections::BTreeMap<String, String>) {
        for (i, def) in SETTINGS_DEFS.iter().enumerate() {
            if let Some(val) = map.get(def.key.config_key()) {
                if let Some(opt_idx) = def.options.iter().position(|&o| o == val.as_str()) {
                    self.indices[i] = opt_idx;
                }
            }
        }
    }

    pub fn scroll_step(&self, accelerated: bool) -> u16 {
        let base = match self.value(SettingKey::ScrollSpeed) {
            "1.50" => 2u16,
            "2.50" => 3u16,
            "5.00" => 5u16,
            _ => 4u16,
        };
        if accelerated && self.is_on(SettingKey::Acceleration) {
            base.saturating_mul(2)
        } else {
            base
        }
    }

    pub fn value(&self, key: SettingKey) -> &'static str {
        let pos = SETTINGS_DEFS.iter().position(|d| d.key == key).unwrap_or(0);
        let def = &SETTINGS_DEFS[pos];
        def.options[self.indices[pos] % def.options.len()]
    }

    pub fn value_by_def_idx(&self, pos: usize) -> &'static str {
        let def = &SETTINGS_DEFS[pos];
        def.options[self.indices[pos] % def.options.len()]
    }

    pub fn cycle(&mut self, pos: usize, forward: bool) -> &'static str {
        let def = &SETTINGS_DEFS[pos];
        let len = def.options.len();
        self.indices[pos] = if forward {
            (self.indices[pos] + 1) % len
        } else {
            (self.indices[pos] + len - 1) % len
        };
        def.options[self.indices[pos]]
    }

    pub fn set_value(&mut self, key: SettingKey, val: &str) {
        if let Some(pos) = SETTINGS_DEFS.iter().position(|d| d.key == key) {
            if let Some(opt_idx) = SETTINGS_DEFS[pos].options.iter().position(|&o| o == val) {
                self.indices[pos] = opt_idx;
            }
        }
    }

    pub fn is_on(&self, key: SettingKey) -> bool {
        self.value(key) == "on"
    }

    pub fn leader_timeout_ms(&self) -> u64 {
        let s = self.value(SettingKey::LeaderTimeout);
        s.split_whitespace()
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or(2000)
    }
}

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
    pub closed_tabs: Vec<Session>,
    pub selected_session: usize,
    pub active_session: Option<Session>,
    pub active_tab_is_new: bool,
    pub input: String,
    pub cursor_pos: usize,
    pub pasted_blocks: Vec<(String, String)>,
    pub attachments: Vec<String>,
    pub queued_prompts: Vec<String>,
    pub mode: AgentMode,
    pub model: String,
    pub provider: String,
    pub variant_idx: usize,
    pub endpoint: String,
    pub endpoint_ok: bool,
    pub daemon_ok: bool,
    pub models: Vec<ModelListEntry>,
    pub models_dir: Option<String>,
    pub files: Vec<String>,
    pub git_branch: String,
    pub diff_cache: String,
    pub streaming_text: String,
    pub streaming_reasoning: String,
    pub live_tools: Vec<LiveTool>,
    pub is_busy: bool,
    pub scroll: u16,
    pub modal: Modal,
    pub status_msg: String,
    pub theme: Theme,
    pub settings: SettingsState,
    pub slash_selected: usize,
    pub slash_dismissed: bool,
    pub leader_pending: Option<Instant>,
    pub pending_approvals: Vec<PendingApproval>,
    pub project_root: String,
    pub launch_dir: String,
    pub last_seen_version: String,
    pub last_wheel_at: Option<Instant>,
    pub btw_mode: bool,
    pub frame_tick: u64,
    pub last_window_title: String,
}

impl AppState {
    pub fn new() -> Self {
        let settings = SettingsState::new();
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| ".".into());
        Self {
            sessions: Vec::new(),
            closed_tabs: Vec::new(),
            selected_session: 0,
            active_session: None,
            active_tab_is_new: true,
            input: String::new(),
            cursor_pos: 0,
            pasted_blocks: Vec::new(),
            attachments: Vec::new(),
            queued_prompts: Vec::new(),
            mode: AgentMode::Build,
            model: "ditch-local".into(),
            provider: "Local".into(),
            variant_idx: 0,
            endpoint: ditch_core::BUILTIN_ENGINE_URI.into(),
            endpoint_ok: false,
            daemon_ok: false,
            models: Vec::new(),
            models_dir: None,
            files: Vec::new(),
            git_branch: detect_git_branch(),
            diff_cache: String::new(),
            streaming_text: String::new(),
            streaming_reasoning: String::new(),
            live_tools: Vec::new(),
            is_busy: false,
            scroll: 0,
            modal: Modal::None,
            status_msg: "Ready".into(),
            theme: Theme::ditch_dark(),
            settings,
            slash_selected: 0,
            slash_dismissed: false,
            leader_pending: None,
            pending_approvals: Vec::new(),
            project_root: cwd.clone(),
            launch_dir: cwd,
            last_seen_version: String::new(),
            last_wheel_at: None,
            btw_mode: false,
            frame_tick: 0,
            last_window_title: String::new(),
        }
    }

    pub fn active_session_id(&self) -> Option<Uuid> {
        if self.active_tab_is_new {
            None
        } else {
            self.active_session.as_ref().map(|s| s.id)
        }
    }

    pub fn variant(&self) -> &'static str {
        VARIANTS[self.variant_idx % VARIANTS.len()]
    }

    pub fn cycle_variant(&mut self) {
        self.variant_idx = (self.variant_idx + 1) % VARIANTS.len();
        self.status_msg = format!("Variant: {}", self.variant());
    }

    pub fn sync_theme_from_settings(&mut self) {
        let name = match self.settings.value(SettingKey::Theme) {
            "minimal" => ThemeName::Minimal,
            "nord" => ThemeName::Nord,
            _ => ThemeName::Ditch,
        };
        let kind = match self.settings.value(SettingKey::ColorMode) {
            "light" => ThemeKind::Light,
            _ => ThemeKind::Dark,
        };
        self.theme = Theme::from_config(name, kind);
    }

    pub fn short_project_path(&self) -> String {
        let home = std::env::var("HOME").unwrap_or_default();
        let display = if !home.is_empty() && self.project_root.starts_with(&home) {
            format!("~{}", &self.project_root[home.len()..])
        } else {
            self.project_root.clone()
        };
        if self.git_branch.is_empty() {
            display
        } else {
            format!("{display}:{}", self.git_branch)
        }
    }

    pub fn slash_popup_active(&self) -> bool {
        matches!(self.modal, Modal::None) && self.input.starts_with('/') && !self.slash_dismissed
    }

    pub fn filtered_slash(&self) -> Vec<&'static SlashCommand> {
        let q = self.input.trim().to_lowercase();
        let token = q.split_whitespace().next().unwrap_or("");
        SLASH_COMMANDS
            .iter()
            .filter(|c| {
                token.is_empty()
                    || c.name.contains(token)
                    || c.desc
                        .to_lowercase()
                        .contains(token.trim_start_matches('/'))
            })
            .collect()
    }

    pub fn filtered_palette(query: &str) -> Vec<&'static CommandItem> {
        let q = query.trim().to_lowercase();
        PALETTE_COMMANDS
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.label.to_lowercase().contains(&q)
                    || c.section.to_lowercase().contains(&q)
                    || c.id.contains(&q)
            })
            .collect()
    }

    pub fn filtered_integrations(query: &str) -> Vec<&'static IntegrationItem> {
        let q = query.trim().to_lowercase();
        INTEGRATIONS
            .iter()
            .filter(|i| {
                q.is_empty()
                    || i.name.to_lowercase().contains(&q)
                    || i.section.to_lowercase().contains(&q)
                    || i.subtitle.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn filtered_settings(query: &str) -> Vec<(usize, &'static SettingDef)> {
        let q = query.trim().to_lowercase();
        SETTINGS_DEFS
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                q.is_empty()
                    || d.label.to_lowercase().contains(&q)
                    || d.section.to_lowercase().contains(&q)
                    || d.description.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn filtered_models(&self, query: &str) -> Vec<&ModelListEntry> {
        let q = query.trim().to_lowercase();
        self.models.iter().filter(|m| m.matches(&q)).collect()
    }

    pub fn filtered_files(&self, query: &str) -> Vec<&String> {
        let q = query.trim().to_lowercase();
        self.files
            .iter()
            .filter(|f| q.is_empty() || f.to_lowercase().contains(&q))
            .take(40)
            .collect()
    }

    pub fn insert_char(&mut self, c: char) {
        let byte_idx = char_to_byte_idx(&self.input, self.cursor_pos);
        self.input.insert(byte_idx, c);
        self.cursor_pos += 1;
        if self.input.starts_with('/') {
            self.slash_dismissed = false;
            self.slash_selected = 0;
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor_pos > 0 {
            self.cursor_pos -= 1;
            let start = char_to_byte_idx(&self.input, self.cursor_pos);
            let end = char_to_byte_idx(&self.input, self.cursor_pos + 1);
            self.input.replace_range(start..end, "");
            if !self.input.starts_with('/') {
                self.slash_dismissed = false;
            }
            self.slash_selected = 0;
        }
    }

    pub fn delete_char(&mut self) {
        let len = self.input.chars().count();
        if self.cursor_pos < len {
            let start = char_to_byte_idx(&self.input, self.cursor_pos);
            let end = char_to_byte_idx(&self.input, self.cursor_pos + 1);
            self.input.replace_range(start..end, "");
        }
    }

    pub fn insert_compact_paste(&mut self, text: String) -> String {
        let idx = self.pasted_blocks.len() + 1;
        let token = format!("[paste#{idx}: {} chars]", text.chars().count());
        self.pasted_blocks.push((token.clone(), text));
        for c in token.chars() {
            self.insert_char(c);
        }
        token
    }

    pub fn expand_pastes(&mut self, mut text: String) -> String {
        for (token, full) in self.pasted_blocks.drain(..) {
            if text.contains(&token) {
                text = text.replace(&token, &full);
            }
        }
        text
    }

    pub fn clear_input(&mut self) {
        self.input.clear();
        self.cursor_pos = 0;
        self.slash_selected = 0;
        self.slash_dismissed = false;
    }

    pub fn input_before_cursor(&self) -> &str {
        let b = char_to_byte_idx(&self.input, self.cursor_pos);
        &self.input[..b]
    }

    pub fn input_after_cursor(&self) -> &str {
        let b = char_to_byte_idx(&self.input, self.cursor_pos);
        &self.input[b..]
    }

    pub fn is_leader_active(&mut self) -> bool {
        if let Some(started) = self.leader_pending {
            if started.elapsed().as_millis() as u64 <= self.settings.leader_timeout_ms() {
                return true;
            }
            self.leader_pending = None;
        }
        false
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

fn detect_git_branch() -> String {
    if let Ok(head) = std::fs::read_to_string(".git/HEAD") {
        let h = head.trim();
        if let Some(branch) = h.strip_prefix("ref: refs/heads/") {
            return branch.to_owned();
        }
        if h.len() >= 7 {
            return h[..7].to_owned();
        }
    }
    std::process::Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::PALETTE_COMMANDS;
    use std::collections::HashSet;

    #[test]
    fn palette_command_ids_are_unique() {
        let mut seen = HashSet::new();
        for cmd in PALETTE_COMMANDS {
            assert!(
                seen.insert(cmd.id),
                "duplicate PALETTE_COMMANDS id: {}",
                cmd.id
            );
        }
    }
}

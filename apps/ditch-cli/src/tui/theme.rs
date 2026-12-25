use ratatui::style::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Dark,
    Light,
}

impl ThemeKind {
    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::Dark => "dark",
            ThemeKind::Light => "light",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeName {
    OpenCode,
    Minimal,
    Nord,
}

impl ThemeName {
    pub fn label(self) -> &'static str {
        match self {
            ThemeName::OpenCode => "opencode",
            ThemeName::Minimal => "minimal",
            ThemeName::Nord => "nord",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub kind: ThemeKind,
    pub name: ThemeName,
    pub bg: Color,
    pub surface: Color,
    pub panel: Color,
    pub elevated: Color,
    pub border: Color,
    pub border_focus: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub selection_bg: Color,
    pub selection_fg: Color,
    pub agent_build: Color,
    pub agent_plan: Color,
    pub warn: Color,
    pub error: Color,
    pub success: Color,
}

impl Theme {
    pub fn from_config(name: ThemeName, kind: ThemeKind) -> Self {
        match (name, kind) {
            (ThemeName::OpenCode, ThemeKind::Dark) => Self::opencode_dark(),
            (ThemeName::Minimal, ThemeKind::Dark) => Self::minimal_dark(),
            (ThemeName::Nord, ThemeKind::Dark) => Self::nord_dark(),
            (_, ThemeKind::Light) => Self::light(name),
        }
    }

    pub fn opencode_dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            name: ThemeName::OpenCode,
            bg: Color::Rgb(0x0A, 0x0A, 0x0A),
            surface: Color::Rgb(0x0D, 0x0D, 0x0D),
            panel: Color::Rgb(0x1A, 0x1A, 0x1A),
            elevated: Color::Rgb(0x1E, 0x1E, 0x1E),
            border: Color::Rgb(0x28, 0x28, 0x28),
            border_focus: Color::Rgb(0x3E, 0x3E, 0x44),
            text: Color::Rgb(0xF5, 0xF5, 0xF5),
            text_secondary: Color::Rgb(0xA4, 0xA4, 0xA4),
            text_muted: Color::Rgb(0x7A, 0x7A, 0x7A),
            accent: Color::Rgb(0x5C, 0x7C, 0xFA),
            selection_bg: Color::Rgb(0x62, 0x72, 0xE4),
            selection_fg: Color::Rgb(0xFF, 0xFF, 0xFF),
            agent_build: Color::Rgb(0x5C, 0x7C, 0xFA),
            agent_plan: Color::Rgb(0xE0, 0xA8, 0x4B),
            warn: Color::Rgb(0xF5, 0x9E, 0x0B),
            error: Color::Rgb(0xEF, 0x44, 0x44),
            success: Color::Rgb(0x4A, 0xDE, 0x80),
        }
    }

    pub fn minimal_dark() -> Self {
        Self {
            name: ThemeName::Minimal,
            selection_bg: Color::Rgb(0x3F, 0x4E, 0x8C),
            accent: Color::Rgb(0xE5, 0xE5, 0xE5),
            agent_build: Color::Rgb(0x9C, 0xA3, 0xAF),
            ..Self::opencode_dark()
        }
    }

    pub fn nord_dark() -> Self {
        Self {
            name: ThemeName::Nord,
            bg: Color::Rgb(0x16, 0x1A, 0x20),
            surface: Color::Rgb(0x1A, 0x1F, 0x26),
            panel: Color::Rgb(0x23, 0x29, 0x33),
            elevated: Color::Rgb(0x28, 0x2F, 0x3A),
            border: Color::Rgb(0x3B, 0x42, 0x52),
            border_focus: Color::Rgb(0x4C, 0x56, 0x6A),
            accent: Color::Rgb(0x88, 0xC0, 0xD0),
            selection_bg: Color::Rgb(0x5E, 0x81, 0xAC),
            selection_fg: Color::Rgb(0xEC, 0xEF, 0xF4),
            agent_build: Color::Rgb(0x81, 0xA1, 0xC1),
            agent_plan: Color::Rgb(0xEB, 0xCB, 0x8B),
            success: Color::Rgb(0xA3, 0xBE, 0x8C),
            warn: Color::Rgb(0xEB, 0xCB, 0x8B),
            error: Color::Rgb(0xBF, 0x61, 0x6A),
            ..Self::opencode_dark()
        }
    }

    pub fn light(name: ThemeName) -> Self {
        Self {
            kind: ThemeKind::Light,
            name,
            bg: Color::Rgb(0xF6, 0xF6, 0xF4),
            surface: Color::Rgb(0xEE, 0xEE, 0xEB),
            panel: Color::Rgb(0xFF, 0xFF, 0xFF),
            elevated: Color::Rgb(0xFA, 0xFA, 0xF8),
            border: Color::Rgb(0xD4, 0xD4, 0xCF),
            border_focus: Color::Rgb(0x8E, 0x8E, 0x86),
            text: Color::Rgb(0x12, 0x12, 0x12),
            text_secondary: Color::Rgb(0x4E, 0x4E, 0x48),
            text_muted: Color::Rgb(0x73, 0x73, 0x6C),
            accent: Color::Rgb(0x4C, 0x63, 0xD2),
            selection_bg: Color::Rgb(0x4C, 0x63, 0xD2),
            selection_fg: Color::Rgb(0xFF, 0xFF, 0xFF),
            agent_build: Color::Rgb(0x4C, 0x63, 0xD2),
            agent_plan: Color::Rgb(0xB4, 0x53, 0x09),
            warn: Color::Rgb(0xB4, 0x53, 0x09),
            error: Color::Rgb(0xDC, 0x26, 0x26),
            success: Color::Rgb(0x16, 0xA3, 0x4A),
        }
    }
}

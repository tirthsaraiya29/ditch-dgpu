use ratatui::style::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Dark,
    Light,
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub kind: ThemeKind,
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
    pub accent_ink: Color,
    pub warn: Color,
    pub error: Color,
    pub success: Color,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            bg: Color::Rgb(0x09, 0x09, 0x09),
            surface: Color::Rgb(0x10, 0x10, 0x10),
            panel: Color::Rgb(0x15, 0x15, 0x15),
            elevated: Color::Rgb(0x1B, 0x1B, 0x1B),
            border: Color::Rgb(0x2E, 0x2E, 0x2E),
            border_focus: Color::Rgb(0x5A, 0x5A, 0x5A),
            text: Color::Rgb(0xF1, 0xF1, 0xF1),
            text_secondary: Color::Rgb(0xB0, 0xB0, 0xB0),
            text_muted: Color::Rgb(0x88, 0x88, 0x88),
            accent: Color::Rgb(0xE6, 0xE6, 0xE6),
            accent_ink: Color::Rgb(0x09, 0x09, 0x09),
            warn: Color::Rgb(0xD6, 0xA4, 0x5B),
            error: Color::Rgb(0xD6, 0x6B, 0x6B),
            success: Color::Rgb(0x82, 0xA9, 0x8A),
        }
    }

    pub fn light() -> Self {
        Self {
            kind: ThemeKind::Light,
            bg: Color::Rgb(0xF7, 0xF7, 0xF5),
            surface: Color::Rgb(0xFF, 0xFF, 0xFF),
            panel: Color::Rgb(0xF0, 0xF0, 0xEC),
            elevated: Color::Rgb(0xE8, 0xE8, 0xE3),
            border: Color::Rgb(0xC7, 0xC7, 0xC0),
            border_focus: Color::Rgb(0x5A, 0x5A, 0x54),
            text: Color::Rgb(0x12, 0x12, 0x12),
            text_secondary: Color::Rgb(0x4A, 0x4A, 0x46),
            text_muted: Color::Rgb(0x62, 0x62, 0x5C),
            accent: Color::Rgb(0x1A, 0x1A, 0x1A),
            accent_ink: Color::Rgb(0xF7, 0xF7, 0xF5),
            warn: Color::Rgb(0x8C, 0x5E, 0x14),
            error: Color::Rgb(0xA1, 0x30, 0x30),
            success: Color::Rgb(0x2E, 0x6A, 0x42),
        }
    }

    pub fn toggled(self) -> Self {
        match self.kind {
            ThemeKind::Dark => Self::light(),
            ThemeKind::Light => Self::dark(),
        }
    }
}

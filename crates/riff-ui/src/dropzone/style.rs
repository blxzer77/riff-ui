use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode};

pub(super) const MAX_WIDTH: Pixels = px(520.);
pub(super) const STACK_WIDTH: Pixels = px(64.);
pub(super) const STACK_HEIGHT: Pixels = px(50.);

#[derive(Clone)]
pub(super) struct DropzoneLook {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub area: Hsla,
    pub dash: Hsla,
    pub hover: Hsla,
    pub track: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub danger: Hsla,
    pub sheet: Hsla,
    pub focus: Hsla,
    pub card_shadows: Vec<BoxShadow>,
}

impl DropzoneLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            tray: if dark {
                paint::hex(0x111113)
            } else {
                paint::hex(0xf0f0f0)
            },
            card: theme.surface,
            line: if dark {
                paint::hex(0x2a2a2e)
            } else {
                paint::hex(0xececec)
            },
            ink: theme.ink,
            text: if dark {
                paint::hex(0xc8c8cc)
            } else {
                paint::hex(0x404040)
            },
            muted: theme.muted,
            faint: theme.placeholder,
            area: if dark {
                paint::hex(0x1d1d20)
            } else {
                paint::hex(0xfafafa)
            },
            dash: if dark {
                paint::hex(0x38383d)
            } else {
                paint::hex(0xd9d9dc)
            },
            hover: if dark {
                paint::hex(0x222225)
            } else {
                paint::hex(0xe6e6e7)
            },
            track: if dark {
                paint::hex(0x2a2a2e)
            } else {
                paint::hex(0xefeff1)
            },
            accent: theme.blue,
            accent_soft: theme.blue.opacity(if dark { 0.08 } else { 0.06 }),
            danger: theme.red,
            sheet: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xffffff)
            },
            focus: theme.focus,
            card_shadows: theme.shadow_card.clone(),
        }
    }
}

/// Extension badge color per file category (`pdf`, spreadsheets, docs, images, video/audio, slides).
pub(super) fn ext_badge_color(name: &str) -> Hsla {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => paint::hex(0xf04438),
        "xls" | "xlsx" | "csv" | "numbers" => paint::hex(0x1e8a4f),
        "doc" | "docx" | "txt" | "md" | "pages" | "rtf" => paint::hex(0x4fb0fe),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "heic" | "avif" => paint::hex(0xa651f0),
        "mp4" | "mov" | "webm" | "mp3" | "wav" => paint::hex(0xe2720e),
        "ppt" | "pptx" | "key" => paint::hex(0xe6730e),
        _ => paint::hex(0x8f8f8f),
    }
}

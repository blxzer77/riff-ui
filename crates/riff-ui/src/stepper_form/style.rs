use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const MAX_WIDTH: Pixels = px(520.);

#[derive(Clone)]
pub(super) struct StepperLook {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub edge: Hsla,
    pub field: Hsla,
    pub hover: Hsla,
    pub chip: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub danger: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub ring: Hsla,
    pub card_shadows: Vec<BoxShadow>,
}

impl StepperLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            tray: if dark {
                paint::hex(0x111113)
            } else {
                paint::hex(0xf0f0f0)
            },
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            text: if dark {
                paint::hex(0xc8c8cc)
            } else {
                paint::hex(0x404040)
            },
            muted: theme.muted,
            faint: theme.placeholder,
            edge: theme.border_strong,
            field: if dark {
                paint::hex(0x1d1d20)
            } else {
                theme.surface
            },
            hover: theme.subtle,
            chip: theme.subtle,
            accent: theme.blue,
            accent_soft: paint::hex(0x0190fe).opacity(if dark { 0.08 } else { 0.05 }),
            danger: theme.red,
            primary: theme.primary,
            on_primary: theme.on_primary,
            ring: if dark {
                paint::rgba(255, 255, 255, 0.08)
            } else {
                paint::rgba(23, 23, 23, 0.08)
            },
            card_shadows: vec![
                css_shadow(0., 0., 0., theme.border),
                css_shadow(0., 1., 2., paint::rgba(0, 0, 0, 0.04)),
            ],
        }
    }
}

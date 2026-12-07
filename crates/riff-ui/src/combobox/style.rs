use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const FIELD_MIN_HEIGHT: Pixels = px(40.);
pub(super) const FIELD_MAX_HEIGHT: Pixels = px(140.);
pub(super) const CHIP_HEIGHT: Pixels = px(28.);
pub(super) const CHIP_RADIUS: Pixels = px(8.);
pub(super) const CHIP_MAX_WIDTH: Pixels = px(168.);
pub(super) const TOGGLE_SIZE: Pixels = px(28.);
pub(super) const TRAY_PAD: Pixels = px(4.);
pub(super) const TRAY_RADIUS: Pixels = px(18.);
pub(super) const CARD_RADIUS: Pixels = px(14.);
pub(super) const LIST_MAX_HEIGHT: Pixels = px(300.);
pub(super) const OPTION_HEIGHT: Pixels = px(36.);
pub(super) const OPTION_RADIUS: Pixels = px(9.);
pub(super) const FOOTER_HEIGHT: Pixels = px(32.);
pub(super) const DRIFT: Pixels = px(4.);
pub(super) const VIEWPORT_MARGIN: Pixels = px(8.);
pub(super) const PILL_DURATION: Duration = Duration::from_millis(220);
pub(super) const OPEN_DURATION: Duration = Duration::from_millis(240);

#[derive(Clone)]
pub(super) struct ComboboxLook {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub edge: Hsla,
    pub active: Hsla,
    pub chip: Hsla,
    pub chip_line: Hsla,
    pub armed: Hsla,
    pub avatar: Hsla,
    pub avatar_ink: Hsla,
    pub mark: Hsla,
    pub focus: Hsla,
    pub pop_shadows: Vec<BoxShadow>,
}

impl ComboboxLook {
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
            active: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xf0f0f1)
            },
            chip: if dark {
                paint::hex(0x232326)
            } else {
                paint::hex(0xf4f4f5)
            },
            chip_line: if dark {
                paint::hex(0x2f2f34)
            } else {
                paint::hex(0xe6e6e8)
            },
            armed: if dark {
                paint::hex(0x303035)
            } else {
                paint::hex(0xe4e4e7)
            },
            avatar: if dark {
                paint::hex(0x2c2c31)
            } else {
                paint::hex(0xe9e9ec)
            },
            avatar_ink: if dark {
                paint::hex(0xb4b4bb)
            } else {
                paint::hex(0x5b5b62)
            },
            mark: theme.blue.opacity(if dark { 0.24 } else { 0.14 }),
            focus: theme.focus,
            pop_shadows: if dark {
                vec![
                    css_shadow(0., 0., 1., paint::rgba(255, 255, 255, 0.06)),
                    css_shadow(18., 40., -12., paint::rgba(0, 0, 0, 0.6)),
                ]
            } else {
                vec![
                    css_shadow(0., 0., 1., paint::rgba(0, 0, 0, 0.06)),
                    css_shadow(18., 40., -12., paint::rgba(0, 0, 0, 0.18)),
                    css_shadow(4., 12., -4., paint::rgba(0, 0, 0, 0.06)),
                ]
            },
        }
    }
}

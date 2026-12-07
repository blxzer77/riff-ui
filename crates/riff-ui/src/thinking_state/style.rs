use gpui_kit::{Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(440.);
pub(crate) const HEAD_FONT_SIZE: Pixels = px(15.);
pub(crate) const HEAD_LINE_HEIGHT: Pixels = px(21.75);
pub(crate) const BODY_FONT_SIZE: Pixels = px(14.);
pub(crate) const BODY_LINE_HEIGHT: Pixels = px(20.3);
pub(crate) const CHIP_FONT_SIZE: Pixels = px(13.);
pub(crate) const CHIP_LINE_HEIGHT: Pixels = px(18.85);
pub(crate) const CHIP_HEIGHT: Pixels = px(28.);
pub(crate) const FAVICON_SIZE: Pixels = px(18.);
pub(crate) const FAVICON_RADIUS: Pixels = px(5.);
pub(crate) const NODE_WIDTH: Pixels = px(20.);
pub(crate) const NODE_HEIGHT: Pixels = px(21.);
pub(crate) const ICON_SIZE: Pixels = px(18.);
pub(crate) const DOT_SIZE: Pixels = px(7.);

/// Resolved color tokens for [`super::ThinkingState`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub done: Hsla,
    pub shine: Hsla,
    pub dot: Hsla,
    pub focus: Hsla,
    pub head_radius: Pixels,
    pub chip_radius: Pixels,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            text: theme.ink,
            muted: theme.muted,
            line: theme.border,
            chip: theme.subtle,
            chip_hover: if dark { hex(0x313135) } else { hex(0xe6e6e6) },
            done: theme.blue,
            shine: if dark {
                rgba(255, 255, 255, 0.95)
            } else {
                rgba(255, 255, 255, 0.82)
            },
            dot: if dark { hex(0x5c5c61) } else { hex(0xb5b5b5) },
            focus: theme.focus,
            // calc(var(--riff-radius) - 2px) -> 7 - 2 = 5px
            head_radius: (theme.radius - px(2.)).max(px(0.)),
            // calc(var(--riff-radius-sm) + 1px) -> 5 + 1 = 6px
            chip_radius: theme.radius_sm + px(1.),
        }
    }
}

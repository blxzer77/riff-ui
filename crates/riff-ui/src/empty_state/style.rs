use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const PAD_TOP: Pixels = px(48.);
pub(super) const PAD_X: Pixels = px(24.);
pub(super) const PAD_BOTTOM: Pixels = px(52.);
pub(super) const COMPACT_PAD_TOP: Pixels = px(36.);
pub(super) const COMPACT_PAD_X: Pixels = px(18.);
pub(super) const COMPACT_PAD_BOTTOM: Pixels = px(40.);
pub(super) const COMPACT_BREAKPOINT: Pixels = px(560.);

pub(super) const TILE_SIZE: Pixels = px(44.);
pub(super) const TILE_RADIUS: Pixels = px(12.);
pub(super) const ICON_SIZE: Pixels = px(20.);

pub(super) const TITLE_GAP: Pixels = px(16.);
pub(super) const TITLE_FONT_SIZE: Pixels = px(14.);
pub(super) const TITLE_LINE_HEIGHT: Pixels = px(21.);

pub(super) const TEXT_GAP: Pixels = px(4.);
pub(super) const TEXT_MAX_WIDTH: Pixels = px(430.);
pub(super) const TEXT_FONT_SIZE: Pixels = px(13.5);
pub(super) const TEXT_LINE_HEIGHT: Pixels = px(20.);

pub(super) const ACTION_GAP_TOP: Pixels = px(20.);
pub(super) const ACTION_ITEM_GAP: Pixels = px(8.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub title: Hsla,
    pub text: Hsla,
    pub icon: Hsla,
    pub tile: Hsla,
    pub tile_line: Hsla,
    pub tile_shadow: BoxShadow,
    pub frame: Hsla,
    pub line: Hsla,
    pub radius: Pixels,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            title: theme.ink,
            text: theme.muted,
            icon: theme.muted,
            tile: theme.surface,
            tile_line: theme.border,
            tile_shadow: css_shadow(
                1.,
                2.,
                0.,
                paint::rgba(0, 0, 0, if dark { 0.4 } else { 0.06 }),
            ),
            frame: if dark {
                paint::rgba(255, 255, 255, 0.02)
            } else {
                paint::hex(0xfafafa)
            },
            line: theme.border,
            // CSS: calc(var(--riff-radius, 12px) + 4px)
            radius: theme.radius + px(4.),
        }
    }
}

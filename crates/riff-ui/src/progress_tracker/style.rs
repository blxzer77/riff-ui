use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const MAX_WIDTH: Pixels = px(360.);
pub(super) const CARD_PAD_TOP: Pixels = px(22.);
pub(super) const CARD_PAD_X: Pixels = px(16.);
pub(super) const CARD_PAD_BOTTOM: Pixels = px(14.);
pub(super) const HEAD_PAD_X: Pixels = px(6.);
pub(super) const HEAD_GAP: Pixels = px(12.);
pub(super) const TITLE_FONT_SIZE: Pixels = px(16.);
pub(super) const TITLE_LINE_HEIGHT: Pixels = px(20.);
pub(super) const COUNT_FONT_SIZE: Pixels = px(14.);

pub(super) const BAR_HEIGHT: Pixels = px(8.);
pub(super) const BAR_MARGIN_TOP: Pixels = px(16.);
pub(super) const BAR_MARGIN_BOTTOM: Pixels = px(12.);
pub(super) const BAR_MARGIN_X: Pixels = px(6.);

pub(super) const LIST_GAP: Pixels = px(2.);
pub(super) const STEP_PAD_Y: Pixels = px(9.);
pub(super) const STEP_PAD_X: Pixels = px(6.);
pub(super) const STEP_GAP: Pixels = px(12.);
pub(super) const STEP_FONT_SIZE: Pixels = px(15.);
pub(super) const STEP_LINE_HEIGHT: Pixels = px(22.);

pub(super) const CHECK_SIZE: Pixels = px(20.);
pub(super) const CHECK_ICON_SIZE: Pixels = px(14.);
pub(super) const ICON_SIZE: Pixels = px(18.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub ring: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub focus: Hsla,
    pub track: Hsla,
    pub hover: Hsla,
    pub card_radius: Pixels,
    pub step_radius: Pixels,
    pub shadows: Vec<BoxShadow>,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        let shadows = if dark {
            theme.shadow_card.clone()
        } else {
            vec![
                css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.03)),
                css_shadow(8., 24., 0., paint::rgba(0, 0, 0, 0.035)),
            ]
        };
        Self {
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            muted: theme.muted,
            ring: theme.border_strong,
            primary: theme.primary,
            on_primary: theme.on_primary,
            focus: theme.focus,
            track: if dark {
                paint::rgba(255, 255, 255, 0.1)
            } else {
                paint::hex(0xf0f0f0)
            },
            hover: theme.subtle,
            // CSS: calc(var(--riff-radius-lg, 16px) + 4px) -> 10 + 4 = 14px
            card_radius: theme.radius_lg + px(4.),
            // CSS: calc(var(--riff-radius-sm, 7px) + 5px) -> 5 + 5 = 10px
            step_radius: theme.radius_sm + px(5.),
            shadows,
        }
    }
}

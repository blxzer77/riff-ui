use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::field::ring_shadow;
use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const MAX_WIDTH: Pixels = px(380.);
pub(super) const PEEK: Pixels = px(12.);
pub(super) const PATTERN_W: Pixels = px(220.);
pub(super) const PATTERN_H: Pixels = px(160.);

pub(super) const BODY_PAD_TOP: Pixels = px(18.);
pub(super) const BODY_PAD_X: Pixels = px(20.);
pub(super) const BODY_PAD_BOTTOM: Pixels = px(20.);

pub(super) const TOP_MIN_HEIGHT: Pixels = px(26.);
pub(super) const TOP_MARGIN_BOTTOM: Pixels = px(14.);
pub(super) const TOP_GAP: Pixels = px(8.);

pub(super) const BADGE_FONT_SIZE: Pixels = px(11.);
pub(super) const BADGE_LINE_HEIGHT: Pixels = px(18.);
pub(super) const BADGE_PAD_Y: Pixels = px(2.);
pub(super) const BADGE_PAD_X: Pixels = px(9.);

pub(super) const CLOSE_SIZE: Pixels = px(28.);
pub(super) const CLOSE_ICON_SIZE: Pixels = px(16.);

pub(super) const TITLE_FONT_SIZE: Pixels = px(16.);
pub(super) const TITLE_LINE_HEIGHT: Pixels = px(22.);
pub(super) const TEXT_MARGIN_TOP: Pixels = px(6.);
pub(super) const TEXT_FONT_SIZE: Pixels = px(14.);
pub(super) const TEXT_LINE_HEIGHT: Pixels = px(21.);

pub(super) const BTN_MARGIN_TOP: Pixels = px(16.);
pub(super) const BTN_MIN_HEIGHT: Pixels = px(32.);
pub(super) const BTN_PAD_Y: Pixels = px(6.);
pub(super) const BTN_PAD_X: Pixels = px(12.);
pub(super) const BTN_GAP: Pixels = px(8.);
pub(super) const BTN_FONT_SIZE: Pixels = px(13.);
pub(super) const BTN_LINE_HEIGHT: Pixels = px(18.);
pub(super) const ARROW_ICON_SIZE: Pixels = px(14.);

#[derive(Clone, Debug)]
pub(super) struct Look {
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub art: Hsla,
    pub dot: Hsla,
    pub fill: Hsla,
    pub badge_bg: Hsla,
    pub badge_fg: Hsla,
    pub close_hover: Hsla,
    pub btn_bg: Hsla,
    pub btn_hover: Hsla,
    pub btn_shadows: Vec<BoxShadow>,
    pub card_radius: Pixels,
    pub close_radius: Pixels,
    pub btn_radius: Pixels,
    pub card_shadows: Vec<BoxShadow>,
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        let card_shadows = if dark {
            theme.shadow_card.clone()
        } else {
            vec![
                css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.03)),
                css_shadow(8., 24., 0., paint::rgba(0, 0, 0, 0.035)),
            ]
        };
        let btn_shadows = vec![
            ring_shadow(theme.border),
            css_shadow(
                1.,
                2.,
                0.,
                paint::rgba(0, 0, 0, if dark { 0.4 } else { 0.04 }),
            ),
        ];
        Self {
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            muted: theme.muted,
            art: if dark {
                paint::rgba(255, 255, 255, 0.08)
            } else {
                paint::hex(0xe3e3e3)
            },
            dot: if dark {
                paint::rgba(255, 255, 255, 0.22)
            } else {
                paint::hex(0xd4d4d4)
            },
            fill: if dark {
                paint::rgba(255, 255, 255, 0.04)
            } else {
                paint::hex(0xf5f5f5)
            },
            badge_bg: if dark {
                paint::hex(0x2a2a2d)
            } else {
                paint::hex(0xffffff)
            },
            badge_fg: theme.muted,
            close_hover: theme.subtle,
            btn_bg: theme.surface,
            btn_hover: if dark {
                paint::hex(0x313135)
            } else {
                paint::hex(0xf7f7f7)
            },
            btn_shadows,
            // CSS: calc(var(--riff-radius-lg, 16px) + 4px) -> 10 + 4 = 14px
            card_radius: theme.radius_lg + px(4.),
            // CSS: calc(var(--riff-radius-sm, 7px) + 1px) -> 5 + 1 = 6px
            close_radius: theme.radius_sm + px(1.),
            // CSS: calc(var(--riff-radius, 10px) - 1px) -> 7 - 1 = 6px
            btn_radius: theme.radius - px(1.),
            card_shadows,
        }
    }
}

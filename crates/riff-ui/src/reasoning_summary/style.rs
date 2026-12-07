use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(480.);
pub(crate) const NARROW_ROLE_BP: Pixels = px(340.);
pub(crate) const BAR_HEIGHT: Pixels = px(8.);
pub(crate) const BAR_GAP: Pixels = px(3.);
pub(crate) const MINI_BAR_HEIGHT: Pixels = px(4.);
pub(crate) const KIND_BADGE_SIZE: Pixels = px(20.);
pub(crate) const KIND_ICON_SIZE: Pixels = px(13.);
pub(crate) const TILE_SIZE: Pixels = px(22.);
pub(crate) const MARK_SIZE: Pixels = px(16.);
pub(crate) const STEP_ROW_HEIGHT: Pixels = px(30.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub track: Hsla,
    pub tag: Hsla,
    pub mark: Hsla,
    pub shine: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub tile_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };
        let line = if dark { hex(0x2a2a2e) } else { hex(0xececec) };
        let card_shadow = vec![
            ring(line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.30 } else { 0.04 })),
        ];
        let tile_shadow = vec![
            ring(if dark {
                rgba(255, 255, 255, 0.09)
            } else {
                rgba(0, 0, 0, 0.07)
            }),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.05 })),
        ];

        Self {
            card: if dark { hex(0x232326) } else { hex(0xffffff) },
            strong: if dark { hex(0xededed) } else { hex(0x171717) },
            ink: if dark { hex(0xededed) } else { hex(0x171717) },
            text: if dark { hex(0xa1a1a6) } else { hex(0x6b6b6b) },
            muted: if dark { hex(0x7c7c82) } else { hex(0x8a8a8a) },
            line,
            track: if dark { hex(0x2a2a2e) } else { hex(0xf0f0f0) },
            tag: if dark { hex(0x2a2a2e) } else { hex(0xf5f5f5) },
            mark: if dark {
                rgba(77, 141, 255, 0.85)
            } else {
                rgba(0, 96, 226, 0.78)
            },
            shine: if dark {
                rgba(255, 255, 255, 0.92)
            } else {
                rgba(255, 255, 255, 0.84)
            },
            card_shadow,
            tile_shadow,
        }
    }
}

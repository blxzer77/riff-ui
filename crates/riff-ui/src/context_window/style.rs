//! Visual tokens and layout constants for [`crate::context_window`], matching
//! `riff-uiux`'s `context-window.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_MAX_WIDTH: f32 = 360.0;
pub(crate) const NARROW_BP: f32 = 310.0;
pub(crate) const DEFAULT_CELLS: usize = 216;
pub(crate) const DEFAULT_COLUMNS: usize = 36;
pub(crate) const DEFAULT_WARN_AT: f32 = 0.8;
pub(crate) const FULL_THRESHOLD: f64 = 0.95;
pub(crate) const DEFAULT_COMPACT_SHARE: f32 = 0.3;
pub(crate) const CELL_GAP: f32 = 2.0;
pub(crate) const SHIMMER_PERIOD_MS: f32 = 1200.0;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub well: Hsla,
    pub free: Hsla,
    pub palette: [Hsla; 6],
    pub warn: Hsla,
    pub full: Hsla,
    pub full_bg: Hsla,
    pub ok: Hsla,
    pub card_shadow: Vec<BoxShadow>,
}

impl Look {
    pub(crate) fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let line = if dark { hex(0x2a2a2e) } else { hex(0xececec) };
        let card_shadow = vec![
            BoxShadow {
                color: line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.30 } else { 0.04 })),
        ];

        if dark {
            Self {
                dark: true,
                tray: hex(0x111113),
                card: hex(0x19191b),
                ink: hex(0xededed),
                text: hex(0xc8c8cc),
                muted: hex(0x8b8b92),
                well: hex(0x222225),
                free: hex(0x2a2a2e),
                palette: [
                    hex(0xe4e4e7),
                    hex(0x8a8a92),
                    hex(0x55555c),
                    hex(0x4fb0fe),
                    hex(0x90cdfe),
                    hex(0x5f5f66),
                ],
                warn: hex(0xe6c24d),
                full: hex(0xff8a7a),
                full_bg: rgba(255, 107, 95, 0.14),
                ok: hex(0x7dcf9f),
                card_shadow,
            }
        } else {
            Self {
                dark: false,
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                ink: hex(0x171717),
                text: hex(0x404040),
                muted: hex(0x8f8f8f),
                well: hex(0xf4f4f5),
                free: hex(0xededf0),
                palette: [
                    hex(0x26262b),
                    hex(0x8d8d95),
                    hex(0xc4c4ca),
                    hex(0x4fb0fe),
                    hex(0xa9d9ff),
                    hex(0x5f5f66),
                ],
                warn: hex(0xb25e00),
                full: hex(0xc4320a),
                full_bg: rgba(240, 68, 56, 0.10),
                ok: hex(0x1e8a4f),
                card_shadow,
            }
        }
    }
}

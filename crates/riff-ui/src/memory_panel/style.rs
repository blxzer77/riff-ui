use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(380.);
pub(crate) const DEFAULT_MAX_HEIGHT: Pixels = px(360.);
pub(crate) const DEFAULT_UNDO_FOR: Duration = Duration::from_millis(5000);
pub(crate) const HIDE_COUNTS_BP: Pixels = px(340.);
pub(crate) const HIDE_SWITCH_LABEL_BP: Pixels = px(320.);

/// Resolved light/dark palette and shadows for [`super::MemoryPanel`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub well: Hsla,
    pub hover: Hsla,
    pub track: Hsla,
    pub red: Hsla,
    pub red_bg: Hsla,
    pub tag: Hsla,
    pub tag_bg: Hsla,
    pub knob_on: Hsla,
    pub knob_off: Hsla,
    pub on_ink: Hsla,
    pub focus: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub inset_line: Vec<BoxShadow>,
    pub undo_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla, spread: f32, inset: bool| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset,
        };

        if dark {
            let line = hex(0x2a2a2e);
            Self {
                tray: hex(0x111113),
                card: hex(0x19191b),
                line,
                ink: hex(0xededed),
                text: hex(0xc8c8cc),
                muted: hex(0x8b8b92),
                well: hex(0x222225),
                hover: hex(0x2c2c30),
                track: hex(0x3a3a40),
                red: hex(0xff8a7a),
                red_bg: rgba(255, 107, 95, 0.16),
                tag: hex(0xb4b4bb),
                tag_bg: rgba(160, 160, 170, 0.14),
                knob_on: hex(0x19191b),
                knob_off: hex(0x8b8b92),
                on_ink: hex(0x19191b),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                inset_line: vec![ring(line, 1.0, true)],
                undo_shadow: vec![
                    ring(line, 1.0, false),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3)),
                ],
            }
        } else {
            let line = hex(0xececec);
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                line,
                ink: hex(0x171717),
                text: hex(0x404040),
                muted: hex(0x8f8f8f),
                well: hex(0xf4f4f5),
                hover: hex(0xececee),
                track: hex(0xdcdce0),
                red: hex(0xc4320a),
                red_bg: rgba(240, 68, 56, 0.10),
                tag: hex(0x5f5f66),
                tag_bg: rgba(110, 110, 120, 0.10),
                knob_on: hex(0xffffff),
                knob_off: hex(0xffffff),
                on_ink: hex(0xffffff),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                inset_line: vec![ring(line, 1.0, true)],
                undo_shadow: vec![
                    ring(line, 1.0, false),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
            }
        }
    }
}

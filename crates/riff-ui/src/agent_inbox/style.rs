use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::hex;
use crate::theme::RiffTheme;

pub(crate) const COMPACT_BP: Pixels = px(620.);
pub(crate) const CARD_COMPACT_BP: Pixels = px(300.);
pub(crate) const DEFAULT_WIDTH: Pixels = px(960.);

/// Resolved color and shadow tokens for [`super::AgentInbox`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub chip: Hsla,
    pub track: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub blue: Hsla,
    pub amber: Hsla,
    pub green: Hsla,
    pub red: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub on_ink: Hsla,
    pub card_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                tray: hex(0x111113),
                card: hex(0x1c1c1f),
                line: hex(0x2a2a2e),
                chip: hex(0x26262a),
                track: hex(0x1f1f22),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                blue: hex(0x4fb0fe),
                amber: hex(0xe6c24d),
                green: hex(0x5fc88a),
                red: hex(0xff6b5f),
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                warn_bg: hex(0x3a2610),
                warn_fg: hex(0xffb35c),
                ok_bg: hex(0x123020),
                ok_fg: hex(0x5fc88a),
                danger_bg: hex(0x3b1c14),
                danger_fg: hex(0xff8a7a),
                on_ink: hex(0x141416),
                card_shadow: theme.shadow_card.clone(),
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                line: hex(0xececec),
                chip: hex(0xf5f5f5),
                track: hex(0xe6e6e6),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                blue: hex(0x4fb0fe),
                amber: hex(0xe8b000),
                green: hex(0x1e8a4f),
                red: hex(0xf04438),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                warn_bg: hex(0xfff1e0),
                warn_fg: hex(0xb25e00),
                ok_bg: hex(0xe6f6ed),
                ok_fg: hex(0x1e8a4f),
                danger_bg: hex(0xfdecea),
                danger_fg: hex(0xc4320a),
                on_ink: hex(0xffffff),
                card_shadow: theme.shadow_card.clone(),
            }
        }
    }
}

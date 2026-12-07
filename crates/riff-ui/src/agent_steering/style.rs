use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(460.);
pub(crate) const NARROW_BP: Pixels = px(380.);

/// Resolved color and shadow tokens for [`super::AgentSteering`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub rail: Hsla,
    pub hover: Hsla,
    pub chip: Hsla,
    pub accent: Hsla,
    pub amber: Hsla,
    pub green: Hsla,
    pub on_ink: Hsla,
    pub shine: Hsla,
    pub focus: Hsla,
    pub card_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                tray: hex(0x111113),
                card: hex(0x19191b),
                ink: hex(0xededed),
                text: hex(0xa1a1a1),
                muted: hex(0x8b8b92),
                faint: hex(0x5c5c63),
                line: hex(0x2a2a2e),
                rail: hex(0x3a3a40),
                hover: hex(0x2a2a2e),
                chip: hex(0x232326),
                accent: hex(0x4fb0fe),
                amber: hex(0xe6c24d),
                green: hex(0x5fc88a),
                on_ink: hex(0x19191b),
                shine: rgba(255, 255, 255, 0.92),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                rail: hex(0xd4d4d8),
                hover: hex(0xe4e4e5),
                chip: hex(0xf5f5f5),
                accent: hex(0x4fb0fe),
                amber: hex(0xe8b000),
                green: hex(0x1e8a4f),
                on_ink: hex(0xffffff),
                shine: rgba(255, 255, 255, 0.85),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
            }
        }
    }
}

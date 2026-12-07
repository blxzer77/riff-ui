use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: Pixels = px(480.);
pub(crate) const CARD_W: Pixels = px(264.);
pub(crate) const CARD_W_NARROW: Pixels = px(216.);
pub(crate) const DEFAULT_HEIGHT: Pixels = px(420.);

/// Resolved color and shadow tokens for [`super::FlowBuilder`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub pop: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub hair: Hsla,
    pub fill: Hsla,
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub light: Hsla,
    pub link: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub mark: Hsla,
    pub focus: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                tray: hex(0x111113),
                card: hex(0x19191b),
                pop: hex(0x19191b),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a8),
                muted: hex(0x8b8b92),
                faint: hex(0x5c5c63),
                line: hex(0x2a2a2e),
                hair: hex(0x3a3a40),
                fill: hex(0x232326),
                solid: hex(0xededed),
                on_solid: hex(0x161618),
                light: hex(0x4fb0fe),
                link: rgba(79, 176, 254, 0.55),
                brand_bg: rgba(79, 176, 254, 0.14),
                brand_fg: hex(0x6cbcff),
                ok: hex(0x4ccf8a),
                ok_bg: rgba(70, 200, 120, 0.14),
                ok_fg: hex(0x6fd398),
                danger: hex(0xff6b61),
                danger_bg: rgba(255, 90, 70, 0.15),
                danger_fg: hex(0xff7a6b),
                mark: rgba(77, 141, 255, 0.85),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                pop_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                pop: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb5b5b5),
                line: hex(0xececec),
                hair: hex(0xd4d4d8),
                fill: hex(0xf5f5f5),
                solid: hex(0x171717),
                on_solid: hex(0xffffff),
                light: hex(0x0190fe),
                link: mix(hex(0x0190fe), hex(0xffffff), 0.5),
                brand_bg: rgba(0, 143, 245, 0.098),
                brand_fg: rgba(0, 109, 203, 0.949),
                ok: hex(0x12a150),
                ok_bg: rgba(0, 164, 51, 0.098),
                ok_fg: rgba(0, 125, 46, 0.878),
                danger: hex(0xf04438),
                danger_bg: rgba(245, 43, 0, 0.094),
                danger_fg: rgba(215, 36, 0, 0.855),
                mark: rgba(0, 96, 226, 0.78),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                pop_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

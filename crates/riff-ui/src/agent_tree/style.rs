//! Resolved colors, dimensions, and shadows for `AgentTree`.

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::hex;
use crate::theme::RiffTheme;

pub(crate) const CARD_W: f32 = 222.0;
pub(crate) const INDENT: f32 = 24.0;
pub(crate) const WIDE_MIN_W: f32 = 560.0;
pub(crate) const COL_GAP: f32 = 8.0;
pub(crate) const ROOT_ROW_GAP: f32 = 40.0;
pub(crate) const STACK_GAP: f32 = 12.0;
pub(crate) const BESIDE_GAP: f32 = 28.0;
pub(crate) const RAIL_OFFSET: f32 = 21.0;
pub(crate) const DOT_RADIUS: f32 = 3.25;
pub(crate) const STROKE_W: f32 = 1.75;
pub(crate) const POPOVER_W: Pixels = px(310.0);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub dot: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub chip: Hsla,
    pub accent: Hsla,
    pub link: Hsla,
    pub link_muted: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub fold_hover: Hsla,
    pub primary_bg: Hsla,
    pub primary_fg: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                tray: hex(0x19191c),
                card: hex(0x232326),
                dot: hex(0x111113),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                line: hex(0x2a2a2e),
                chip: hex(0x26262a),
                accent: hex(0x4fb0fe),
                link: hex(0x4fb0fe),
                link_muted: hex(0x3a3a40),
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                ok_bg: hex(0x123020),
                ok_fg: hex(0x5fc88a),
                warn_bg: hex(0x3a2610),
                warn_fg: hex(0xffb35c),
                danger_bg: hex(0x3b1c14),
                danger_fg: hex(0xff8a7a),
                fold_hover: hex(0x2a2a2e),
                primary_bg: hex(0xededed),
                primary_fg: hex(0x171717),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                dot: hex(0xffffff),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                chip: hex(0xf5f5f5),
                accent: hex(0x4fb0fe),
                link: hex(0x83c7fe),
                link_muted: hex(0xd6d6d6),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                ok_bg: hex(0xe6f6ed),
                ok_fg: hex(0x1e8a4f),
                warn_bg: hex(0xfff1e0),
                warn_fg: hex(0xb25e00),
                danger_bg: hex(0xfdecea),
                danger_fg: hex(0xc4320a),
                fold_hover: hex(0xe4e4e4),
                primary_bg: hex(0x171717),
                primary_fg: hex(0xffffff),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

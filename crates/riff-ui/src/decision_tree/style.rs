use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: Pixels = px(640.);
pub(crate) const TREE_MAX_W: Pixels = px(860.);
pub(crate) const ROOT_COL_W: Pixels = px(210.);
pub(crate) const OPT_COL_W: Pixels = px(200.);
pub(crate) const ELBOW_RADIUS: f32 = 8.0;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub fill: Hsla,
    pub leaf_bg: Hsla,
    pub accent: Hsla,
    pub focus: Hsla,
    pub link: Hsla,
    pub link_pick: Hsla,
    pub link_hot: Hsla,
    pub link_pick_hot: Hsla,
    pub high_bg: Hsla,
    pub high_fg: Hsla,
    pub mid_bg: Hsla,
    pub mid_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_edge: Hsla,
    pub ok_fg: Hsla,
    pub flag_bg: Hsla,
    pub flag_edge: Hsla,
    pub flag_hot: Hsla,
    pub flag_ink: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                tray: hex(0x19191c),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa8a8ad),
                muted: hex(0x7c7c82),
                faint: hex(0x55555b),
                line: hex(0x2e2e33),
                line_strong: hex(0x3a3a40),
                fill: hex(0x2e2e32),
                leaf_bg: hex(0x26262a),
                accent: hex(0x4fb0fe),
                focus: rgba(77, 141, 255, 0.8),
                link: hex(0x3a3a40),
                link_pick: hex(0x0070d6),
                link_hot: hex(0x6a6a72),
                link_pick_hot: hex(0x0190fe),
                high_bg: hex(0x3b1c14),
                high_fg: hex(0xff8a7a),
                mid_bg: hex(0x3a2610),
                mid_fg: hex(0xffb35c),
                ok_bg: hex(0x123020),
                ok_edge: hex(0x23593c),
                ok_fg: hex(0x5fc88a),
                flag_bg: hex(0x3d310c),
                flag_edge: hex(0xe8b000),
                flag_hot: hex(0x54420c),
                flag_ink: hex(0xf1dc98),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x5f5f5f),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                line_strong: hex(0xdedede),
                fill: hex(0xf3f3f3),
                leaf_bg: hex(0xfafafa),
                accent: hex(0x4fb0fe),
                focus: rgba(0, 96, 226, 0.7),
                link: hex(0xd6d6d6),
                link_pick: hex(0xa9d3f5),
                link_hot: hex(0xa3a3a3),
                link_pick_hot: hex(0x4fb0fe),
                high_bg: hex(0xfde8e5),
                high_fg: hex(0xc4320a),
                mid_bg: hex(0xfff1e0),
                mid_fg: hex(0xb25e00),
                ok_bg: hex(0xe6f6ed),
                ok_edge: hex(0xa9dcbe),
                ok_fg: hex(0x1e8a4f),
                flag_bg: hex(0xfaf2d9),
                flag_edge: hex(0xe6c24d),
                flag_hot: hex(0xf4e4b1),
                flag_ink: hex(0x6e3a00),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

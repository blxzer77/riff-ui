use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_WIDTH: Pixels = px(920.);
pub(crate) const MEDIUM_BP: Pixels = px(820.);
pub(crate) const NARROW_BP: Pixels = px(640.);
pub(crate) const PANE_HEIGHT: Pixels = px(560.);
pub(crate) const QUEUE_W_WIDE: Pixels = px(300.);
pub(crate) const QUEUE_W_MED: Pixels = px(272.);
pub(crate) const QUEUE_ROW_H: Pixels = px(60.);
pub(crate) const NARROW_QUEUE_MAX_H: Pixels = px(196.);
pub(crate) const PROGRESS_W: Pixels = px(84.);
pub(crate) const ACTIONS_MIN_H: Pixels = px(60.);

/// Resolved color and shadow tokens for [`super::ReviewCenter`].
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub queue_bg: Hsla,
    pub line_strong: Hsla,
    pub accent: Hsla,
    pub primary: Hsla,
    pub primary_fg: Hsla,
    pub bar_bg: Hsla,
    pub bar_edge: Hsla,
    pub bar_mark: Hsla,
    pub high_bg: Hsla,
    pub high_edge: Hsla,
    pub high_fg: Hsla,
    pub mid_bg: Hsla,
    pub mid_edge: Hsla,
    pub mid_fg: Hsla,
    pub low_bg: Hsla,
    pub low_edge: Hsla,
    pub low_fg: Hsla,
    pub flag_bg: Hsla,
    pub flag_edge: Hsla,
    pub flag_hot: Hsla,
    pub flag_ink: Hsla,
    pub chip: Hsla,
    pub wash: Hsla,
    pub diff_add_fg: Hsla,
    pub diff_del_fg: Hsla,
    pub diff_add_bg: Hsla,
    pub diff_del_bg: Hsla,
    pub tok_kw: Hsla,
    pub tok_str: Hsla,
    pub tok_type: Hsla,
    pub tok_fn: Hsla,
    pub tok_com: Hsla,
    pub focus: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub raised_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(0.5),
            inset: false,
        };

        let raised_shadow = if dark {
            vec![
                ring(rgba(255, 255, 255, 0.08)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(rgba(0, 0, 0, 0.06)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.06)),
            ]
        };

        if dark {
            Self {
                dark: true,
                tray: hex(0x19191c),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa8a8ad),
                muted: hex(0x7c7c82),
                faint: hex(0x55555b),
                line: hex(0x2e2e33),
                queue_bg: hex(0x1f1f22),
                line_strong: hex(0x3a3a40),
                accent: hex(0x4fb0fe),
                primary: hex(0xededed),
                primary_fg: hex(0x171717),
                bar_bg: hex(0x1d354a),
                bar_edge: hex(0x0070d6),
                bar_mark: hex(0x4fb0fe),
                high_bg: hex(0x3b1c14),
                high_edge: hex(0x743a2a),
                high_fg: hex(0xff8a7a),
                mid_bg: hex(0x3a2610),
                mid_edge: hex(0xb25e00),
                mid_fg: hex(0xffb35c),
                low_bg: hex(0x123020),
                low_edge: hex(0x23593c),
                low_fg: hex(0x5fc88a),
                flag_bg: hex(0x3d310c),
                flag_edge: hex(0xe8b000),
                flag_hot: hex(0x54420c),
                flag_ink: hex(0xf1dc98),
                chip: hex(0x2e2e32),
                wash: hex(0x29292d),
                diff_add_fg: hex(0x5fc88a),
                diff_del_fg: hex(0xff8a7a),
                diff_add_bg: rgba(95, 200, 138, 0.11),
                diff_del_bg: rgba(255, 138, 122, 0.11),
                tok_kw: hex(0xcfaef5),
                tok_str: hex(0x4fc3b4),
                tok_type: hex(0xffb35c),
                tok_fn: hex(0x7cb4ff),
                tok_com: hex(0x6e6e75),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                raised_shadow,
                pop_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                dark: false,
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x5f5f5f),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                queue_bg: hex(0xfafafa),
                line_strong: hex(0xdedede),
                accent: hex(0x4fb0fe),
                primary: hex(0x171717),
                primary_fg: hex(0xffffff),
                bar_bg: hex(0xe9f5ff),
                bar_edge: hex(0xbcdffb),
                bar_mark: hex(0x4fb0fe),
                high_bg: hex(0xfde8e5),
                high_edge: hex(0xff8a7a),
                high_fg: hex(0xc4320a),
                mid_bg: hex(0xfff1e0),
                mid_edge: hex(0xffb35c),
                mid_fg: hex(0xb25e00),
                low_bg: hex(0xe6f6ed),
                low_edge: hex(0xa9dcbe),
                low_fg: hex(0x1e8a4f),
                flag_bg: hex(0xfaf2d9),
                flag_edge: hex(0xe6c24d),
                flag_hot: hex(0xf4e4b1),
                flag_ink: hex(0x6e3a00),
                chip: hex(0xf3f3f3),
                wash: hex(0xf7f7f7),
                diff_add_fg: hex(0x1e8a4f),
                diff_del_fg: hex(0xc4320a),
                diff_add_bg: rgba(30, 138, 79, 0.08),
                diff_del_bg: rgba(196, 50, 10, 0.07),
                tok_kw: hex(0x8a35d6),
                tok_str: hex(0x0b8576),
                tok_type: hex(0xb25e00),
                tok_fn: hex(0x1f63c9),
                tok_com: hex(0x9a9a9a),
                focus: theme.focus,
                card_shadow: theme.shadow_card.clone(),
                raised_shadow,
                pop_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

/// Deterministic pastel tile background + ink for an agent name.
pub(crate) fn avatar_tone(seed: &str, dark: bool) -> (Hsla, Hsla) {
    let mut h: u32 = 7;
    for ch in seed.chars() {
        h = h.wrapping_mul(31).wrapping_add(ch as u32);
    }
    const LIGHT: [(u32, u32); 6] = [
        (0xe9f5ff, 0x0b6bcb),
        (0xf5eefd, 0x7c3aed),
        (0xe4f5f3, 0x0b8576),
        (0xfff1e0, 0xb25e00),
        (0xfde8e5, 0xc4320a),
        (0xe6f6ed, 0x1e8a4f),
    ];
    const DARK: [(u32, u32); 6] = [
        (0x162b3f, 0x8bcbfe),
        (0x362248, 0xd1b3f5),
        (0x16302d, 0x4fc3b4),
        (0x3a2610, 0xffb35c),
        (0x3b1c14, 0xff8a7a),
        (0x123020, 0x5fc88a),
    ];
    let idx = (h as usize) % LIGHT.len();
    let (bg, fg) = if dark { DARK[idx] } else { LIGHT[idx] };
    (hex(bg), hex(fg))
}

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::hex;
use crate::theme::RiffTheme;

pub(crate) const CARD_H: f32 = 84.;
pub(crate) const H_GAP: f32 = 12.;
pub(crate) const V_GAP: f32 = 44.;
pub(crate) const BEND_R: f32 = 8.;
pub(crate) const MIN_HYP_W: f32 = 150.;
pub(crate) const IDEAL_HYP_W: f32 = 184.;
pub(crate) const MIN_ROOT_W: f32 = 204.;
pub(crate) const MAX_HYP_W: f32 = 232.;
pub(crate) const MAX_ROOT_W: f32 = 300.;
pub(crate) const LEVEL_PITCH: f32 = CARD_H + V_GAP;

pub(crate) const DEFAULT_WIDTH: Pixels = px(640.);

/// Resolved color and shadow tokens for [`super::RootCauseTree`].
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
    pub fill: Hsla,
    pub well: Hsla,
    pub rail: Hsla,
    pub path: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub card_shadow: Vec<BoxShadow>,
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
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                line: hex(0x2f2f34),
                fill: hex(0x2c2c30),
                well: hex(0x28282b),
                rail: hex(0x3a3a40),
                path: hex(0x0190fe),
                brand_bg: hex(0x1b2b4a),
                brand_fg: hex(0x8ab4ff),
                danger_bg: hex(0x3b1c14),
                danger_fg: hex(0xff8a7a),
                solid: hex(0xededed),
                on_solid: hex(0x141416),
                card_shadow: theme.shadow_card.clone(),
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                fill: hex(0xf2f2f2),
                well: hex(0xf7f7f7),
                rail: hex(0xd6d6d6),
                path: hex(0x83c7fe),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2f6bff),
                danger_bg: hex(0xfdecea),
                danger_fg: hex(0xc4320a),
                solid: hex(0x171717),
                on_solid: hex(0xffffff),
                card_shadow: theme.shadow_card.clone(),
            }
        }
    }
}

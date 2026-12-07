use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const SLOT_HEIGHT_WIDE: f32 = 40.;
pub(crate) const SLOT_HEIGHT_NARROW: f32 = 36.;
pub(crate) const MATCH_GAP: f32 = 16.;
pub(crate) const COL_GAP: f32 = 28.;
pub(crate) const NARROW_COL_THRESHOLD: f32 = 176.;
pub(crate) const RAIL_CORNER_RADIUS: f32 = 6.;
pub(crate) const DEFAULT_WIDTH: f32 = 580.;
pub(crate) const SHIMMER_PERIOD_MS: f32 = 1600.;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub fill: Hsla,
    pub hint: Hsla,
    pub dash: Hsla,
    pub rail: Hsla,
    pub won: Hsla,
    pub path: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub shine: Hsla,
    pub slot_shadow: Vec<BoxShadow>,
    pub slot_shadow_hover: Vec<BoxShadow>,
    pub champ_shadow: Vec<BoxShadow>,
    pub tile_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla, spread: f32| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset: false,
        };

        let path = if dark { hex(0x0190fe) } else { hex(0x83c7fe) };

        let (slot_shadow, slot_shadow_hover, champ_shadow, tile_shadow) = if dark {
            (
                vec![
                    ring(rgba(255, 255, 255, 0.08), 1.),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
                ],
                vec![
                    ring(rgba(255, 255, 255, 0.14), 1.),
                    css_shadow(2., 6., -1., rgba(0, 0, 0, 0.45)),
                ],
                vec![
                    ring(rgba(79, 176, 254, 0.40), 1.),
                    css_shadow(2., 8., -3., rgba(0, 0, 0, 0.5)),
                ],
                vec![ring(rgba(255, 255, 255, 0.1), 1.)],
            )
        } else {
            (
                vec![
                    ring(rgba(0, 0, 0, 0.06), 1.),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05)),
                ],
                vec![
                    ring(rgba(0, 0, 0, 0.10), 1.),
                    css_shadow(2., 6., -1., rgba(0, 0, 0, 0.08)),
                ],
                vec![
                    ring(rgba(1, 144, 254, 0.30), 1.),
                    css_shadow(2., 8., -3., rgba(1, 144, 254, 0.25)),
                ],
                vec![
                    ring(rgba(0, 0, 0, 0.07), 1.),
                    css_shadow(1., 1., 0., rgba(0, 0, 0, 0.03)),
                ],
            )
        };

        if dark {
            Self {
                tray: hex(0x19191c),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                fill: hex(0x2c2c30),
                hint: rgba(255, 255, 255, 0.02),
                dash: hex(0x34343a),
                rail: hex(0x333338),
                won: hex(0x5a5a61),
                path,
                brand_bg: hex(0x1b2b4a),
                brand_fg: hex(0x8ab4ff),
                solid: hex(0xededed),
                on_solid: hex(0x141416),
                shine: rgba(255, 255, 255, 0.65),
                slot_shadow,
                slot_shadow_hover,
                champ_shadow,
                tile_shadow,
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
                fill: hex(0xf2f2f2),
                hint: hex(0xfcfcfc),
                dash: hex(0xdcdcdf),
                rail: hex(0xe2e2e5),
                won: hex(0xb4b4ba),
                path,
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2f6bff),
                solid: hex(0x171717),
                on_solid: hex(0xffffff),
                shine: rgba(255, 255, 255, 0.85),
                slot_shadow,
                slot_shadow_hover,
                champ_shadow,
                tile_shadow,
            }
        }
    }
}

pub(crate) fn slot_height(narrow: bool) -> Pixels {
    px(if narrow {
        SLOT_HEIGHT_NARROW
    } else {
        SLOT_HEIGHT_WIDE
    })
}

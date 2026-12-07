use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(560.);
pub(crate) const NARROW_BP: f32 = 440.;
pub(crate) const COL_WIDE: f32 = 104.;
pub(crate) const COL_NARROW: f32 = 44.;
pub(crate) const FILE_MIN_WIDE: f32 = 216.;
pub(crate) const FILE_NARROW: f32 = 96.;
pub(crate) const NAME_MIN_COL: f32 = 72.;
pub(crate) const HEAD_HEIGHT: Pixels = px(44.);
pub(crate) const TABLE_HEAD_HEIGHT: Pixels = px(32.);
pub(crate) const ROW_HEIGHT: Pixels = px(36.);
pub(crate) const PICK_HEIGHT_WIDE: Pixels = px(168.);
pub(crate) const PICK_HEIGHT_NARROW: Pixels = px(242.);
pub(crate) const WAY_HEIGHT_WIDE: Pixels = px(104.);
pub(crate) const WAY_HEIGHT_NARROW: Pixels = px(56.);
pub(crate) const AVATAR_SIZE: Pixels = px(18.);
pub(crate) const POPOVER_WIDTH: Pixels = px(232.);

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
    pub hover: Hsla,
    pub select: Hsla,
    pub zebra: Hsla,
    pub pressed: Hsla,
    pub edit_bg: Hsla,
    pub edit_edge: Hsla,
    pub edit_ink: Hsla,
    pub hit_bg: Hsla,
    pub hit_edge: Hsla,
    pub hit: Hsla,
    pub hit_row: Hsla,
    pub ok_bg: Hsla,
    pub ok_edge: Hsla,
    pub ok: Hsla,
    pub ok_tag: Hsla,
    pub ok_tag_bg: Hsla,
    pub accent: Hsla,
    pub chip: Hsla,
    pub chip_ink: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let card_shadow = if dark {
            vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35))]
        } else {
            vec![
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                css_shadow(1., 1., -1., rgba(0, 0, 0, 0.06)),
            ]
        };
        let popover_shadow = vec![
            BoxShadow {
                color: if dark {
                    rgba(255, 255, 255, 0.08)
                } else {
                    rgba(0, 0, 0, 0.08)
                },
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
            css_shadow(10., 28., -6., rgba(0, 0, 0, if dark { 0.55 } else { 0.14 })),
        ];

        if dark {
            Self {
                tray: hex(0x1a1a1c),
                card: hex(0x232326),
                strong: hex(0xf5f5f5),
                ink: hex(0xf0f0f0),
                text: hex(0xa1a1a1),
                muted: hex(0x8a8a8a),
                faint: hex(0x5c5c5c),
                line: hex(0x2e2e31),
                fill: rgba(255, 255, 255, 0.07),
                hover: hex(0x28282b),
                select: hex(0x2c2c30),
                zebra: hex(0x252528),
                pressed: hex(0x2f2f33),
                edit_bg: hex(0x1d364d),
                edit_edge: hex(0x0190fe),
                edit_ink: hex(0x8bcbfe),
                hit_bg: hex(0x432d14),
                hit_edge: hex(0xb07635),
                hit: hex(0xffb35c),
                hit_row: hex(0x332618),
                ok_bg: hex(0x153222),
                ok_edge: hex(0x1e8a4f),
                ok: hex(0x5fc88a),
                ok_tag: hex(0x7dcf9f),
                ok_tag_bg: hex(0x183525),
                accent: hex(0x4fb0fe),
                chip: hex(0xf5f5f5),
                chip_ink: hex(0x171717),
                card_shadow,
                popover_shadow,
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xc2c2c2),
                line: hex(0xececec),
                fill: rgba(0, 0, 0, 0.05),
                hover: hex(0xfafafa),
                select: hex(0xf5f5f5),
                zebra: hex(0xfcfcfc),
                pressed: hex(0xf2f2f2),
                edit_bg: hex(0xe3f3ff),
                edit_edge: hex(0xa9d9ff),
                edit_ink: hex(0x0190fe),
                hit_bg: hex(0xfde8cf),
                hit_edge: hex(0xffb35c),
                hit: hex(0xb25e00),
                hit_row: hex(0xfff8ef),
                ok_bg: hex(0xddf2e6),
                ok_edge: hex(0x9fd9b7),
                ok: hex(0x1e8a4f),
                ok_tag: hex(0x1e8a4f),
                ok_tag_bg: hex(0xe6f6ed),
                accent: hex(0x4fb0fe),
                chip: hex(0x171717),
                chip_ink: hex(0xffffff),
                card_shadow,
                popover_shadow,
            }
        }
    }
}

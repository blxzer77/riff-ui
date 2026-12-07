//! Resolved colors and layout constants for `TraceWaterfall`.

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: f32 = 560.0;
pub(crate) const COMPACT_DETAIL_BP: f32 = 360.0;
pub(crate) const NAME_COL_W: Pixels = px(236.0);
pub(crate) const AXIS_HEIGHT: Pixels = px(30.0);
pub(crate) const ROW_H_WIDE: Pixels = px(32.0);
pub(crate) const ROW_H_NARROW: Pixels = px(48.0);
pub(crate) const BAR_H: Pixels = px(16.0);
pub(crate) const INDENT_PX: f32 = 14.0;
pub(crate) const POPOVER_W: Pixels = px(330.0);

#[derive(Clone, Copy, Debug)]
pub(crate) struct KindPalette {
    pub bg: Hsla,
    pub edge: Hsla,
    pub ink: Hsla,
    pub mark: Hsla,
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    #[allow(dead_code)]
    pub faint: Hsla,
    pub line: Hsla,
    pub grid: Hsla,
    pub guide: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub chip: Hsla,
    pub wash: Hsla,
    pub accent: Hsla,
    pub now: Hsla,
    pub agent: KindPalette,
    pub llm: KindPalette,
    pub tool: KindPalette,
    pub error: KindPalette,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub slow_bg: Hsla,
    pub slow_fg: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                tray: hex(0x19191c),
                card: hex(0x232326),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                line: hex(0x2e2e33),
                grid: hex(0x2a2a2e),
                guide: hex(0x34343a),
                hover: rgba(255, 255, 255, 0.025),
                selected: rgba(79, 176, 254, 0.08),
                chip: hex(0x2c2c30),
                wash: hex(0x1d1d20),
                accent: hex(0x4fb0fe),
                now: rgba(79, 176, 254, 0.60),
                agent: KindPalette {
                    bg: hex(0x2c2f35),
                    edge: hex(0x41464f),
                    ink: hex(0xb8c0cc),
                    mark: hex(0x7a8291),
                },
                llm: KindPalette {
                    bg: hex(0x362248),
                    edge: hex(0x723fa0),
                    ink: hex(0xd1b3f5),
                    mark: hex(0xb98af0),
                },
                tool: KindPalette {
                    bg: hex(0x16302d),
                    edge: hex(0x0b8576),
                    ink: hex(0x4fc3b4),
                    mark: hex(0x4fc3b4),
                },
                error: KindPalette {
                    bg: hex(0x3b1c14),
                    edge: hex(0x743a2a),
                    ink: hex(0xff8a7a),
                    mark: hex(0xf04438),
                },
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                ok_bg: hex(0x123020),
                ok_fg: hex(0x5fc88a),
                slow_bg: hex(0x3a2610),
                slow_fg: hex(0xffb35c),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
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
                grid: hex(0xf1f1f1),
                guide: hex(0xe6e6e6),
                hover: rgba(0, 0, 0, 0.022),
                selected: rgba(1, 144, 254, 0.05),
                chip: hex(0xf5f5f5),
                wash: hex(0xf7f7f7),
                accent: hex(0x4fb0fe),
                now: rgba(1, 144, 254, 0.55),
                agent: KindPalette {
                    bg: hex(0xeef0f3),
                    edge: hex(0xd3d8e0),
                    ink: hex(0x4b5363),
                    mark: hex(0x9aa3b2),
                },
                llm: KindPalette {
                    bg: hex(0xf5eefd),
                    edge: hex(0xddc5f8),
                    ink: hex(0x8a35d6),
                    mark: hex(0xb98af0),
                },
                tool: KindPalette {
                    bg: hex(0xe4f5f3),
                    edge: hex(0xa9ddd6),
                    ink: hex(0x0b8576),
                    mark: hex(0x4fc3b4),
                },
                error: KindPalette {
                    bg: hex(0xfde8e5),
                    edge: hex(0xff8a7a),
                    ink: hex(0xc4320a),
                    mark: hex(0xf04438),
                },
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                ok_bg: hex(0xe6f6ed),
                ok_fg: hex(0x1e8a4f),
                slow_bg: hex(0xfff1e0),
                slow_fg: hex(0xb25e00),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MEDIUM_BP: Pixels = px(720.);
pub(crate) const NARROW_BP: Pixels = px(520.);
pub(crate) const NAME_COL_WIDE: Pixels = px(228.);
pub(crate) const NAME_COL_MED: Pixels = px(200.);
pub(crate) const COL_IN: Pixels = px(44.);
pub(crate) const COL_OUT: Pixels = px(44.);
pub(crate) const COL_COST: Pixels = px(52.);
pub(crate) const COL_TIME: Pixels = px(50.);
pub(crate) const ROW_HEIGHT: Pixels = px(32.);
pub(crate) const NARROW_ROW_HEIGHT: Pixels = px(46.);
pub(crate) const INDENT_STEP: Pixels = px(18.);

#[derive(Clone, Copy, Debug)]
pub(crate) struct KindPalette {
    pub bg: Hsla,
    pub edge: Hsla,
    pub out: Hsla,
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
    pub faint: Hsla,
    pub line: Hsla,
    pub grid: Hsla,
    pub guide: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub fill: Hsla,
    pub track: Hsla,
    pub accent: Hsla,
    pub agent: KindPalette,
    pub llm: KindPalette,
    pub tool: KindPalette,
    pub error: KindPalette,
    pub error_ink: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub top_bg: Hsla,
    pub top_fg: Hsla,
    pub shine: Hsla,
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
                line: hex(0x2e2e33),
                grid: hex(0x2a2a2e),
                guide: hex(0x34343a),
                hover: rgba(255, 255, 255, 0.025),
                selected: hex(0x27272b),
                fill: hex(0x2c2c30),
                track: hex(0x2a2a2e),
                accent: hex(0x4fb0fe),
                agent: KindPalette {
                    bg: hex(0x2c2f35),
                    edge: hex(0x41464f),
                    out: hex(0x363a42),
                    mark: hex(0x7a8291),
                },
                llm: KindPalette {
                    bg: hex(0x362248),
                    edge: hex(0x723fa0),
                    out: hex(0x4c2f66),
                    mark: hex(0xb98af0),
                },
                tool: KindPalette {
                    bg: hex(0x16302d),
                    edge: hex(0x0b8576),
                    out: hex(0x1e443f),
                    mark: hex(0x4fc3b4),
                },
                error: KindPalette {
                    bg: hex(0x3b1c14),
                    edge: hex(0x743a2a),
                    out: hex(0x52281c),
                    mark: hex(0xf04438),
                },
                error_ink: hex(0xff8a7a),
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                ok_bg: hex(0x123020),
                ok_fg: hex(0x5fc88a),
                top_bg: hex(0x3a2610),
                top_fg: hex(0xffb35c),
                shine: hex(0x6a6a70),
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
                grid: hex(0xf1f1f1),
                guide: hex(0xe6e6e6),
                hover: rgba(0, 0, 0, 0.022),
                selected: hex(0xf8f8f8),
                fill: hex(0xf5f5f5),
                track: hex(0xe4e4e4),
                accent: hex(0x4fb0fe),
                agent: KindPalette {
                    bg: hex(0xeef0f3),
                    edge: hex(0xd3d8e0),
                    out: hex(0xe1e5eb),
                    mark: hex(0x9aa3b2),
                },
                llm: KindPalette {
                    bg: hex(0xf5eefd),
                    edge: hex(0xddc5f8),
                    out: hex(0xe9dafa),
                    mark: hex(0xb98af0),
                },
                tool: KindPalette {
                    bg: hex(0xe4f5f3),
                    edge: hex(0xa9ddd6),
                    out: hex(0xc9ebe7),
                    mark: hex(0x4fc3b4),
                },
                error: KindPalette {
                    bg: hex(0xfde8e5),
                    edge: hex(0xff8a7a),
                    out: hex(0xfacfc9),
                    mark: hex(0xf04438),
                },
                error_ink: hex(0xc4320a),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                ok_bg: hex(0xe6f6ed),
                ok_fg: hex(0x1e8a4f),
                top_bg: hex(0xfff1e0),
                top_fg: hex(0xb25e00),
                shine: hex(0xc4c4c4),
                card_shadow: theme.shadow_card.clone(),
            }
        }
    }
}

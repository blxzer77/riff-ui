//! Resolved colors, palette, and layout constants for `RateLimitPlanner`.

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: f32 = 560.0;
pub(crate) const WHO_WIDE: f32 = 196.0;
pub(crate) const WHO_NARROW: f32 = 34.0;
pub(crate) const CHART_HEIGHT: Pixels = px(132.0);
pub(crate) const AXIS_HEIGHT: Pixels = px(26.0);
pub(crate) const ROW_HEIGHT: Pixels = px(34.0);
pub(crate) const BAR_HEIGHT: Pixels = px(16.0);
pub(crate) const BAR_TOP: Pixels = px(9.0);
pub(crate) const Y_CEIL_FACTOR: f64 = 1.3;

pub(crate) fn run_palette() -> [Hsla; 7] {
    [
        hex(0x0190fe),
        hex(0xa651f0),
        hex(0x13b3a0),
        hex(0xee3e9e),
        hex(0x14b3f0),
        hex(0x5fc88a),
        hex(0xe8b000),
    ]
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub hair: Hsla,
    pub stroke: Hsla,
    pub fill_gray: Hsla,
    pub subtle: Hsla,
    pub accent: Hsla,
    pub warn: Hsla,
    pub warn_ink: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub close: Hsla,
    pub close_bg: Hsla,
    pub warn_bg: Hsla,
    pub tip: Hsla,
    pub tip_text: Hsla,
    pub button: Hsla,
    pub button_text: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub popover_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                card: hex(0x19191b),
                strong: hex(0xededed),
                ink: hex(0xededed),
                text: hex(0x8b8b92),
                muted: hex(0x8b8b92),
                faint: hex(0x5c5c63),
                line: hex(0x2a2a2e),
                hair: hex(0x3a3a40),
                stroke: hex(0x3a3a40),
                fill_gray: hex(0x111113),
                subtle: hex(0x111113),
                accent: hex(0x0190fe),
                warn: hex(0xff6b5f),
                warn_ink: hex(0xff8a7a),
                ok: hex(0x7dcf9f),
                ok_bg: rgba(125, 207, 159, 0.14),
                close: hex(0xffb35c),
                close_bg: rgba(242, 161, 92, 0.14),
                warn_bg: rgba(255, 107, 95, 0.14),
                tip: hex(0xededed),
                tip_text: hex(0x19191b),
                button: hex(0xededed),
                button_text: hex(0x161618),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        } else {
            Self {
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x8f8f8f),
                muted: hex(0x8f8f8f),
                faint: hex(0xb5b5b5),
                line: hex(0xe6e6e8),
                hair: hex(0xd4d4d8),
                stroke: hex(0xd4d4d8),
                fill_gray: hex(0xf0f0f0),
                subtle: hex(0xf0f0f0),
                accent: hex(0x0190fe),
                warn: hex(0xf04438),
                warn_ink: hex(0xc4320a),
                ok: hex(0x1e8a4f),
                ok_bg: rgba(95, 200, 138, 0.14),
                close: hex(0xb25e00),
                close_bg: rgba(242, 138, 46, 0.12),
                warn_bg: rgba(240, 68, 56, 0.10),
                tip: hex(0x171717),
                tip_text: hex(0xffffff),
                button: hex(0x171717),
                button_text: hex(0xffffff),
                card_shadow: theme.shadow_card.clone(),
                popover_shadow: theme.shadow_popover.clone(),
            }
        }
    }
}

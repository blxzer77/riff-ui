use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_MAX_CODE_HEIGHT: Pixels = px(220.);
pub(crate) const EXPANDED_MAX_CODE_HEIGHT: Pixels = px(640.);
pub(crate) const CAP_TOLERANCE: f32 = 24.0;
pub(crate) const CODE_LINE_HEIGHT_PX: f32 = 19.2;
pub(crate) const CODE_PAD_Y_PX: f32 = 20.0;
pub(crate) const COPIED_DURATION: Duration = Duration::from_millis(1400);

/// Resolved light/dark palette, radii, and shadows for [`super::ToolCallCard`]
/// and [`super::ToolCallGroup`].
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub bg: Hsla,
    pub line: Hsla,
    pub hover: Hsla,
    pub tile: Hsla,
    pub code: Hsla,
    pub red: Hsla,
    pub red_bg: Hsla,
    pub ok: Hsla,
    pub syn_key: Hsla,
    pub syn_str: Hsla,
    pub syn_num: Hsla,
    pub syn_lit: Hsla,
    pub card_radius: Pixels,
    pub code_radius: Pixels,
    pub group_radius: Pixels,
    pub retry_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub inset_line: Vec<BoxShadow>,
    pub inset_red_line: Vec<BoxShadow>,
    pub retry_shadow: Vec<BoxShadow>,
    pub stack_tile_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla, spread: f32, inset: bool| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset,
        };

        let card_radius = (theme.radius_lg - px(4.)).max(px(0.));
        let code_radius = theme.radius_sm + px(1.);
        let group_radius = theme.radius;
        let retry_radius = theme.radius_sm;
        let card_shadow = theme.shadow_card.clone();

        if dark {
            let line = rgba(255, 255, 255, 0.1);
            let ring_col = hex(0x161618);
            let red_line = rgba(255, 107, 95, 0.20);
            Self {
                ink: hex(0xededed),
                text: hex(0xa1a1a1),
                muted: hex(0x7c7c7c),
                bg: hex(0x161618),
                line,
                hover: rgba(255, 255, 255, 0.035),
                tile: hex(0x1d1d20),
                code: hex(0x1d1d20),
                red: hex(0xff8a7a),
                red_bg: rgba(255, 107, 95, 0.08),
                ok: theme.success,
                syn_key: hex(0xededed),
                syn_str: hex(0x4fc3b4),
                syn_num: hex(0xf2a15c),
                syn_lit: hex(0xcfaef5),
                card_radius,
                code_radius,
                group_radius,
                retry_radius,
                card_shadow,
                inset_line: vec![ring(line, 1.0, true)],
                inset_red_line: vec![ring(red_line, 1.0, true)],
                retry_shadow: vec![
                    ring(line, 1.0, true),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3)),
                ],
                stack_tile_shadow: vec![ring(ring_col, 2.0, false), ring(line, 1.0, true)],
            }
        } else {
            let line = hex(0xe7e7e7);
            let ring_col = hex(0xffffff);
            let red_line = rgba(240, 68, 56, 0.16);
            Self {
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                bg: hex(0xffffff),
                line,
                hover: hex(0xfafafa),
                tile: hex(0xf5f5f5),
                code: hex(0xfafafa),
                red: hex(0xc4320a),
                red_bg: rgba(240, 68, 56, 0.06),
                ok: theme.success,
                syn_key: hex(0x171717),
                syn_str: hex(0x0b8576),
                syn_num: hex(0xb25e00),
                syn_lit: hex(0x8a35d6),
                card_radius,
                code_radius,
                group_radius,
                retry_radius,
                card_shadow,
                inset_line: vec![ring(line, 1.0, true)],
                inset_red_line: vec![ring(red_line, 1.0, true)],
                retry_shadow: vec![
                    ring(line, 1.0, true),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
                stack_tile_shadow: vec![ring(ring_col, 2.0, false), ring(line, 1.0, true)],
            }
        }
    }
}

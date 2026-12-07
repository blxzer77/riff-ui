use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(748.);
pub(crate) const NARROW_BP: Pixels = px(520.);
pub(crate) const COMPACT_PROVIDER_BP: Pixels = px(680.);
pub(crate) const BAR_MIN_HEIGHT: Pixels = px(44.);
pub(crate) const NODE_WIDTH: Pixels = px(140.);
pub(crate) const NODE_HEIGHT: Pixels = px(52.);
pub(crate) const FAN_WIDTH: Pixels = px(48.);
pub(crate) const RAIL_WIDTH: Pixels = px(44.);
pub(crate) const ROW_HEIGHT: Pixels = px(60.);
pub(crate) const ROW_GAP: Pixels = px(10.);
pub(crate) const LOGO_SIZE: Pixels = px(26.);
pub(crate) const BADGE_SIZE: Pixels = px(13.);
pub(crate) const POPOVER_WIDTH: Pixels = px(280.);
pub(crate) const DEFAULT_TIMEOUT_MS: u64 = 10_000;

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
    pub link: Hsla,
    pub fill: Hsla,
    pub idle: Hsla,
    pub wait: Hsla,
    pub area: Hsla,
    pub grid: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_bg: Hsla,
    pub ok: Hsla,
    pub ok_soft: Hsla,
    pub ok_bg: Hsla,
    pub fail: Hsla,
    pub fail_soft: Hsla,
    pub fail_bg: Hsla,
    pub card_shadow: Vec<BoxShadow>,
    pub node_shadow: Vec<BoxShadow>,
    pub trying_shadow: Vec<BoxShadow>,
    pub answered_shadow: Vec<BoxShadow>,
    pub failed_node_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |spread: f32, color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset: false,
        };

        let line = if dark { hex(0x2e2e31) } else { hex(0xececec) };
        let accent = hex(0x4fb0fe);
        let accent_soft = if dark { hex(0x0190fe) } else { hex(0xa9d9ff) };
        let accent_bg = if dark { hex(0x1d364d) } else { hex(0xedf7ff) };
        let ok = if dark { hex(0x5fc88a) } else { hex(0x1e8a4f) };
        let ok_soft = if dark { hex(0x1e8a4f) } else { hex(0x9fd9b7) };
        let ok_bg = if dark { hex(0x153222) } else { hex(0xe6f6ed) };
        let fail = if dark { hex(0xffb35c) } else { hex(0xb25e00) };
        let fail_soft = if dark { hex(0xb07635) } else { hex(0xffb35c) };
        let fail_bg = if dark { hex(0x432d14) } else { hex(0xfdf1e3) };

        let card_shadow = if dark {
            vec![
                ring(1., rgba(255, 255, 255, 0.06)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.38)),
            ]
        } else {
            vec![
                ring(1., rgba(0, 0, 0, 0.05)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
            ]
        };

        let node_shadow = if dark {
            vec![
                ring(1., rgba(255, 255, 255, 0.08)),
                css_shadow(1., 3., 0., rgba(0, 0, 0, 0.35)),
            ]
        } else {
            vec![
                ring(1., rgba(0, 0, 0, 0.07)),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
            ]
        };

        let trying_shadow = vec![
            ring(1.5, accent_soft),
            ring(5., accent_bg),
            css_shadow(1., 3., 0., rgba(0, 0, 0, if dark { 0.3 } else { 0.04 })),
        ];

        let answered_shadow = vec![
            ring(1.5, ok_soft),
            ring(5., ok_bg),
            css_shadow(1., 3., 0., rgba(0, 0, 0, if dark { 0.3 } else { 0.04 })),
        ];

        let failed_node_shadow = vec![
            ring(1.5, fail_soft),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.3 } else { 0.04 })),
        ];

        let btn_shadow = vec![
            ring(1., line),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.05 })),
        ];

        Self {
            tray: if dark { hex(0x1a1a1c) } else { hex(0xf0f0f0) },
            card: if dark { hex(0x232326) } else { hex(0xffffff) },
            strong: if dark { hex(0xf5f5f5) } else { hex(0x171717) },
            ink: if dark { hex(0xf0f0f0) } else { hex(0x171717) },
            text: if dark { hex(0xa1a1a1) } else { hex(0x6b6b6b) },
            muted: hex(0x8a8a8a),
            faint: if dark { hex(0x5c5c5c) } else { hex(0xc2c2c2) },
            line,
            link: if dark { hex(0x3a3a3e) } else { hex(0xd6d6d6) },
            fill: if dark { hex(0x2c2c30) } else { hex(0xf2f2f2) },
            idle: if dark { hex(0x1f1f22) } else { hex(0xf5f5f5) },
            wait: if dark { hex(0x1f1f22) } else { hex(0xfafafa) },
            area: if dark { hex(0x202023) } else { hex(0xffffff) },
            grid: if dark { hex(0x2c2c30) } else { hex(0xededed) },
            accent,
            accent_soft,
            accent_bg,
            ok,
            ok_soft,
            ok_bg,
            fail,
            fail_soft,
            fail_bg,
            card_shadow,
            node_shadow,
            trying_shadow,
            answered_shadow,
            failed_node_shadow,
            btn_shadow,
            pop_shadow: theme.shadow_popover.clone(),
        }
    }
}

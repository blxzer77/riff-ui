use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const PLOT_HEIGHT: Pixels = px(200.);
pub(crate) const NARROW_BP: Pixels = px(420.);
pub(crate) const SHADES: [f32; 5] = [1.0, 0.50, 0.26, 0.14, 0.08];

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub grid: Hsla,
    pub tag: Hsla,
    pub sel: Hsla,
    pub up: Hsla,
    pub up_bg: Hsla,
    pub down: Hsla,
    pub down_bg: Hsla,
    pub palette: [Hsla; 8],
    pub radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };
        let line = if dark { hex(0x2a2a2e) } else { theme.border };
        let card_shadow = vec![
            ring(line),
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.30 } else { 0.04 }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        Self {
            card: theme.surface,
            strong: theme.ink,
            ink: theme.ink,
            text: if dark { hex(0xa1a1a6) } else { theme.muted },
            muted: if dark { hex(0x7c7c82) } else { theme.muted },
            line,
            grid: if dark { hex(0x2a2a2e) } else { hex(0xf0f0f0) },
            tag: if dark { hex(0x2a2a2e) } else { hex(0xf5f5f5) },
            sel: if dark { hex(0x2f2f33) } else { hex(0xf0f0f0) },
            up: if dark { hex(0x5fd08f) } else { hex(0x1a7f45) },
            up_bg: if dark {
                rgba(95, 200, 138, 0.14)
            } else {
                rgba(31, 168, 85, 0.10)
            },
            down: if dark { hex(0xff7a6b) } else { hex(0xc2341f) },
            down_bg: if dark {
                rgba(240, 68, 56, 0.16)
            } else {
                rgba(240, 68, 56, 0.10)
            },
            palette: [
                theme.red,
                theme.amber,
                theme.green,
                theme.blue,
                theme.purple,
                theme.teal,
                theme.pink,
                theme.cyan,
            ],
            radius: theme.radius_lg,
            card_shadow,
            pop_shadow: theme.shadow_popover.clone(),
        }
    }
}

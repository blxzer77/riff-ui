use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(460.);
pub(crate) const PLOT_HEIGHT: Pixels = px(116.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub overlay: Hsla,
    pub line: Hsla,
    pub grid: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub label: Hsla,
    pub up: Hsla,
    pub down: Hsla,
    pub guide: Hsla,
    pub card_radius: Pixels,
    pub tip_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub tip_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let card_shadow = vec![
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.40 } else { 0.03 }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: rgba(0, 0, 0, if dark { 0.35 } else { 0.035 }),
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        Self {
            card: theme.surface,
            overlay: theme.overlay,
            line: theme.border,
            grid: if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                hex(0xf0f0f0)
            },
            ink: theme.ink,
            muted: theme.muted,
            label: theme.muted,
            up: if dark { theme.green } else { theme.success },
            down: theme.red,
            guide: if dark {
                rgba(255, 255, 255, 0.20)
            } else {
                hex(0xd9d9d9)
            },
            card_radius: theme.radius_lg + px(4.),
            tip_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            card_shadow,
            tip_shadow: theme.shadow_popover.clone(),
        }
    }
}

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const DEFAULT_HEIGHT: Pixels = px(156.);
pub(crate) const SPARKLINE_HEIGHT: Pixels = px(44.);
pub(crate) const NARROW_BP: Pixels = px(320.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub pop: Hsla,
    pub ink: Hsla,
    pub label: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub grid: Hsla,
    pub zero: Hsla,
    pub guide: Hsla,
    pub soft: Hsla,
    pub chip: Hsla,
    pub chip_ink: Hsla,
    pub palette: [Hsla; 6],
    pub tip_radius: Pixels,
    pub tip_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            card: theme.surface,
            pop: theme.overlay,
            ink: theme.ink,
            label: theme.muted,
            muted: theme.muted,
            line: theme.border,
            grid: if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                hex(0xf0f0f0)
            },
            zero: if dark {
                rgba(255, 255, 255, 0.20)
            } else {
                hex(0xd4d4d4)
            },
            guide: if dark {
                rgba(255, 255, 255, 0.20)
            } else {
                hex(0xd9d9d9)
            },
            soft: if dark {
                rgba(255, 255, 255, 0.36)
            } else {
                hex(0xb5b5b5)
            },
            chip: if dark { hex(0xededed) } else { hex(0x171717) },
            chip_ink: if dark { hex(0x171717) } else { hex(0xffffff) },
            palette: [
                theme.blue,
                theme.purple,
                theme.teal,
                theme.amber,
                theme.pink,
                theme.green,
            ],
            tip_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            tip_shadow: theme.shadow_popover.clone(),
        }
    }
}

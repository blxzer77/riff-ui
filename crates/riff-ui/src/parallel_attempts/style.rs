//! Visual tokens and geometry for [`crate::parallel_attempts`], matching
//! `riff-uiux`'s `parallel-attempts.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(560.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub track: Hsla,
    pub fill: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub running_bg: Hsla,
    pub running_edge: Hsla,
    pub running_ink: Hsla,
    pub done_bg: Hsla,
    pub done_edge: Hsla,
    pub done_ink: Hsla,
    pub failed_bg: Hsla,
    pub failed_edge: Hsla,
    pub failed_ink: Hsla,
    pub best_bg: Hsla,
    pub best_edge: Hsla,
    pub wash: Hsla,
    pub shine: Hsla,
    pub tray_radius: Pixels,
    pub panel_radius: Pixels,
    pub panel_shadow: Vec<BoxShadow>,
    pub picked_shadow: Vec<BoxShadow>,
    pub icon_shadow: Vec<BoxShadow>,
}

fn ring_shadow(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }
}

impl Look {
    pub(crate) fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let done_edge = if dark { hex(0x1e8a4f) } else { hex(0x9fd9b7) };

        let picked_shadow = vec![
            ring_shadow(done_edge),
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
        ];
        let icon_shadow = vec![
            ring_shadow(theme.border),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.30 } else { 0.05 })),
        ];

        Self {
            dark,
            tray: theme.subtle,
            panel: theme.surface,
            card: if dark { hex(0x2a2a2e) } else { hex(0xffffff) },
            track: if dark { hex(0x2b2b2f) } else { hex(0xf2f2f2) },
            fill: if dark {
                rgba(255, 255, 255, 0.08)
            } else {
                rgba(0, 0, 0, 0.05)
            },
            strong: theme.ink,
            ink: theme.ink,
            text: if dark {
                rgba(255, 255, 255, 0.74)
            } else {
                rgba(0, 0, 0, 0.72)
            },
            muted: theme.muted,
            faint: theme.placeholder,
            accent: theme.blue,
            running_bg: if dark { hex(0x1d364d) } else { hex(0xe3f3ff) },
            running_edge: if dark { theme.blue } else { hex(0xa9d9ff) },
            running_ink: if dark { hex(0x8bcbfe) } else { theme.blue },
            done_bg: if dark { hex(0x153222) } else { hex(0xddf2e6) },
            done_edge,
            done_ink: if dark { hex(0x5fc88a) } else { theme.success },
            failed_bg: if dark { hex(0x3d1e16) } else { hex(0xfde3df) },
            failed_edge: if dark { hex(0xc4320a) } else { hex(0xff8a7a) },
            failed_ink: if dark { hex(0xff8a7a) } else { theme.danger },
            best_bg: if dark { hex(0x1d4a31) } else { hex(0xc5ead4) },
            best_edge: if dark { hex(0x3f9a68) } else { hex(0x5fc88a) },
            wash: if dark { hex(0x173022) } else { hex(0xf3fbf6) },
            shine: if dark {
                rgba(255, 255, 255, 0.28)
            } else {
                rgba(255, 255, 255, 0.90)
            },
            tray_radius: theme.radius_lg + px(4.),
            panel_radius: theme.radius_lg,
            panel_shadow: theme.shadow_card.clone(),
            picked_shadow,
            icon_shadow,
        }
    }
}

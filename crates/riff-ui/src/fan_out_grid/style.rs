//! Visual tokens and geometry for [`crate::fan_out_grid`], matching
//! `riff-uiux`'s `fan-out-grid.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: Pixels = px(520.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub tip_bg: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub queued_bg: Hsla,
    pub queued_edge: Hsla,
    pub queued_ink: Hsla,
    pub running_bg: Hsla,
    pub running_edge: Hsla,
    pub running_ink: Hsla,
    pub retrying_bg: Hsla,
    pub retrying_edge: Hsla,
    pub retrying_ink: Hsla,
    pub done_bg: Hsla,
    pub done_edge: Hsla,
    pub done_ink: Hsla,
    pub failed_bg: Hsla,
    pub failed_edge: Hsla,
    pub failed_ink: Hsla,
    pub pin_halo: Hsla,
    pub shine: Hsla,
    pub tray_radius: Pixels,
    pub panel_radius: Pixels,
    pub tip_radius: Pixels,
    pub panel_shadow: Vec<BoxShadow>,
    pub card_shadow: Vec<BoxShadow>,
    pub tip_shadow: Vec<BoxShadow>,
}

impl Look {
    pub(crate) fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();

        Self {
            tray: theme.subtle,
            panel: theme.surface,
            card: if dark { hex(0x232326) } else { hex(0xffffff) },
            tip_bg: theme.overlay,
            strong: theme.ink,
            ink: theme.ink,
            text: if dark {
                rgba(255, 255, 255, 0.74)
            } else {
                rgba(0, 0, 0, 0.72)
            },
            muted: theme.muted,
            accent: theme.blue,
            queued_bg: if dark { hex(0x2b2b2f) } else { hex(0xf3f3f3) },
            queued_edge: if dark { hex(0x36363b) } else { hex(0xe6e6e6) },
            queued_ink: theme.muted,
            running_bg: if dark { hex(0x1d364d) } else { hex(0xe3f3ff) },
            running_edge: if dark { theme.blue } else { hex(0xa9d9ff) },
            running_ink: if dark { hex(0x8bcbfe) } else { theme.blue },
            retrying_bg: if dark { hex(0x3a2712) } else { hex(0xffecd6) },
            retrying_edge: if dark { hex(0xb25e00) } else { hex(0xffb35c) },
            retrying_ink: theme.warning,
            done_bg: if dark { hex(0x153222) } else { hex(0xddf2e6) },
            done_edge: if dark { hex(0x1e8a4f) } else { hex(0x9fd9b7) },
            done_ink: if dark { hex(0x5fc88a) } else { theme.success },
            failed_bg: if dark { hex(0x3d1e16) } else { hex(0xfde3df) },
            failed_edge: if dark { hex(0xc4320a) } else { hex(0xff8a7a) },
            failed_ink: if dark { hex(0xff8a7a) } else { theme.danger },
            pin_halo: if dark {
                rgba(77, 141, 255, 0.35)
            } else {
                rgba(79, 176, 254, 0.30)
            },
            shine: if dark {
                rgba(255, 255, 255, 0.30)
            } else {
                rgba(255, 255, 255, 0.85)
            },
            tray_radius: theme.radius_lg + px(4.),
            panel_radius: theme.radius_lg,
            tip_radius: (theme.radius_lg - px(2.)).max(px(4.)),
            panel_shadow: theme.shadow_card.clone(),
            card_shadow: theme.shadow_card.clone(),
            tip_shadow: theme.shadow_popover.clone(),
        }
    }
}

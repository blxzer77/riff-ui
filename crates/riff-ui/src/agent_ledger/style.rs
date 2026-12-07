//! Visual tokens and geometry for [`crate::agent_ledger`], matching
//! `riff-uiux`'s `agent-ledger.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const NARROW_BP: Pixels = px(480.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub row_hover: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub undo_bg: Hsla,
    pub also_bg: Hsla,
    pub also_chip: Hsla,
    pub also_fg: Hsla,
    pub kept_bg: Hsla,
    pub kept_chip: Hsla,
    pub kept_fg: Hsla,
    pub strike: Hsla,
    pub tray_radius: Pixels,
    pub panel_radius: Pixels,
    pub row_radius: Pixels,
    pub panel_shadow: Vec<BoxShadow>,
    pub icon_shadow: Vec<BoxShadow>,
    pub act_shadow: Vec<BoxShadow>,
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

        let icon_shadow = vec![
            ring_shadow(theme.border),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.30 } else { 0.05 })),
        ];
        let act_shadow = vec![
            ring_shadow(theme.border),
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.06 })),
        ];

        Self {
            dark,
            tray: theme.subtle,
            panel: theme.surface,
            card: if dark { hex(0x2a2a2e) } else { hex(0xffffff) },
            line: theme.border,
            row_hover: if dark { theme.subtle } else { hex(0xfafafa) },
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
            undo_bg: if dark { hex(0x1b2a38) } else { hex(0xf2f6ff) },
            also_bg: if dark { hex(0x192835) } else { hex(0xf5f8ff) },
            also_chip: if dark { hex(0x1d364d) } else { hex(0xe3f3ff) },
            also_fg: if dark { hex(0x8bcbfe) } else { theme.blue },
            kept_bg: if dark { hex(0x2d2216) } else { hex(0xfff7ee) },
            kept_chip: if dark { hex(0x3a2712) } else { hex(0xffecd6) },
            kept_fg: theme.warning,
            strike: hex(0x8a8a8a),
            tray_radius: theme.radius_lg + px(4.),
            panel_radius: theme.radius_lg,
            row_radius: theme.radius_sm + px(4.),
            panel_shadow: theme.shadow_card.clone(),
            icon_shadow,
            act_shadow,
        }
    }
}

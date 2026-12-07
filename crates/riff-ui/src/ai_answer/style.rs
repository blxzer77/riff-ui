use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(640.);
pub(crate) const NARROW_BREAKPOINT: Pixels = px(480.);
pub(crate) const COMPACT_STATUS_BREAKPOINT: Pixels = px(330.);
pub(crate) const GLYPH_SIZE: Pixels = px(17.);
pub(crate) const ACTION_SIZE: Pixels = px(32.);
pub(crate) const FOOT_HEIGHT: Pixels = px(42.);
pub(crate) const STOP_HEIGHT: Pixels = px(30.);
pub(crate) const CITE_HEIGHT: Pixels = px(20.);
pub(crate) const FAVICON_SIZE: Pixels = px(16.);
pub(crate) const MASCOT_W: Pixels = px(27.);
pub(crate) const MASCOT_H: Pixels = px(24.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub overlay: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub hover: Hsla,
    pub lit: Hsla,
    pub lit_text: Hsla,
    pub shine: Hsla,
    pub ok: Hsla,
    pub blue: Hsla,
    pub favicon_ring: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub source_radius: Pixels,
    pub cite_radius: Pixels,
    pub pop_radius: Pixels,
    pub pop_item_radius: Pixels,
    pub action_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
    pub lit_shadow: Vec<BoxShadow>,
    pub reason_shadow: Vec<BoxShadow>,
    pub reason_hover_shadow: Vec<BoxShadow>,
    pub dark: bool,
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

        let lit_ring = if dark { hex(0x4a4a50) } else { hex(0xcfcfd3) };
        let line = theme.border;
        let faint = theme.placeholder;

        Self {
            tray: theme.subtle,
            card: theme.surface,
            overlay: theme.overlay,
            line,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faint,
            chip: theme.subtle,
            chip_hover: if dark { hex(0x2b2b2f) } else { hex(0xebebec) },
            hover: if dark { hex(0x222225) } else { hex(0xe4e4e5) },
            lit: if dark { hex(0xededed) } else { hex(0x171717) },
            lit_text: if dark { hex(0x19191b) } else { hex(0xffffff) },
            shine: if dark {
                rgba(255, 255, 255, 0.95)
            } else {
                rgba(255, 255, 255, 0.82)
            },
            ok: if dark { theme.green } else { theme.success },
            blue: theme.blue,
            favicon_ring: if dark {
                rgba(255, 255, 255, 0.08)
            } else {
                rgba(0, 0, 0, 0.06)
            },
            // calc(var(--riff-radius-lg) + 4px) = 14px
            tray_radius: theme.radius_lg + px(4.),
            // var(--riff-radius-lg) = 10px
            card_radius: theme.radius_lg,
            // calc(var(--riff-radius-lg) - 4px) = 6px
            source_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            // calc(var(--riff-radius-sm) - 1px) = 4px
            cite_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            // calc(var(--riff-radius-lg) - 2px) = 8px
            pop_radius: (theme.radius_lg - px(2.)).max(px(0.)),
            // calc(var(--riff-radius-sm) + 2px) = 7px
            pop_item_radius: theme.radius_sm + px(2.),
            // calc(var(--riff-radius-sm) + 2px) = 7px
            action_radius: theme.radius_sm + px(2.),
            card_shadow: theme.shadow_card.clone(),
            pop_shadow: theme.shadow_popover.clone(),
            lit_shadow: vec![ring(lit_ring, 1.5, true)],
            reason_shadow: vec![ring(line, 1., false)],
            reason_hover_shadow: vec![ring(faint, 1., false)],
            dark,
        }
    }
}

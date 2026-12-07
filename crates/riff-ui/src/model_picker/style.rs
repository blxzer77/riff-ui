use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const TRIGGER_HEIGHT: Pixels = px(30.);
pub(crate) const TRIGGER_GLYPH_SIZE: Pixels = px(18.);
pub(crate) const OPTION_GLYPH_SIZE: Pixels = px(22.);
pub(crate) const POPOVER_WIDTH: Pixels = px(320.);
pub(crate) const POPOVER_OFFSET: Pixels = px(6.);
pub(crate) const HEAD_HEIGHT: Pixels = px(24.);
pub(crate) const OPTION_MIN_HEIGHT: Pixels = px(48.);
pub(crate) const TOGGLE_HEIGHT: Pixels = px(34.);
pub(crate) const SWITCH_WIDTH: Pixels = px(28.);
pub(crate) const SWITCH_HEIGHT: Pixels = px(16.);
pub(crate) const KNOB_SIZE: Pixels = px(12.);
pub(crate) const SEG_COL_WIDTH: Pixels = px(58.);
pub(crate) const SEG_HEIGHT: Pixels = px(24.);
pub(crate) const METER_COL_WIDTH: Pixels = px(34.);
pub(crate) const METER_GAP: Pixels = px(8.);
pub(crate) const VARIES_WIDTH: Pixels = px(118.);
pub(crate) const FOOT_MIN_HEIGHT: Pixels = px(38.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub overlay: Hsla,
    pub surface: Hsla,
    pub border: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub well: Hsla,
    pub bar: Hsla,
    pub bar_off: Hsla,
    pub switch_off: Hsla,
    pub switch_on: Hsla,
    pub knob_off: Hsla,
    pub knob_on: Hsla,
    pub trigger_radius: Pixels,
    pub pop_radius: Pixels,
    pub card_radius: Pixels,
    pub option_radius: Pixels,
    pub seg_outer_radius: Pixels,
    pub seg_inner_radius: Pixels,
    pub kbd_radius: Pixels,
    pub pop_shadow: Vec<BoxShadow>,
    pub card_shadow: Vec<BoxShadow>,
    pub knob_shadow: Vec<BoxShadow>,
    pub thumb_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: gpui_kit::point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };

        Self {
            tray: theme.subtle,
            card: if dark { hex(0x19191b) } else { hex(0xffffff) },
            overlay: theme.overlay,
            surface: theme.surface,
            border: theme.border,
            line: if dark { hex(0x2a2a2e) } else { hex(0xececec) },
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            well: theme.subtle,
            bar: if dark { hex(0x55555c) } else { hex(0xd4d4d9) },
            bar_off: if dark { hex(0x303035) } else { hex(0xe6e6ea) },
            switch_off: if dark { hex(0x3a3a40) } else { hex(0xdcdce0) },
            switch_on: theme.primary,
            knob_off: if dark { hex(0xededed) } else { hex(0xffffff) },
            knob_on: if dark { hex(0x19191b) } else { hex(0xffffff) },
            // var(--riff-radius) = 7px
            trigger_radius: theme.radius,
            // calc(var(--riff-radius-lg) + 4px) = 14px
            pop_radius: theme.radius_lg + px(4.),
            // var(--riff-radius-lg) = 10px
            card_radius: theme.radius_lg,
            // calc(var(--riff-radius-sm) + 3px) = 8px
            option_radius: theme.radius_sm + px(3.),
            // calc(var(--riff-radius) - 1px) = 6px
            seg_outer_radius: (theme.radius - px(1.)).max(px(0.)),
            // calc(var(--riff-radius) - 3px) = 4px
            seg_inner_radius: (theme.radius - px(3.)).max(px(0.)),
            // calc(var(--riff-radius-sm) - 2px) = 3px
            kbd_radius: (theme.radius_sm - px(2.)).max(px(0.)),
            pop_shadow: theme.shadow_popover.clone(),
            card_shadow: theme.shadow_card.clone(),
            knob_shadow: vec![css_shadow(1., 2., 0., rgba(0, 0, 0, 0.18))],
            thumb_shadow: vec![
                ring(theme.border),
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.06)),
            ],
        }
    }
}

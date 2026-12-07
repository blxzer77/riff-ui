use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, mix};
use crate::theme::RiffTheme;

pub(crate) const BTN_SIZE: Pixels = px(30.);
pub(crate) const ICON_SIZE: Pixels = px(16.);
pub(crate) const STEP_WIDTH: Pixels = px(20.);
pub(crate) const STEP_ICON_SIZE: Pixels = px(14.);
pub(crate) const PANEL_MAX_WIDTH: Pixels = px(440.);
pub(crate) const CLOSE_SIZE: Pixels = px(24.);
pub(crate) const CHIP_HEIGHT: Pixels = px(26.);
pub(crate) const INPUT_HEIGHT: Pixels = px(30.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub placeholder: Hsla,
    pub well: Hsla,
    pub hover: Hsla,
    pub accent: Hsla,
    pub accent_bg: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub tip_bg: Hsla,
    pub tip_text: Hsla,
    pub focus: Hsla,
    pub btn_radius: Pixels,
    pub step_radius: Pixels,
    pub panel_radius: Pixels,
    pub input_radius: Pixels,
    pub panel_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let accent = if dark { hex(0x90cdfe) } else { theme.blue };
        let accent_bg = if dark {
            mix(Hsla::transparent_black(), theme.blue, 0.16)
        } else {
            mix(Hsla::transparent_black(), theme.blue, 0.10)
        };
        let ok_bg = if dark {
            mix(Hsla::transparent_black(), theme.green, 0.12)
        } else {
            mix(Hsla::transparent_black(), theme.green, 0.11)
        };

        Self {
            card: theme.surface,
            line: if dark { hex(0x2a2a2e) } else { hex(0xececec) },
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            placeholder: theme.placeholder,
            well: theme.subtle,
            hover: theme.subtle,
            accent,
            accent_bg,
            ok: theme.success,
            ok_bg,
            primary: theme.primary,
            on_primary: theme.on_primary,
            tip_bg: if dark { hex(0xededed) } else { hex(0x171717) },
            tip_text: if dark { hex(0x171717) } else { hex(0xffffff) },
            focus: theme.focus,
            // calc(var(--riff-radius-sm) + 1px) -> 5 + 1 = 6px
            btn_radius: theme.radius_sm + px(1.),
            // var(--riff-radius-sm) -> 5px
            step_radius: theme.radius_sm,
            // var(--riff-radius-lg) -> 10px
            panel_radius: theme.radius_lg,
            // calc(var(--riff-radius) - 2px) -> 7 - 2 = 5px
            input_radius: (theme.radius - px(2.)).max(px(0.)),
            panel_shadow: theme.shadow_card.clone(),
        }
    }
}

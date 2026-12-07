use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(380.);
pub(crate) const BODY_HEIGHT: Pixels = px(340.);
pub(crate) const FIELD_MIN_HEIGHT: Pixels = px(54.);
pub(crate) const FIELD_RADIUS: Pixels = px(27.);
pub(crate) const MIC_SIZE: Pixels = px(54.);
pub(crate) const SEND_SIZE: Pixels = px(38.);
pub(crate) const NEW_BTN_SIZE: Pixels = px(30.);
pub(crate) const CHIP_HEIGHT: Pixels = px(32.);
pub(crate) const TEXT_AREA_FONT_SIZE: Pixels = px(14.5);
pub(crate) const TEXT_AREA_LINE_HEIGHT: Pixels = px(21.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub card: Hsla,
    pub panel: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub field: Hsla,
    pub user_bg: Hsla,
    pub assistant_bg: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub pink: Hsla,
    pub violet: Hsla,
    pub blue: Hsla,
    pub glow_opacity: f32,
    pub card_radius: Pixels,
    pub panel_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub field_shadow: Vec<BoxShadow>,
    pub field_focus_shadow: Vec<BoxShadow>,
    pub mic_shadow: Vec<BoxShadow>,
    pub mic_listening_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let line = theme.border;
        let focus_line = theme.border_strong;
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: gpui_kit::point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };

        let card_shadow = if dark {
            vec![
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.4)),
                css_shadow(12., 32., 0., rgba(0, 0, 0, 0.3)),
            ]
        } else {
            vec![
                css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05)),
                css_shadow(12., 32., 0., rgba(0, 0, 0, 0.06)),
            ]
        };

        let field_drop = css_shadow(6., 18., 0., rgba(0, 0, 0, 0.06));
        let listening_drop = css_shadow(6., 18., 0., rgba(0, 0, 0, 0.12));

        Self {
            card: theme.surface,
            panel: if dark { hex(0x1c1c1f) } else { hex(0xfbfbfb) },
            line,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            chip: theme.subtle,
            chip_hover: if dark {
                rgba(255, 255, 255, 0.11)
            } else {
                rgba(0, 0, 0, 0.09)
            },
            field: theme.surface,
            user_bg: if dark {
                rgba(255, 255, 255, 0.08)
            } else {
                rgba(0, 0, 0, 0.06)
            },
            assistant_bg: if dark {
                rgba(42, 42, 45, 0.85)
            } else {
                rgba(255, 255, 255, 0.85)
            },
            primary: theme.primary,
            on_primary: theme.on_primary,
            pink: theme.pink,
            violet: theme.purple,
            blue: theme.blue,
            glow_opacity: if dark { 0.26 } else { 0.28 },
            // calc(var(--riff-radius-lg) + 16px) -> 10 + 16 = 26px
            card_radius: theme.radius_lg + px(16.),
            // calc(var(--riff-radius-lg) + 8px) -> 10 + 8 = 18px
            panel_radius: theme.radius_lg + px(8.),
            card_shadow,
            field_shadow: vec![ring(line), field_drop.clone()],
            field_focus_shadow: vec![ring(focus_line), field_drop.clone()],
            mic_shadow: vec![ring(line), field_drop],
            mic_listening_shadow: vec![ring(theme.primary), listening_drop],
        }
    }
}

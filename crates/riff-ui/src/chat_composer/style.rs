use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(680.);
pub(crate) const SPAN_UNITS: f32 = 1900.;
pub(crate) const MAX_U: f32 = 0.27;
pub(crate) const FRAME_UNITS: f32 = 20.;
pub(crate) const CARD_BASE_H_UNITS: f32 = 453.576;
pub(crate) const LINE_GROW_UNITS: f32 = 106.424;
pub(crate) const FOOT_BODY_UNITS: f32 = 169.;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub ink_muted: Hsla,
    pub ink_hover: Hsla,
    pub ink_faint: Hsla,
    pub placeholder: Hsla,
    pub ink_shine: Hsla,
    pub alert: Hsla,
    pub alert_wash: Hsla,
    pub on_ink: Hsla,
    pub menu_fill: Hsla,
    pub square_hover: Hsla,
    pub shadow_color: Hsla,
    pub focus: Hsla,
    pub dark: bool,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            tray: if dark { hex(0x161618) } else { hex(0xf0f0f0) },
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            ink_muted: theme.muted,
            ink_hover: if dark { hex(0xc4c4c4) } else { hex(0x404040) },
            ink_faint: theme.placeholder,
            placeholder: theme.placeholder,
            ink_shine: if dark {
                rgba(255, 255, 255, 0.95)
            } else {
                rgba(255, 255, 255, 0.82)
            },
            alert: if dark { theme.orange } else { hex(0xe6730e) },
            alert_wash: if dark {
                mix(Hsla::transparent_black(), theme.orange, 0.16)
            } else {
                mix(Hsla::transparent_black(), theme.orange, 0.10)
            },
            on_ink: if dark { hex(0x121213) } else { hex(0xffffff) },
            menu_fill: if dark { hex(0x313135) } else { hex(0xf5f5f5) },
            square_hover: if dark { hex(0x2e2e32) } else { hex(0xfafafa) },
            shadow_color: if dark {
                rgba(0, 0, 0, 0.40)
            } else {
                rgba(0, 0, 0, 0.06)
            },
            focus: theme.focus,
            dark,
        }
    }

    pub fn card_shadow(&self, u: f32) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: self.shadow_color,
            offset: point(px(0.), px(3.092 * u)),
            blur_radius: px(6.184 * u),
            spread_radius: px(0.),
            inset: false,
        }]
    }

    pub fn menu_shadow(&self, u: f32) -> Vec<BoxShadow> {
        let (a1, a2) = if self.dark {
            (0.45, 0.35)
        } else {
            (0.08, 0.05)
        };
        vec![
            BoxShadow {
                color: rgba(0, 0, 0, a1),
                offset: point(px(0.), px(24.0 * u)),
                blur_radius: px(48.0 * u),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: rgba(0, 0, 0, a2),
                offset: point(px(0.), px(4.0 * u)),
                blur_radius: px(10.0 * u),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }
}

pub(crate) fn compute_u(width: Pixels) -> f32 {
    (f32::from(width) / SPAN_UNITS).clamp(0.10, MAX_U)
}

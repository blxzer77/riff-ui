use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const NARROW_BP: Pixels = px(460.);
pub(crate) const DEFAULT_LIMIT: usize = 5;
pub(crate) const BREATHE_PERIOD_MS: f32 = 2400.0;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub needs: Hsla,
    pub failed: Hsla,
    pub done: Hsla,
    pub hover: Hsla,
    pub fill: Hsla,
    pub rule: Hsla,
    pub card_radius: Pixels,
    pub rows_radius: Pixels,
    pub row_radius: Pixels,
    pub act_radius: Pixels,
    pub foot_btn_radius: Pixels,
    pub divider_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            tray: theme.subtle,
            card: theme.surface,
            strong: theme.ink,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faint: theme.placeholder,
            needs: if dark { hex(0xe6c24d) } else { hex(0xe8b000) },
            failed: if dark { hex(0xff6b5f) } else { hex(0xf04438) },
            done: if dark { hex(0x4fb0fe) } else { hex(0x0190fe) },
            hover: if dark {
                rgba(255, 255, 255, 0.05)
            } else {
                rgba(0, 0, 0, 0.035)
            },
            fill: if dark {
                rgba(255, 255, 255, 0.09)
            } else {
                rgba(0, 0, 0, 0.08)
            },
            rule: theme.border,
            card_radius: theme.radius_lg,
            rows_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            row_radius: theme.radius_sm + px(1.),
            act_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            foot_btn_radius: px(6.),
            divider_radius: px(14.),
            card_shadow: theme.shadow_card.clone(),
        }
    }
}

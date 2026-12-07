use gpui_kit::{BoxShadow, Hsla, Pixels, hsla, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

use super::ProjectTone;

pub(crate) const MAX_WIDTH: Pixels = px(320.);
pub(crate) const MAX_VISIBLE_MEMBERS: usize = 4;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ToneStyle {
    pub fg: Hsla,
    pub bg: Hsla,
    pub bg_on: Hsla,
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub well: Hsla,
    pub ring: Hsla,
    pub checkbox_ring: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub status_radius: Pixels,
    pub option_radius: Pixels,
    pub task_radius: Pixels,
    pub action_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub avatar_ring: Vec<BoxShadow>,
    pub avatar_ring_pinned: Vec<BoxShadow>,
    pub red: ToneStyle,
    pub amber: ToneStyle,
    pub green: ToneStyle,
    pub blue: ToneStyle,
    pub violet: ToneStyle,
    pub gray: ToneStyle,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let card = theme.surface;
        let ink = theme.ink;
        let ring = |spread: f32, color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset: false,
        };

        let tint = |c: Hsla, a: f32| mix(Hsla::transparent_black(), c, a);

        let red = ToneStyle {
            fg: theme.danger,
            bg: tint(theme.red, 0.10),
            bg_on: tint(theme.red, 0.18),
        };
        let amber = ToneStyle {
            fg: if dark { theme.amber } else { theme.warning },
            bg: tint(theme.amber, 0.14),
            bg_on: tint(theme.amber, 0.24),
        };
        let green = ToneStyle {
            fg: if dark { theme.green } else { theme.success },
            bg: tint(theme.green, 0.11),
            bg_on: tint(theme.green, 0.20),
        };
        let blue = ToneStyle {
            fg: if dark { hex(0x9cd2fe) } else { theme.blue },
            bg: tint(theme.blue, 0.09),
            bg_on: tint(theme.blue, 0.17),
        };
        let violet = ToneStyle {
            fg: if dark { hex(0xd6baf6) } else { hex(0x8a35d6) },
            bg: tint(theme.purple, 0.10),
            bg_on: tint(theme.purple, 0.18),
        };
        let gray = ToneStyle {
            fg: if dark { hex(0xb4b4bb) } else { hex(0x5f5f66) },
            bg: rgba(110, 110, 120, 0.09),
            bg_on: rgba(110, 110, 120, 0.17),
        };

        Self {
            dark,
            tray: theme.subtle,
            card,
            line: theme.border,
            ink,
            text: theme.ink,
            muted: theme.muted,
            well: theme.subtle,
            ring: if dark { hex(0x3a3a40) } else { hex(0xdcdce0) },
            checkbox_ring: theme.border_strong,
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            status_radius: (theme.radius_sm - px(2.)).max(px(0.)),
            option_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            task_radius: theme.radius_sm + px(1.),
            action_radius: theme.radius,
            card_shadow: theme.shadow_card.clone(),
            avatar_ring: vec![ring(1.5, card)],
            avatar_ring_pinned: vec![ring(1.5, card), ring(3.0, ink)],
            red,
            amber,
            green,
            blue,
            violet,
            gray,
        }
    }

    pub fn tone(&self, tone: ProjectTone) -> ToneStyle {
        match tone {
            ProjectTone::Red => self.red,
            ProjectTone::Amber => self.amber,
            ProjectTone::Green => self.green,
            ProjectTone::Blue => self.blue,
            ProjectTone::Violet => self.violet,
            ProjectTone::Gray => self.gray,
        }
    }

    pub fn avatar_colors(&self, hue_deg: u32) -> (Hsla, Hsla) {
        let h = (hue_deg % 360) as f32 / 360.0;
        if self.dark {
            (hsla(h, 0.30, 0.26, 1.0), hsla(h, 0.70, 0.82, 1.0))
        } else {
            (hsla(h, 0.70, 0.90, 1.0), hsla(h, 0.45, 0.34, 1.0))
        }
    }
}

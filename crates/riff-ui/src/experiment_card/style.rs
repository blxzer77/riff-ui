use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

use super::ExperimentTone;

pub(crate) const MAX_WIDTH: Pixels = px(340.);

#[derive(Clone, Copy, Debug)]
pub(crate) struct ToneStyle {
    pub fg: Hsla,
    pub bg: Hsla,
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub well: Hsla,
    pub track: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub c0: Hsla,
    pub palette: [Hsla; 4],
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub tag_radius: Pixels,
    pub lead_radius: Pixels,
    pub switch_radius: Pixels,
    pub metric_radius: Pixels,
    pub row_radius: Pixels,
    pub badge_radius: Pixels,
    pub action_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub chart_shadow: Vec<BoxShadow>,
    pub switch_shadow: Vec<BoxShadow>,
    pub thumb_shadow: Vec<BoxShadow>,
    pub picked_row_shadow: Vec<BoxShadow>,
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
        let ring = |color: Hsla, inset: bool| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset,
        };
        let tint = |c: Hsla, a: f32| mix(Hsla::transparent_black(), c, a);

        let red = ToneStyle {
            fg: theme.danger,
            bg: tint(theme.red, 0.10),
        };
        let amber = ToneStyle {
            fg: if dark { theme.amber } else { theme.warning },
            bg: tint(theme.amber, 0.14),
        };
        let green = ToneStyle {
            fg: if dark { theme.green } else { theme.success },
            bg: tint(theme.green, 0.11),
        };
        let blue = ToneStyle {
            fg: if dark { hex(0x9cd2fe) } else { theme.blue },
            bg: tint(theme.blue, 0.09),
        };
        let violet = ToneStyle {
            fg: if dark { hex(0xd6baf6) } else { hex(0x8a35d6) },
            bg: tint(theme.purple, 0.10),
        };
        let gray = ToneStyle {
            fg: if dark { hex(0xb4b4bb) } else { hex(0x6b6b72) },
            bg: rgba(110, 110, 120, 0.09),
        };

        let thumb_shadow = vec![
            ring(theme.border, false),
            BoxShadow {
                color: rgba(0, 0, 0, 0.06),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ];

        Self {
            dark,
            tray: theme.subtle,
            card: theme.surface,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            well: theme.subtle,
            track: if dark { hex(0x2c2c31) } else { hex(0xededf0) },
            primary: theme.primary,
            on_primary: theme.on_primary,
            c0: if dark { hex(0x6e6e76) } else { hex(0xb4b4ba) },
            palette: [theme.blue, theme.purple, theme.amber, theme.success],
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            tag_radius: (theme.radius_sm - px(2.)).max(px(0.)),
            lead_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            switch_radius: theme.radius,
            metric_radius: (theme.radius - px(2.)).max(px(0.)),
            row_radius: theme.radius_sm + px(3.),
            badge_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            action_radius: theme.radius,
            card_shadow: theme.shadow_card.clone(),
            chart_shadow: vec![ring(theme.border, true)],
            switch_shadow: vec![ring(theme.border, true)],
            thumb_shadow,
            picked_row_shadow: vec![ring(theme.border, true)],
            red,
            amber,
            green,
            blue,
            violet,
            gray,
        }
    }

    pub fn tone(&self, tone: ExperimentTone) -> ToneStyle {
        match tone {
            ExperimentTone::Red => self.red,
            ExperimentTone::Amber => self.amber,
            ExperimentTone::Green => self.green,
            ExperimentTone::Blue => self.blue,
            ExperimentTone::Violet => self.violet,
            ExperimentTone::Gray => self.gray,
        }
    }
}

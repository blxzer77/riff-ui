use gpui_kit::{BoxShadow, Hsla, Pixels, point, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::RiffTheme;

pub(crate) const MEDIUM_BP: Pixels = px(640.);
pub(crate) const NARROW_BP: Pixels = px(460.);

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub card_line: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub bar: Hsla,
    pub chip: Hsla,
    pub chip_hover: Hsla,
    pub track: Hsla,
    pub thumb: Hsla,
    pub switch_off: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub ctrl_radius: Pixels,
    pub thumb_radius: Pixels,
    pub kind_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub export_shadow: Vec<BoxShadow>,
    pub thumb_shadow: Vec<BoxShadow>,
    pub knob_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };
        let card_line = theme.border;
        let card_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.40 } else { 0.06 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];
        let export_shadow = vec![ring(card_line), card_shadow[0].clone()];
        let thumb_shadow = vec![
            BoxShadow {
                color: rgba(0, 0, 0, 0.08),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
            ring(rgba(0, 0, 0, 0.04)),
        ];
        let knob_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, 0.20),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
            inset: false,
        }];
        let chip = if dark { hex(0x2a2a2d) } else { theme.surface };

        Self {
            tray: theme.subtle,
            card: theme.surface,
            card_line,
            line: theme.border,
            ink: theme.ink,
            text: if dark { hex(0xc4c4c4) } else { theme.ink },
            muted: theme.muted,
            accent: theme.blue,
            bar: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.12)
            } else {
                hex(0xf3f6ff)
            },
            chip,
            chip_hover: mix(theme.ink, chip, 0.92),
            track: if dark {
                rgba(255, 255, 255, 0.06)
            } else {
                rgba(0, 0, 0, 0.05)
            },
            thumb: if dark { hex(0x313135) } else { hex(0xffffff) },
            switch_off: if dark { hex(0x3a3a3e) } else { hex(0xd9d9d9) },
            tray_radius: theme.radius_lg + px(8.),
            card_radius: theme.radius_lg + px(4.),
            ctrl_radius: theme.radius,
            thumb_radius: (theme.radius - px(3.)).max(px(0.)),
            kind_radius: (theme.radius - px(1.)).max(px(0.)),
            card_shadow,
            export_shadow,
            thumb_shadow,
            knob_shadow,
        }
    }
}

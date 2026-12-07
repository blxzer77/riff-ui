use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, mix, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(460.);
pub(crate) const GLYPH_SIZE: Pixels = px(16.);
pub(crate) const MARKER_MIN_SIZE: Pixels = px(16.);
pub(crate) const CHIP_HEIGHT: Pixels = px(28.);
pub(crate) const BTN_HEIGHT: Pixels = px(28.);
pub(crate) const ACTION_HEIGHT: Pixels = px(26.);
pub(crate) const CLOSE_SIZE: Pixels = px(22.);
pub(crate) const FOOT_MIN_HEIGHT: Pixels = px(36.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceTone {
    Blue,
    Violet,
    Green,
    Amber,
    Gray,
}

impl SourceTone {
    pub fn from_site(site: &str) -> Self {
        let mut h: u32 = 7;
        for ch in site.chars() {
            h = (h * 31 + ch as u32) % 997;
        }
        match h % 5 {
            0 => Self::Blue,
            1 => Self::Violet,
            2 => Self::Green,
            3 => Self::Amber,
            _ => Self::Gray,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faded: Hsla,
    pub well: Hsla,
    pub accent: Hsla,
    pub hl: Hsla,
    pub mark: Hsla,
    pub ok: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub preview_radius: Pixels,
    pub marker_radius: Pixels,
    pub close_radius: Pixels,
    pub btn_radius: Pixels,
    pub action_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub chip_shadow: Vec<BoxShadow>,
    pub chip_open_shadow: Vec<BoxShadow>,
    pub dark: bool,
    pub blue: Hsla,
    pub purple: Hsla,
    pub green: Hsla,
    pub amber: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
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
        let inset_ring = |color: Hsla| BoxShadow {
            color,
            offset: gpui_kit::point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: true,
        };

        let chip_shadow = vec![
            ring(theme.border),
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
        ];
        let chip_open_shadow = vec![
            ring(theme.border),
            css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
            inset_ring(mix(Hsla::transparent_black(), theme.ink, 0.45)),
        ];

        Self {
            tray: theme.subtle,
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            faded: theme.placeholder,
            well: theme.subtle,
            accent: theme.blue,
            hl: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.16)
            } else {
                mix(Hsla::transparent_black(), theme.blue, 0.10)
            },
            mark: if dark {
                mix(Hsla::transparent_black(), theme.blue, 0.28)
            } else {
                mix(Hsla::transparent_black(), theme.blue, 0.16)
            },
            ok: theme.success,
            // calc(var(--riff-radius-lg) + 4px) = 14px
            tray_radius: theme.radius_lg + px(4.),
            // var(--riff-radius-lg) = 10px
            card_radius: theme.radius_lg,
            // calc(var(--riff-radius-lg) - 4px) = 6px
            preview_radius: (theme.radius_lg - px(4.)).max(px(0.)),
            // calc(var(--riff-radius-sm) - 2px) = 3px
            marker_radius: (theme.radius_sm - px(2.)).max(px(0.)),
            // var(--riff-radius-sm) = 5px
            close_radius: theme.radius_sm,
            // calc(var(--riff-radius-sm) + 1px) = 6px
            btn_radius: theme.radius_sm + px(1.),
            // var(--riff-radius) = 7px
            action_radius: theme.radius,
            card_shadow: theme.shadow_card.clone(),
            chip_shadow,
            chip_open_shadow,
            dark,
            blue: theme.blue,
            purple: theme.purple,
            green: theme.green,
            amber: theme.amber,
            success: theme.success,
            warning: theme.warning,
        }
    }

    pub fn tone_colors(&self, tone: SourceTone) -> (Hsla, Hsla) {
        if self.dark {
            match tone {
                SourceTone::Blue => (
                    hex(0x9cd2fe),
                    mix(Hsla::transparent_black(), self.blue, 0.20),
                ),
                SourceTone::Violet => (
                    hex(0xd6baf6),
                    mix(Hsla::transparent_black(), self.purple, 0.22),
                ),
                SourceTone::Green => (self.green, mix(Hsla::transparent_black(), self.green, 0.20)),
                SourceTone::Amber => (self.amber, mix(Hsla::transparent_black(), self.amber, 0.20)),
                SourceTone::Gray => (hex(0xb4b4bb), rgba(110, 110, 120, 0.22)),
            }
        } else {
            match tone {
                SourceTone::Blue => (self.blue, mix(Hsla::transparent_black(), self.blue, 0.12)),
                SourceTone::Violet => (
                    hex(0x8a35d6),
                    mix(Hsla::transparent_black(), self.purple, 0.13),
                ),
                SourceTone::Green => (
                    self.success,
                    mix(Hsla::transparent_black(), self.green, 0.13),
                ),
                SourceTone::Amber => (
                    self.warning,
                    mix(Hsla::transparent_black(), self.amber, 0.18),
                ),
                SourceTone::Gray => (hex(0x5f5f66), rgba(110, 110, 120, 0.12)),
            }
        }
    }
}

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, mix};
use crate::theme::RiffTheme;

pub(crate) const MAX_WIDTH: Pixels = px(640.);
pub(crate) const NARROW_BP: Pixels = px(540.);
pub(crate) const COMPACT_BP: Pixels = px(360.);

/// Visual tone for a template's category badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptTone {
    Blue,
    Violet,
    Amber,
    Green,
    Red,
    Gray,
}

impl PromptTone {
    pub const CYCLE: [Self; 6] = [
        Self::Blue,
        Self::Violet,
        Self::Amber,
        Self::Green,
        Self::Red,
        Self::Gray,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "blue" => Some(Self::Blue),
            "violet" => Some(Self::Violet),
            "amber" => Some(Self::Amber),
            "green" => Some(Self::Green),
            "red" => Some(Self::Red),
            "gray" => Some(Self::Gray),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TagColors {
    pub fg: Hsla,
    pub bg: Hsla,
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
    pub accent: Hsla,
    pub accent_ink: Hsla,
    pub accent_bg: Hsla,
    pub hole: Hsla,
    pub on_ink: Hsla,
    pub ok: Hsla,
    pub use_disabled_bg: Hsla,
    pub tray_radius: Pixels,
    pub card_radius: Pixels,
    pub search_radius: Pixels,
    pub option_radius: Pixels,
    pub tag_radius: Pixels,
    pub token_radius: Pixels,
    pub preview_radius: Pixels,
    pub btn_radius: Pixels,
    pub card_shadow: Vec<BoxShadow>,
    pub blue: Hsla,
    pub purple: Hsla,
    pub amber: Hsla,
    pub warning: Hsla,
    pub green: Hsla,
    pub success: Hsla,
    pub red: Hsla,
    pub danger: Hsla,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let transparent = Hsla::transparent_black();

        Self {
            dark,
            tray: theme.subtle,
            card: theme.surface,
            line: theme.border,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            well: theme.subtle,
            accent: theme.blue,
            accent_ink: if dark { hex(0x9ed3fe) } else { theme.blue },
            accent_bg: mix(transparent, theme.blue, if dark { 0.16 } else { 0.09 }),
            hole: theme.placeholder,
            on_ink: if dark { hex(0x111113) } else { hex(0xffffff) },
            ok: theme.success,
            use_disabled_bg: mix(transparent, theme.ink, 0.10),
            tray_radius: theme.radius_lg + px(4.),
            card_radius: theme.radius_lg,
            search_radius: (theme.radius - px(2.)).max(px(0.)),
            option_radius: theme.radius_sm + px(2.),
            tag_radius: (theme.radius_sm - px(2.)).max(px(0.)),
            token_radius: (theme.radius_sm - px(1.)).max(px(0.)),
            preview_radius: theme.radius,
            btn_radius: theme.radius,
            card_shadow: theme.shadow_card.clone(),
            blue: theme.blue,
            purple: theme.purple,
            amber: theme.amber,
            warning: theme.warning,
            green: theme.green,
            success: theme.success,
            red: theme.red,
            danger: theme.danger,
        }
    }

    pub fn tag(&self, tone: PromptTone) -> TagColors {
        let t = Hsla::transparent_black();
        if self.dark {
            match tone {
                PromptTone::Blue => TagColors {
                    fg: hex(0x90cdfe),
                    bg: mix(t, self.blue, 0.16),
                },
                PromptTone::Violet => TagColors {
                    fg: self.purple,
                    bg: mix(t, self.purple, 0.16),
                },
                PromptTone::Amber => TagColors {
                    fg: self.amber,
                    bg: mix(t, self.amber, 0.15),
                },
                PromptTone::Green => TagColors {
                    fg: self.success,
                    bg: mix(t, self.green, 0.16),
                },
                PromptTone::Red => TagColors {
                    fg: self.danger,
                    bg: mix(t, self.red, 0.16),
                },
                PromptTone::Gray => TagColors {
                    fg: hex(0xb4b4ba),
                    bg: hex(0x26262a),
                },
            }
        } else {
            match tone {
                PromptTone::Blue => TagColors {
                    fg: self.blue,
                    bg: mix(t, self.blue, 0.10),
                },
                PromptTone::Violet => TagColors {
                    fg: hex(0x8a35d6),
                    bg: mix(t, self.purple, 0.10),
                },
                PromptTone::Amber => TagColors {
                    fg: self.warning,
                    bg: mix(t, self.amber, 0.14),
                },
                PromptTone::Green => TagColors {
                    fg: self.success,
                    bg: mix(t, self.green, 0.11),
                },
                PromptTone::Red => TagColors {
                    fg: self.danger,
                    bg: mix(t, self.red, 0.10),
                },
                PromptTone::Gray => TagColors {
                    fg: hex(0x5f5f66),
                    bg: hex(0xf0f0f2),
                },
            }
        }
    }
}

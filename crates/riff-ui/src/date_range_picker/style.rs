use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

pub(super) const PANEL_WIDTH: Pixels = px(652.);
pub(super) const COMPACT_WIDTH: f32 = 600.;
pub(super) const PRESETS_WIDTH: Pixels = px(136.);
pub(super) const DAY_SIZE: Pixels = px(32.);
pub(super) const DRIFT: Pixels = px(4.);
pub(super) const VIEWPORT_MARGIN: Pixels = px(8.);
pub(super) const ENTER_DURATION: Duration = Duration::from_millis(260);
pub(super) const PILL_DURATION: Duration = Duration::from_millis(320);

/// Comparison mode shown alongside the selected date range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CompareMode {
    Off,
    #[default]
    Previous,
    Year,
}

#[derive(Clone)]
pub(super) struct DateRangeLook {
    pub tray: Hsla,
    pub surface: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub line_hover: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub band: Hsla,
    pub band_preview: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub compare: Hsla,
    pub compare_edge: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub focus: Hsla,
    pub card_shadows: Vec<BoxShadow>,
    pub pop_shadows: Vec<BoxShadow>,
}

impl DateRangeLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            tray: if dark {
                paint::hex(0x111113)
            } else {
                paint::hex(0xf0f0f0)
            },
            surface: theme.surface,
            card: theme.overlay,
            line: theme.border,
            line_hover: theme.border_strong,
            ink: theme.ink,
            text: if dark {
                paint::hex(0xc8c8cc)
            } else {
                paint::hex(0x404040)
            },
            muted: theme.muted,
            faint: theme.placeholder,
            hover: theme.subtle,
            active: if dark {
                paint::hex(0x2a2a2e)
            } else {
                paint::hex(0xebebed)
            },
            band: theme.blue.opacity(if dark { 0.18 } else { 0.10 }),
            band_preview: theme.blue.opacity(if dark { 0.10 } else { 0.06 }),
            accent: theme.blue,
            on_accent: if dark {
                paint::hex(0x0d0d10)
            } else {
                paint::hex(0xffffff)
            },
            compare: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xececee)
            },
            compare_edge: if dark {
                paint::hex(0x4a4a50)
            } else {
                paint::hex(0xb9b9be)
            },
            primary: theme.primary,
            on_primary: theme.on_primary,
            focus: theme.focus,
            card_shadows: theme.shadow_card.clone(),
            pop_shadows: if dark {
                vec![
                    css_shadow(0., 0., 0., paint::rgba(255, 255, 255, 0.06)),
                    css_shadow(0., 18., 40., paint::rgba(0, 0, 0, 0.6)),
                ]
            } else {
                vec![
                    css_shadow(0., 0., 0., paint::rgba(0, 0, 0, 0.06)),
                    css_shadow(0., 18., 40., paint::rgba(0, 0, 0, 0.18)),
                    css_shadow(0., 4., 12., paint::rgba(0, 0, 0, 0.06)),
                ]
            },
        }
    }
}

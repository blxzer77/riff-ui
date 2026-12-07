use std::time::Duration;

use gpui_kit::{Hsla, Pixels, px};

use crate::paint;
use crate::theme::{RiffTheme, ThemeMode};

pub(super) const MAX_BOX_SIZE: f32 = 48.;
pub(super) const BOX_GAP: f32 = 8.;
pub(super) const SEP_WIDTH: Pixels = px(10.);
pub(super) const SEP_HEIGHT: Pixels = px(2.);
pub(super) const DISABLED_OPACITY: f32 = 0.55;
pub(super) const RING_DURATION: Duration = Duration::from_millis(260);
pub(super) const BLINK_PERIOD: Duration = Duration::from_millis(1100);
pub(super) const SHIMMER_PERIOD: Duration = Duration::from_millis(1300);

/// Verification lifecycle state of [`super::OtpInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OtpStatus {
    #[default]
    Idle,
    Verifying,
    Error,
    Success,
}

/// Optional separator dash placement between digit cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OtpSeparator {
    #[default]
    None,
    /// Single dash at `length / 2`.
    Middle,
    /// Dash after every `n` cells.
    Every(usize),
}

/// Horizontal alignment of [`super::OtpInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OtpAlign {
    #[default]
    Start,
    Center,
}

#[derive(Clone)]
pub(super) struct OtpLook {
    pub bg: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub halo: Hsla,
    pub wait: Hsla,
    pub shine: Hsla,
    pub danger: Hsla,
    pub danger_line: Hsla,
    pub danger_halo: Hsla,
    pub success: Hsla,
    pub accent: Hsla,
    pub focus: Hsla,
}

impl OtpLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            bg: if dark {
                paint::hex(0x1d1d20)
            } else {
                paint::hex(0xfafafa)
            },
            card: theme.surface,
            line: theme.border,
            line_strong: theme.border_strong,
            ink: theme.ink,
            text: if dark {
                paint::hex(0xc8c8cc)
            } else {
                paint::hex(0x404040)
            },
            muted: theme.muted,
            faint: if dark {
                paint::hex(0x4a4a50)
            } else {
                paint::hex(0xc4c4c8)
            },
            halo: if dark {
                paint::rgba(255, 255, 255, 0.08)
            } else {
                paint::rgba(23, 23, 23, 0.07)
            },
            wait: if dark {
                paint::hex(0x1d1d20)
            } else {
                paint::hex(0xf2f2f3)
            },
            shine: if dark {
                paint::rgba(255, 255, 255, 0.07)
            } else {
                paint::rgba(255, 255, 255, 0.95)
            },
            danger: theme.red,
            danger_line: theme.red.opacity(if dark { 0.55 } else { 0.60 }),
            danger_halo: theme.red.opacity(if dark { 0.14 } else { 0.12 }),
            success: theme.green,
            accent: theme.blue,
            focus: theme.focus,
        }
    }
}

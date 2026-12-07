//! Visual tokens and geometry for [`crate::thinking_loader`], matching
//! `riff-uiux`'s `thinking-loader.tsx` CSS.

use gpui_kit::{BoxShadow, Hsla, Pixels, px};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

/// Height and typography scale of a [`crate::thinking_loader::ThinkingLoader`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThinkingLoaderSize {
    Sm,
    #[default]
    Md,
}

/// Visual framing of a [`crate::thinking_loader::ThinkingLoader`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThinkingLoaderVariant {
    #[default]
    Pill,
    Plain,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Metrics {
    pub height: Pixels,
    pub font_size: Pixels,
    pub line_height: Pixels,
    pub letter_spacing: Pixels,
    pub icon_size: Pixels,
    pub gap: Pixels,
    pub pad_left: Pixels,
    pub pad_right: Pixels,
}

impl Metrics {
    pub(crate) fn of(size: ThinkingLoaderSize) -> Self {
        match size {
            ThinkingLoaderSize::Md => Self {
                height: px(34.),
                font_size: px(14.),
                line_height: px(14. * 1.3),
                letter_spacing: px(14. * -0.006),
                icon_size: px(15.),
                gap: px(8.),
                pad_left: px(12.),
                pad_right: px(15.),
            },
            ThinkingLoaderSize::Sm => Self {
                height: px(28.),
                font_size: px(13.),
                line_height: px(13. * 1.3),
                letter_spacing: px(13. * -0.006),
                icon_size: px(13.),
                gap: px(7.),
                pad_left: px(10.),
                pad_right: px(12.),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub ink: Hsla,
    pub text: Hsla,
    pub ray: Hsla,
    pub bg: Hsla,
    pub shine: Hsla,
    pub done: Hsla,
    pub shadow: Vec<BoxShadow>,
}

impl Look {
    pub(crate) fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        Self {
            ink: theme.ink,
            text: theme.muted,
            ray: if dark { hex(0xededed) } else { hex(0x171717) },
            bg: theme.surface,
            shine: rgba(255, 255, 255, if dark { 0.95 } else { 0.82 }),
            done: if dark { hex(0xededed) } else { hex(0x171717) },
            shadow: theme.shadow_card.clone(),
        }
    }
}

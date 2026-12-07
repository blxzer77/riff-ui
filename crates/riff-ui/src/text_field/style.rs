//! Geometric tokens and timing constants for [`TextField`].

use std::time::Duration;

use gpui_kit::{Pixels, px};

use super::TextFieldSize;
use crate::theme::RiffTheme;

pub(super) const BODY_LINE_HEIGHT: Pixels = px(20.);
pub(super) const BOX_GAP: Pixels = px(6.);
pub(super) const AFFIX_INSET: Pixels = px(-6.);
pub(super) const AFFIX_ICON_SIZE: Pixels = px(16.);
pub(super) const ACTION_RADIUS: Pixels = px(7.);
pub(super) const ACTION_MAX_SIZE: Pixels = px(28.);
pub(super) const ACTION_PAIR_INSET: Pixels = px(-4.);
pub(super) const ACTION_GLYPH_SIZE: Pixels = px(16.);
pub(super) const DISABLED_BUTTON_OPACITY: f32 = 0.4;

pub(super) const COPY_RESET_TTL: Duration = Duration::from_millis(1600);
pub(super) const CHECK_DRAW_DELAY: Duration = Duration::from_millis(60);
pub(super) const CHECK_DRAW_DURATION: Duration = Duration::from_millis(320);
pub(super) const REVEAL_DURATION: Duration = Duration::from_millis(260);

#[derive(Clone, Copy, Debug)]
pub(super) struct Metrics {
    pub height: Pixels,
    pub pad_x: Pixels,
    pub font_size: Pixels,
    pub radius: Pixels,
    pub action_size: Pixels,
}

impl Metrics {
    pub fn of(size: TextFieldSize, theme: &RiffTheme) -> Self {
        let base_radius = theme.radius;
        match size {
            TextFieldSize::Sm => {
                let h = px(32.);
                Self {
                    height: h,
                    pad_x: px(10.),
                    font_size: px(13.),
                    radius: (base_radius - px(1.)).max(px(0.)),
                    action_size: (h - px(10.)).min(ACTION_MAX_SIZE),
                }
            }
            TextFieldSize::Md => {
                let h = px(36.);
                Self {
                    height: h,
                    pad_x: px(12.),
                    font_size: px(13.5),
                    radius: base_radius,
                    action_size: (h - px(10.)).min(ACTION_MAX_SIZE),
                }
            }
            TextFieldSize::Lg => {
                let h = px(40.);
                Self {
                    height: h,
                    pad_x: px(14.),
                    font_size: px(14.),
                    radius: base_radius + px(2.),
                    action_size: (h - px(10.)).min(ACTION_MAX_SIZE),
                }
            }
        }
    }
}

//! Visual tokens and layout metrics for [`super::Toaster`] (`.ui-ts`).

use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Rgba, hsla, point, px};

use crate::theme::RiffTheme;

pub const DEFAULT_WIDTH: f32 = 356.;
pub const DEFAULT_OFFSET: f32 = 24.;
pub const INLINE_OFFSET: f32 = 20.;
pub const DEFAULT_GAP: f32 = 10.;
pub const DEFAULT_DURATION: Duration = Duration::from_millis(4000);
pub const DEFAULT_VISIBLE: usize = 3;
pub const PEEK_OFFSET_PX: f32 = 10.;
pub const PEEK_SCALE_STEP: f32 = 0.05;
pub const SPIN_PERIOD_MS: f32 = 760.;

#[derive(Clone, Debug)]
pub struct Look {
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub button: Hsla,
    pub button_hover: Hsla,
    pub hairline: Hsla,
    pub success: Hsla,
    pub danger: Hsla,
    pub shadow: Vec<BoxShadow>,
    pub close_shadow: Vec<BoxShadow>,
    pub card_radius: f32,
    pub action_radius: f32,
}

fn hex(rgb: u32) -> Hsla {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    }
    .into()
}

fn ring(color: Hsla, w: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(w),
        inset: false,
    }
}

fn drop(y: f32, blur: f32, spread: f32, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

impl Look {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let card_radius = (f32::from(theme.radius_lg) - 2.).max(4.);
        let action_radius = f32::from(theme.radius_sm) + 1.;
        if theme.mode.is_dark() {
            let line = theme.border;
            Self {
                card: theme.overlay,
                ink: theme.ink,
                text: hex(0xc8c8cc),
                muted: theme.muted,
                button: theme.subtle,
                button_hover: hex(0x2e2e33),
                hairline: hsla(0., 0., 1., 0.16),
                success: theme.green,
                danger: theme.red,
                shadow: theme.shadow_popover.clone(),
                close_shadow: vec![ring(line, 1.), drop(1., 3., 0., hsla(0., 0., 0., 0.3))],
                card_radius,
                action_radius,
            }
        } else {
            let line = theme.border;
            Self {
                card: theme.overlay,
                ink: theme.ink,
                text: hex(0x404040),
                muted: theme.muted,
                button: theme.subtle,
                button_hover: hex(0xe6e6e7),
                hairline: Rgba {
                    r: 23. / 255.,
                    g: 23. / 255.,
                    b: 23. / 255.,
                    a: 0.14,
                }
                .into(),
                success: theme.success,
                danger: theme.red,
                shadow: theme.shadow_popover.clone(),
                close_shadow: vec![ring(line, 1.), drop(1., 3., 0., hsla(0., 0., 0., 0.08))],
                card_radius,
                action_radius,
            }
        }
    }
}

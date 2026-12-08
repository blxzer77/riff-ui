//! Visual tokens for [`super::OnboardingFrame`] and [`super::OnboardingPreview`]
//! (`.ui-obw`).

use gpui_kit::{BoxShadow, Hsla, Rgba, hsla, point, px};
use riff_ui::theme::RiffTheme;

#[derive(Clone, Debug)]
pub struct OnboardingLook {
    pub is_dark: bool,
    pub bg: Hsla,
    pub page: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub sk: Hsla,
    pub side: Hsla,
    pub dark: Hsla,
    pub on_dark: Hsla,
    pub blue: Hsla,
    pub blue_soft: Hsla,
    pub purple: Hsla,
    pub pink: Hsla,
    pub red: Hsla,
    pub green_bg: Hsla,
    pub green_fg: Hsla,
    pub mark: Hsla,
    pub shadow: Vec<BoxShadow>,
    pub shadow_firm: Vec<BoxShadow>,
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

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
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

impl OnboardingLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                is_dark: true,
                bg: hex(0x0f0f10),
                page: hex(0x0e0e10),
                card: hex(0x18181a),
                ink: rgba(255, 255, 255, 0.92),
                muted: rgba(255, 255, 255, 0.60),
                faint: rgba(255, 255, 255, 0.42),
                line: rgba(255, 255, 255, 0.07),
                sk: rgba(255, 255, 255, 0.06),
                side: rgba(255, 255, 255, 0.015),
                dark: rgba(255, 255, 255, 0.92),
                on_dark: hex(0x111111),
                blue: hex(0x4fb0fe),
                blue_soft: rgba(79, 176, 254, 0.14),
                purple: hex(0xb98af0),
                pink: hex(0xf06db5),
                red: hex(0xff8a7a),
                green_bg: rgba(95, 200, 138, 0.14),
                green_fg: hex(0x7dcf9f),
                mark: rgba(77, 141, 255, 0.85),
                shadow: vec![
                    ring(rgba(255, 255, 255, 0.08), 0.5),
                    drop(1., 2., 0., hsla(0., 0., 0., 0.30)),
                ],
                shadow_firm: vec![
                    ring(rgba(255, 255, 255, 0.18), 0.5),
                    drop(2., 6., 0., hsla(0., 0., 0., 0.40)),
                ],
            }
        } else {
            Self {
                is_dark: false,
                bg: hex(0xffffff),
                page: hex(0xf8f8f8),
                card: hex(0xffffff),
                ink: rgba(0, 0, 0, 0.88),
                muted: rgba(0, 0, 0, 0.61),
                faint: rgba(0, 0, 0, 0.45),
                line: rgba(0, 0, 0, 0.06),
                sk: rgba(0, 0, 0, 0.05),
                side: rgba(0, 0, 0, 0.018),
                dark: rgba(0, 0, 0, 0.88),
                on_dark: hex(0xfcfcfc),
                blue: hex(0x0190fe),
                blue_soft: rgba(1, 144, 254, 0.10),
                purple: hex(0xa651f0),
                pink: hex(0xee3e9e),
                red: hex(0xd93a2b),
                green_bg: rgba(95, 200, 138, 0.14),
                green_fg: hex(0x1e8a4f),
                mark: rgba(0, 96, 226, 0.78),
                shadow: vec![
                    ring(rgba(0, 0, 0, 0.06), 0.5),
                    drop(1., 1., -1., hsla(0., 0., 0., 0.10)),
                    drop(1., 2., 0., hsla(0., 0., 0., 0.05)),
                ],
                shadow_firm: vec![
                    ring(rgba(0, 0, 0, 0.14), 0.5),
                    drop(1., 1., -1., hsla(0., 0., 0., 0.12)),
                    drop(2., 6., 0., hsla(0., 0., 0., 0.06)),
                ],
            }
        }
    }
}

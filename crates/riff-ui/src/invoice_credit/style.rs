use std::sync::Arc;

use gpui_kit::{BoxShadow, Hsla, Pixels, RenderImage, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const MAX_WIDTH: Pixels = px(760.);
pub(crate) const NARROW_BP: Pixels = px(560.);
pub(crate) const LOGO_SIZE: f32 = 24.0;

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub seg_bg: Hsla,
    pub thumb_bg: Hsla,
    pub inset: Hsla,
    pub paper: Hsla,
    pub card_line: Hsla,
    pub line: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub ok: Hsla,
    pub ok_bg: Hsla,
    pub hover: Hsla,
    pub primary_top: Hsla,
    pub primary_bottom: Hsla,
    pub primary_ring: Hsla,
    pub primary_fg: Hsla,
    pub tray_radius: Pixels,
    pub seg_radius: Pixels,
    pub thumb_radius: Pixels,
    pub btn_radius: Pixels,
    pub sheet_radius: Pixels,
    pub credit_tray_radius: Pixels,
    pub credit_card_radius: Pixels,
    pub check_radius: Pixels,
    pub amount_radius: Pixels,
    pub primary_radius: Pixels,
    pub badge_radius: Pixels,
    pub thumb_shadow: Vec<BoxShadow>,
    pub btn_shadow: Vec<BoxShadow>,
    pub sheet_shadow: Vec<BoxShadow>,
    pub credit_tray_shadow: Vec<BoxShadow>,
    pub amount_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let card_line = theme.border;
        let line = theme.border;

        let thumb_shadow = vec![
            css_shadow(1., 2., 0., rgba(0, 0, 0, if dark { 0.35 } else { 0.08 })),
            BoxShadow {
                color: if dark {
                    rgba(255, 255, 255, 0.06)
                } else {
                    rgba(0, 0, 0, 0.04)
                },
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: false,
            },
        ];

        let btn_shadow = vec![
            BoxShadow {
                color: card_line,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: true,
            },
            css_shadow(1., 1., 0., rgba(0, 0, 0, if dark { 0.25 } else { 0.03 })),
        ];

        let sheet_shadow = vec![BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.22 } else { 0.04 }),
            offset: point(px(0.), px(-2.)),
            blur_radius: px(5.),
            spread_radius: px(0.),
            inset: false,
        }];

        let credit_tray_shadow = vec![BoxShadow {
            color: line,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: true,
        }];

        let amount_shadow = vec![BoxShadow {
            color: card_line,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: true,
        }];

        Self {
            tray: theme.subtle,
            seg_bg: theme.subtle,
            thumb_bg: if dark { hex(0x313135) } else { theme.surface },
            inset: theme.subtle,
            paper: theme.surface,
            card_line,
            line,
            ink: theme.ink,
            text: theme.ink,
            muted: theme.muted,
            accent: theme.blue,
            ok: theme.success,
            ok_bg: if dark {
                theme.success_soft
            } else {
                hex(0xe6f5ec)
            },
            hover: theme.subtle,
            primary_top: if dark { hex(0xf4f4f5) } else { hex(0x323137) },
            primary_bottom: if dark { hex(0xe4e4e7) } else { hex(0x201e25) },
            primary_ring: if dark {
                rgba(0, 0, 0, 0.6)
            } else {
                hex(0x0d0d0d)
            },
            primary_fg: if dark { hex(0x121213) } else { hex(0xffffff) },
            tray_radius: theme.radius_lg + px(8.),
            seg_radius: theme.radius,
            thumb_radius: (theme.radius - px(3.)).max(px(0.)),
            btn_radius: px(10.),
            sheet_radius: theme.radius_lg + px(4.),
            credit_tray_radius: px(18.),
            credit_card_radius: px(14.),
            check_radius: px(6.),
            amount_radius: px(12.),
            primary_radius: px(10.),
            badge_radius: px(8.),
            thumb_shadow,
            btn_shadow,
            sheet_shadow,
            credit_tray_shadow,
            amount_shadow,
        }
    }
}

/// Rasterizes the 24×24 `.ui-iv__logo` circle:
/// `conic-gradient(from 210deg, #2f6bff, #8fb0ff, #2f6bff)` with an
/// anti-aliased radial inner cutout at `4.0..4.5px`.
pub(crate) fn rasterize_conic_logo(scale: f32) -> Arc<RenderImage> {
    let s = scale.clamp(1.0, 4.0);
    let dim = (LOGO_SIZE * s).round().max(24.0) as u32;
    let center = dim as f32 * 0.5;
    let outer_r = (LOGO_SIZE * 0.5) * s;
    let inner_r0 = 4.0 * s;
    let inner_r1 = 4.5 * s;
    let inner_span = (inner_r1 - inner_r0).max(0.5);

    // #2f6bff -> (47, 107, 255), #8fb0ff -> (143, 176, 255)
    let c0 = [47.0_f32, 107.0, 255.0];
    let c1 = [143.0_f32, 176.0, 255.0];

    let mut bgra = vec![0u8; (dim * dim * 4) as usize];
    for py in 0..dim {
        let dy = py as f32 + 0.5 - center;
        for px_i in 0..dim {
            let dx = px_i as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let outer_a = (outer_r + 0.5 - dist).clamp(0.0, 1.0);
            if outer_a <= 0.0 {
                continue;
            }
            let inner_a = ((dist - inner_r0) / inner_span).clamp(0.0, 1.0);
            let a = outer_a * inner_a;
            if a <= 0.0 {
                continue;
            }

            // CSS conic-gradient: 0deg is 12 o'clock (0, -1), increasing clockwise.
            let theta_deg = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
            let u = (theta_deg - 210.0).rem_euclid(360.0) / 360.0;
            let t = if u <= 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 };

            let r = (c0[0] + (c1[0] - c0[0]) * t).round().clamp(0.0, 255.0) as u8;
            let g = (c0[1] + (c1[1] - c0[1]) * t).round().clamp(0.0, 255.0) as u8;
            let b = (c0[2] + (c1[2] - c0[2]) * t).round().clamp(0.0, 255.0) as u8;
            let alpha = (a * 255.0).round().clamp(0.0, 255.0) as u8;

            let idx = ((py * dim + px_i) * 4) as usize;
            bgra[idx] = b;
            bgra[idx + 1] = g;
            bgra[idx + 2] = r;
            bgra[idx + 3] = alpha;
        }
    }

    let img = RgbaImage::from_raw(dim, dim, bgra).expect("exact conic logo buffer size");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

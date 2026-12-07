//! Geometry constants, light/dark palettes, gradient samplers, and animation
//! curves for [`super::EmptyCalendar`].

use gpui_kit::base::Easing;

use crate::theme::RiffTheme;

pub(crate) const VIEW_W: f32 = 320.0;
pub(crate) const VIEW_H: f32 = 240.0;
pub(crate) const ASPECT_H_OVER_W: f32 = 2.0 / 3.0;

pub(crate) const OUTER_TX: f32 = 30.0;
pub(crate) const OUTER_TY: f32 = 47.0;
pub(crate) const OUTER_SCALE: f32 = 0.814;

pub(crate) const CARD_X: f32 = 40.0;
pub(crate) const CARD_Y: f32 = 20.0;
pub(crate) const CARD_W: f32 = 240.0;
pub(crate) const CARD_H: f32 = 140.0;
pub(crate) const CARD_RX: f32 = 10.0;
pub(crate) const CARD_CX: f32 = 160.0;
pub(crate) const CARD_CY: f32 = 90.0;

pub(crate) const SHIMMER_PERIOD_MS: f32 = 2400.0;
pub(crate) const BREATHE_PERIOD_MS: f32 = 5000.0;
pub(crate) const HOVER_SPEED: f32 = 9.0;

/// Card transform `(translate(dx, dy) rotate(deg))` around `(160, 90)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardTransform {
    pub dx: f32,
    pub dy: f32,
    pub deg: f32,
}

pub(crate) const LEFT_REST: CardTransform = CardTransform {
    dx: -22.0,
    dy: 0.0,
    deg: -3.0,
};
pub(crate) const LEFT_HOVER: CardTransform = CardTransform {
    dx: -48.0,
    dy: 4.0,
    deg: -7.0,
};
pub(crate) const RIGHT_REST: CardTransform = CardTransform {
    dx: 22.0,
    dy: 0.0,
    deg: 3.0,
};
pub(crate) const RIGHT_HOVER: CardTransform = CardTransform {
    dx: 48.0,
    dy: 4.0,
    deg: 7.0,
};
pub(crate) const FRONT_REST: CardTransform = CardTransform {
    dx: 0.0,
    dy: 0.0,
    deg: 0.0,
};
pub(crate) const FRONT_HOVER: CardTransform = CardTransform {
    dx: 0.0,
    dy: -8.0,
    deg: 2.0,
};

impl CardTransform {
    pub(crate) fn lerp(a: Self, b: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            dx: a.dx + (b.dx - a.dx) * t,
            dy: a.dy + (b.dy - a.dy) * t,
            deg: a.deg + (b.deg - a.deg) * t,
        }
    }

    /// Maps a point `(gx, gy)` in the outer-group coordinate system back to
    /// card-local `(320x240)` coordinates.
    #[inline]
    pub(crate) fn inverse(self, gx: f32, gy: f32) -> (f32, f32) {
        let ux = gx - CARD_CX - self.dx;
        let uy = gy - CARD_CY - self.dy;
        if self.deg.abs() < 1e-5 {
            return (CARD_CX + ux, CARD_CY + uy);
        }
        let (s, c) = self.deg.to_radians().sin_cos();
        (CARD_CX + ux * c + uy * s, CARD_CY - ux * s + uy * c)
    }
}

#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

#[inline]
const fn rgba(r: u8, g: u8, b: u8, a: f32) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Palette {
    pub card_bg: [f32; 4],
    pub card_border: [f32; 4],
    pub shadow_alpha: f32,
    pub title: [f32; 4],
    pub badge_bg: [f32; 4],
    pub badge_fg: [f32; 4],
    pub bar_a: [f32; 4],
    pub bar_b: [f32; 4],
    pub btn_bg: [f32; 4],
    pub btn_border: [f32; 4],
    pub btn_fg: [f32; 4],
    pub edge_end: [f32; 3],
}

impl Palette {
    pub(crate) fn from_theme(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                card_bg: rgb(0x23, 0x23, 0x26),
                card_border: rgba(255, 255, 255, 0.08),
                shadow_alpha: 0.40,
                title: rgb(0x8f, 0x8f, 0x8f),
                badge_bg: rgba(250, 176, 130, 0.16),
                badge_fg: rgb(0xfa, 0xb0, 0x82),
                bar_a: rgb(0x2a, 0x2a, 0x2d),
                bar_b: rgb(0x36, 0x36, 0x3b),
                btn_bg: rgb(0x2a, 0x2a, 0x2d),
                btn_border: rgba(255, 255, 255, 0.08),
                btn_fg: rgb(0x6b, 0x6b, 0x70),
                edge_end: [
                    0x3a as f32 / 255.0,
                    0x3a as f32 / 255.0,
                    0x3f as f32 / 255.0,
                ],
            }
        } else {
            Self {
                card_bg: rgb(0xff, 0xff, 0xff),
                card_border: rgb(0xe4, 0xe7, 0xec),
                shadow_alpha: 0.06,
                title: rgb(0x8a, 0x8a, 0x8a),
                badge_bg: rgb(0xfe, 0xf8, 0xef),
                badge_fg: rgb(0xfa, 0xb0, 0x82),
                bar_a: rgb(0xef, 0xf1, 0xf4),
                bar_b: rgb(0xdd, 0xe1, 0xe5),
                btn_bg: rgb(0xf4, 0xf4, 0xf6),
                btn_border: rgb(0xe4, 0xe7, 0xec),
                btn_fg: rgb(0x9a, 0x9a, 0xa3),
                edge_end: [
                    0xe4 as f32 / 255.0,
                    0xe7 as f32 / 255.0,
                    0xec as f32 / 255.0,
                ],
            }
        }
    }
}

/// Evaluates `2.4s ease-in-out infinite` shimmer blend factor in `0.0..=1.0`.
pub(crate) fn shimmer_factor(elapsed_ms: f32) -> f32 {
    let phase = elapsed_ms.rem_euclid(SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS;
    let ease = Easing::EaseInOut;
    if phase < 0.5 {
        ease.sample(phase * 2.0)
    } else {
        ease.sample((1.0 - phase) * 2.0)
    }
}

/// Evaluates `5s ease-in-out infinite` breathing `(opacity, scale)` for the pastel blob.
pub(crate) fn breathe_state(elapsed_ms: f32) -> (f32, f32) {
    let phase = elapsed_ms.rem_euclid(BREATHE_PERIOD_MS) / BREATHE_PERIOD_MS;
    let ease = Easing::EaseInOut;
    let u = if phase < 0.5 {
        ease.sample(phase * 2.0)
    } else {
        ease.sample((1.0 - phase) * 2.0)
    };
    (0.85 + 0.15 * u, 1.0 + 0.06 * u)
}

#[inline]
pub(crate) fn lerp_rgba(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// Samples the horizontal pastel blob gradient (`0% #FFA0AB`, `33% #FFB89E`,
/// `66% #C8A8E5`, `100% #A8B5FF`, all at opacity `0.25`).
#[inline]
pub(crate) fn sample_blob_gradient(u: f32) -> [f32; 4] {
    const STOPS: [(f32, [f32; 3]); 4] = [
        (0.00, [1.0, 160.0 / 255.0, 171.0 / 255.0]),
        (0.33, [1.0, 184.0 / 255.0, 158.0 / 255.0]),
        (0.66, [200.0 / 255.0, 168.0 / 255.0, 229.0 / 255.0]),
        (1.00, [168.0 / 255.0, 181.0 / 255.0, 1.0]),
    ];
    let t = u.clamp(0.0, 1.0);
    for pair in STOPS.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * f,
                c0[1] + (c1[1] - c0[1]) * f,
                c0[2] + (c1[2] - c0[2]) * f,
                0.25,
            ];
        }
    }
    [STOPS[3].1[0], STOPS[3].1[1], STOPS[3].1[2], 0.25]
}

/// Samples the front card's 6-stop pastel bottom-edge gradient (`x = 40..280`).
#[inline]
pub(crate) fn sample_bottom_edge_gradient(u: f32, end_rgb: [f32; 3]) -> [f32; 3] {
    let stops: [(f32, [f32; 3]); 6] = [
        (0.00, end_rgb),
        (0.18, [1.0, 181.0 / 255.0, 188.0 / 255.0]),
        (0.40, [1.0, 197.0 / 255.0, 171.0 / 255.0]),
        (0.60, [213.0 / 255.0, 187.0 / 255.0, 239.0 / 255.0]),
        (0.82, [181.0 / 255.0, 192.0 / 255.0, 1.0]),
        (1.00, end_rgb),
    ];
    let t = u.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * f,
                c0[1] + (c1[1] - c0[1]) * f,
                c0[2] + (c1[2] - c0[2]) * f,
            ];
        }
    }
    end_rgb
}

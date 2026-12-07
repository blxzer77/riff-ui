//! Tokens, shadows, tilt math, easing curves, and radial glare rasterization
//! for riff-uiux's `.ui-tc` (`TiltCard`).

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{Bounds, BoxShadow, Pixels, Point, RenderImage, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::paint::{mix, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const DEFAULT_MAX_TILT: f32 = 10.0;
pub(crate) const DEFAULT_SCALE: f32 = 1.02;
pub(crate) const DEFAULT_PERSPECTIVE: f32 = 900.0;
pub(crate) const DEFAULT_RADIUS: Pixels = px(20.);
pub(crate) const ACTIVE_LIFT_PX: f32 = -2.0;
pub(crate) const FOCUS_LIFT_PX: f32 = -4.0;
pub(crate) const TRACK_DURATION: Duration = Duration::from_millis(140);
pub(crate) const SPRING_RETURN_DURATION: Duration = Duration::from_millis(700);
pub(crate) const GLARE_FALLOFF_STOP: f32 = 0.55;

/// Live tilt angles (degrees) and glare coordinates (percent `0..=100`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltReadout {
    pub active: bool,
    pub rx: f32,
    pub ry: f32,
    pub gx: f32,
    pub gy: f32,
}

impl TiltReadout {
    pub const fn resting() -> Self {
        Self {
            active: false,
            rx: 0.0,
            ry: 0.0,
            gx: 50.0,
            gy: 50.0,
        }
    }
}

impl Default for TiltReadout {
    fn default() -> Self {
        Self::resting()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub shadow_rest: [BoxShadow; 2],
    pub shadow_active: [BoxShadow; 2],
    pub glare_alpha: f32,
    pub rim_alpha: f32,
}

impl Look {
    pub fn of(theme: &RiffTheme) -> Self {
        if theme.mode.is_dark() {
            Self {
                shadow_rest: [
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.40)),
                    css_shadow(8., 24., -12., rgba(0, 0, 0, 0.60)),
                ],
                shadow_active: [
                    css_shadow(2., 4., 0., rgba(0, 0, 0, 0.40)),
                    css_shadow(28., 56., -16., rgba(0, 0, 0, 0.75)),
                ],
                glare_alpha: 0.24,
                rim_alpha: 0.14,
            }
        } else {
            Self {
                shadow_rest: [
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.06)),
                    css_shadow(8., 24., -12., rgba(0, 0, 0, 0.18)),
                ],
                shadow_active: [
                    css_shadow(2., 4., 0., rgba(0, 0, 0, 0.05)),
                    css_shadow(24., 48., -16., rgba(0, 0, 0, 0.30)),
                ],
                glare_alpha: 0.32,
                rim_alpha: 0.18,
            }
        }
    }
}

pub(crate) fn lerp_shadows(from: &[BoxShadow; 2], to: &[BoxShadow; 2], t: f32) -> [BoxShadow; 2] {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return from.clone();
    }
    if t >= 1.0 {
        return to.clone();
    }
    std::array::from_fn(|i| {
        let a = &from[i];
        let b = &to[i];
        BoxShadow {
            color: mix(a.color, b.color, t),
            offset: a.offset + (b.offset - a.offset) * t,
            blur_radius: a.blur_radius + (b.blur_radius - a.blur_radius) * t,
            spread_radius: a.spread_radius + (b.spread_radius - a.spread_radius) * t,
            inset: false,
        }
    })
}

/// Computes `(rx, ry, gx, gy)` matching upstream riff-uiux `TiltCard`:
/// - `rx = (0.5 - ny) * 2 * max_tilt` (deg)
/// - `ry = (nx - 0.5) * 2 * max_tilt` (deg)
/// - `gx = nx * 100`, `gy = ny * 100` (percent)
pub(crate) fn compute_tilt(nx: f32, ny: f32, max_tilt: f32) -> (f32, f32, f32, f32) {
    let nx = nx.clamp(0.0, 1.0);
    let ny = ny.clamp(0.0, 1.0);
    let tilt = if max_tilt.is_finite() && max_tilt >= 0.0 {
        max_tilt
    } else {
        DEFAULT_MAX_TILT
    };
    let rx = (0.5 - ny) * 2.0 * tilt;
    let ry = (nx - 0.5) * 2.0 * tilt;
    let gx = nx * 100.0;
    let gy = ny * 100.0;
    (rx, ry, gx, gy)
}

pub(crate) fn pointer_normalized(pos: Point<Pixels>, bounds: Bounds<Pixels>) -> (f32, f32) {
    let w = bounds.size.width.as_f32();
    let h = bounds.size.height.as_f32();
    if w <= 0.5 || h <= 0.5 {
        return (0.5, 0.5);
    }
    let nx = ((pos.x.as_f32() - bounds.left().as_f32()) / w).clamp(0.0, 1.0);
    let ny = ((pos.y.as_f32() - bounds.top().as_f32()) / h).clamp(0.0, 1.0);
    (nx, ny)
}

/// Subtle 2D directional nudge proportional to `(rx, ry)` and `perspective`
/// for GPUI's non-warped card fallback (strictly `(0, 0)` when centered).
pub(crate) fn tilt_shift_px(rx: f32, ry: f32, perspective: f32, scale: f32) -> (f32, f32) {
    let persp_gain = (DEFAULT_PERSPECTIVE / perspective.max(200.0)).clamp(0.4, 2.0);
    let scale_gain = (1.0 + (scale - 1.0) * 4.0).clamp(0.8, 1.4);
    let gain = 0.22 * persp_gain * scale_gain;
    let dx = (ry * gain).clamp(-3.0, 3.0);
    let dy = (-rx * gain).clamp(-3.0, 3.0);
    (dx, dy)
}

/// Evaluates a CSS `cubic-bezier(x1, y1, x2, y2)` easing curve at `x in 0..=1`.
pub(crate) fn eval_cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;

    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;

    let sample_x = |t: f32| ((ax * t + bx) * t + cx) * t;
    let deriv_x = |t: f32| (3.0 * ax * t + 2.0 * bx) * t + cx;
    let sample_y = |t: f32| ((ay * t + by) * t + cy) * t;

    let mut t = x;
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..8 {
        let err = sample_x(t) - x;
        if err.abs() < 1e-6 {
            break;
        }
        if err < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let d = deriv_x(t);
        let next = if d.abs() > 1e-6 {
            t - err / d
        } else {
            0.5 * (lo + hi)
        };
        t = if next > lo && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
    }
    sample_y(t)
}

/// Smooth ease-out curve used during `140ms` live pointer tracking.
pub(crate) fn eval_track_ease(u: f32) -> f32 {
    eval_cubic_bezier(0.22, 1.0, 0.36, 1.0, u)
}

/// Gentle spring-settle cubic-bezier used during `700ms` pointer-leave return.
pub(crate) fn eval_spring_return(u: f32) -> f32 {
    eval_cubic_bezier(0.22, 1.12, 0.36, 1.0, u)
}

/// Parameters for rasterizing the pointer-following glare & tilted-edge rim.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlareSpec {
    pub w_css: f32,
    pub h_css: f32,
    pub gx_pct: f32,
    pub gy_pct: f32,
    pub glare_alpha: f32,
    /// Optional directional rim `(unit_dx, unit_dy, strength)` along the tilted edge.
    pub rim: Option<(f32, f32, f32)>,
}

/// Rasterizes CSS `radial-gradient(circle at gx gy, rgba(255,255,255,a), transparent 55%)`
/// plus an optional tilted-edge specular rim into straight BGRA bytes.
pub(crate) fn rasterize_glare_bgra(spec: &GlareSpec) -> (u32, u32, Vec<u8>) {
    let w_css = spec.w_css.max(8.0);
    let h_css = spec.h_css.max(8.0);
    let scale = (160.0 / w_css.max(h_css)).clamp(0.25, 1.0);
    let rw = (w_css * scale).round().clamp(16.0, 160.0) as u32;
    let rh = (h_css * scale).round().clamp(16.0, 160.0) as u32;

    let cx = (spec.gx_pct / 100.0).clamp(0.0, 1.0) * w_css;
    let cy = (spec.gy_pct / 100.0).clamp(0.0, 1.0) * h_css;
    // CSS `radial-gradient(circle at gx gy, ...)` uses `farthest-corner` by default.
    let r_max = cx.max(w_css - cx).hypot(cy.max(h_css - cy)).max(1.0);
    let r_fade = (GLARE_FALLOFF_STOP * r_max).max(1e-3);

    let rwi = rw as usize;
    let rhi = rh as usize;
    let half_w = w_css * 0.5;
    let half_h = h_css * 0.5;
    let mut bgra = vec![0u8; rwi * rhi * 4];

    for y in 0..rhi {
        let py = ((y as f32) + 0.5) / (rh as f32) * h_css;
        let row = y * rwi;
        for x in 0..rwi {
            let px_x = ((x as f32) + 0.5) / (rw as f32) * w_css;
            let mut a = 0.0_f32;
            if spec.glare_alpha > 0.0 {
                let d = (px_x - cx).hypot(py - cy);
                let falloff = (1.0 - d / r_fade).clamp(0.0, 1.0);
                a = spec.glare_alpha * falloff;
            }
            if let Some((dir_x, dir_y, rim_strength)) = spec.rim {
                let edge_dist = px_x.min(w_css - px_x).min(py).min(h_css - py);
                if edge_dist < 2.0 {
                    let vx = px_x - half_w;
                    let vy = py - half_h;
                    let len = vx.hypot(vy).max(1e-4);
                    let align = ((vx / len) * dir_x + (vy / len) * dir_y).max(0.0);
                    let edge_fade = (1.0 - edge_dist / 2.0).clamp(0.0, 1.0);
                    let rim_a = rim_strength * align * edge_fade;
                    a = a + rim_a * (1.0 - a);
                }
            }
            let idx = (row + x) * 4;
            // Keep white RGB on transparent pixels so bilinear upscaling never halos gray.
            bgra[idx] = 255;
            bgra[idx + 1] = 255;
            bgra[idx + 2] = 255;
            bgra[idx + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    (rw, rh, bgra)
}

pub(crate) fn rasterize_glare_image(spec: &GlareSpec) -> Option<Arc<RenderImage>> {
    let (rw, rh, bgra) = rasterize_glare_bgra(spec);
    let img = RgbaImage::from_raw(rw, rh, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

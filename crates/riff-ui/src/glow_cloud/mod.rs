//! riff-uiux `GlowCloud`: a glowing orange or blue cloud mascot over an
//! optional sky gradient with goo-merged puffs, soft halo/edge glow, inner
//! radial gradient body, specular highlight, and shaded pill eyes that float,
//! follow the pointer, blink, and squish + wink on click.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, Corners, CursorStyle, ElementId, InteractiveElement as _, IntoElement,
    MouseMoveEvent, ObjectFit, ParentElement as _, Pixels, Point, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, Window, canvas, div, img, point, px, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::theme::RiffTheme;
pub use style::GlowCloudColor;
use style::{
    CORE, CloudPalette, DEFAULT_LABEL, DEFAULT_SIZE, EYE_H, EYE_LEFT_X, EYE_RIGHT_X, EYE_RX, EYE_W,
    EYE_Y, MAX_SVG_SIZE, PUFFS, VIEW_SIZE,
};

pub type GlowCloudClickHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct GlowCloudPin {
    pub freeze: Option<Duration>,
}

const SHADOW_BOX_X: f32 = 40.0;
const SHADOW_BOX_Y: f32 = 185.0;
const SHADOW_BOX_W: f32 = 160.0;
const SHADOW_BOX_H: f32 = 50.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct AssetKey {
    color: GlowCloudColor,
    dark: bool,
    background: bool,
    rast_size: u32,
    sky_size: u32,
}

#[derive(Clone)]
struct CachedAssets {
    sky: Option<Arc<RenderImage>>,
    shadow: Arc<RenderImage>,
    body: Arc<RenderImage>,
    eye: Arc<RenderImage>,
}

struct GlowCloudState {
    started: Instant,
    last_tick: Instant,
    hovered: bool,
    gaze: (f32, f32),
    target_gaze: (f32, f32),
    click_at: Option<Instant>,
    click_count: usize,
    root_bounds: Cell<Bounds<Pixels>>,
    assets: Option<(AssetKey, CachedAssets)>,
}

/// A glowing cloud mascot illustration with pointer-following eyes, idle
/// floating/blinking motion, and click squish + right-eye wink.
#[derive(IntoElement)]
pub struct GlowCloud {
    id: ElementId,
    color: GlowCloudColor,
    background: bool,
    follow_pointer: bool,
    label: SharedString,
    size: Option<Pixels>,
    on_click: Option<GlowCloudClickHandler>,
    pin: Option<GlowCloudPin>,
}

impl GlowCloud {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            color: GlowCloudColor::default(),
            background: true,
            follow_pointer: true,
            label: DEFAULT_LABEL.into(),
            size: None,
            on_click: None,
            pin: None,
        }
    }

    pub fn color(mut self, color: GlowCloudColor) -> Self {
        self.color = color;
        self
    }

    pub fn background(mut self, background: bool) -> Self {
        self.background = background;
        self
    }

    pub fn follow_pointer(mut self, follow: bool) -> Self {
        self.follow_pointer = follow;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: GlowCloudPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

/// Evaluates resting/floating kinematics at elapsed time `t_secs`:
/// `(float_y, lift, shadow_scale_x, shadow_opacity)`.
///
/// At `t_secs == 0.0`: `float_y = 0.0`, `lift = 0.5`, `shadow_scale_x = 0.94`,
/// `shadow_opacity = 0.29`.
pub(crate) fn float_kinematics(t_secs: f32) -> (f32, f32, f32, f32) {
    let wave = (t_secs * TAU / 3.6).sin();
    let float_y = -6.0 * wave;
    let lift = 0.5 - 0.5 * wave;
    let shadow_scale_x = 0.88 + 0.12 * lift;
    let shadow_opacity = 0.22 + 0.14 * lift;
    (float_y, lift, shadow_scale_x, shadow_opacity)
}

/// Evaluates click squish `(sx, sy)` and right-eye wink vertical scale at
/// `elapsed_secs` after click.
pub(crate) fn squish_and_wink(elapsed_secs: f32) -> (f32, f32, f32) {
    if !(0.0..0.42).contains(&elapsed_secs) {
        return (1.0, 1.0, 1.0);
    }
    let p = (elapsed_secs / 0.42).clamp(0.0, 1.0);
    let decay = (1.0 - p) * (1.0 - p);
    let osc = (p * TAU).sin();
    let sx = 1.0 + 0.12 * osc * decay;
    let sy = 1.0 - 0.10 * osc * decay;

    let wink_r = if elapsed_secs < 0.36 {
        let wp = (elapsed_secs / 0.36).clamp(0.0, 1.0);
        if wp < 0.3 {
            1.0 - 0.88 * (wp / 0.3)
        } else if wp < 0.6 {
            0.12
        } else {
            0.12 + 0.88 * ((wp - 0.6) / 0.4)
        }
    } else {
        1.0
    };
    (sx, sy, wink_r)
}

/// Evaluates periodic symmetric blink vertical eye scale (open `1.0` at `t=0`).
pub(crate) fn idle_blink_scale(t_secs: f32) -> f32 {
    let phase = t_secs.rem_euclid(4.6);
    if (3.80..3.89).contains(&phase) {
        let u = (phase - 3.80) / 0.09;
        1.0 - 0.9 * u
    } else if (3.89..=3.98).contains(&phase) {
        let u = (phase - 3.89) / 0.09;
        0.1 + 0.9 * u
    } else {
        1.0
    }
}

/// Computes target eye gaze offset `(dx, dy)` in SVG units from a pointer
/// position relative to the cloud container bounds.
pub(crate) fn gaze_target(cursor: Point<Pixels>, bounds: Bounds<Pixels>) -> (f32, f32) {
    let half_w = (bounds.size.width.as_f32() * 0.5).max(1.0);
    let half_h = (bounds.size.height.as_f32() * 0.5).max(1.0);
    let mut nx = (cursor.x.as_f32() - bounds.center().x.as_f32()) / half_w;
    let mut ny = (cursor.y.as_f32() - bounds.center().y.as_f32()) / half_h;
    let len = nx.hypot(ny);
    if len > 1.0 {
        nx /= len;
        ny /= len;
    }
    (nx * 10.0, ny * 6.0)
}

#[inline]
fn over_pm(dst: &mut [f32; 4], src_rgb: [f32; 3], src_a: f32) {
    if src_a <= 0.0 {
        return;
    }
    let inv = 1.0 - src_a;
    dst[0] = src_rgb[0] * src_a + dst[0] * inv;
    dst[1] = src_rgb[1] * src_a + dst[1] * inv;
    dst[2] = src_rgb[2] * src_a + dst[2] * inv;
    dst[3] = src_a + dst[3] * inv;
}

#[inline]
fn over_pm_premul(dst: &mut [f32; 4], src: [f32; 4]) {
    if src[3] <= 0.0 {
        return;
    }
    let inv = 1.0 - src[3];
    dst[0] = src[0] + dst[0] * inv;
    dst[1] = src[1] + dst[1] * inv;
    dst[2] = src[2] + dst[2] * inv;
    dst[3] = src[3] + dst[3] * inv;
}

#[inline]
fn lerp_rgb(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn cloud_union_sdf(x: f32, y: f32) -> f32 {
    let rx = CORE.0 + CORE.2 * 0.5;
    let ry = CORE.1 + CORE.3 * 0.5;
    let dx = (x - rx).abs() - CORE.2 * 0.5;
    let dy = (y - ry).abs() - CORE.3 * 0.5;
    let mut d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0);
    for &(cx, cy, r) in &PUFFS {
        let cd = (x - cx).hypot(y - cy) - r;
        if cd < d {
            d = cd;
        }
    }
    d
}

#[inline]
fn ellipse_sdf(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let nx = (x - cx) / rx;
    let ny = (y - cy) / ry;
    let r = nx.hypot(ny);
    if r <= 1e-4 {
        return -rx.min(ry);
    }
    let grad = (nx / rx).hypot(ny / ry) / r;
    (r - 1.0) / grad.max(1e-5)
}

#[inline]
fn capsule_sdf(x: f32, y: f32, cx: f32, y0: f32, y1: f32, r: f32) -> f32 {
    let cy = y.clamp(y0, y1);
    (x - cx).hypot(y - cy) - r
}

fn gaussian_kernel(sigma: f32) -> (usize, Vec<f32>) {
    let rad = (sigma * 3.0).ceil() as usize;
    let ksize = rad * 2 + 1;
    let mut kernel = vec![0.0f32; ksize];
    let inv2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut sum = 0.0f32;
    for (i, slot) in kernel.iter_mut().enumerate() {
        let d = i as f32 - rad as f32;
        let v = (-d * d * inv2s2).exp();
        *slot = v;
        sum += v;
    }
    for v in &mut kernel {
        *v /= sum;
    }
    (rad, kernel)
}

fn gaussian_blur_f32(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.05 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let (rad, kernel) = gaussian_kernel(sigma);
    let ksize = kernel.len();
    let mut horiz = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + w - x);
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let sx = x + k - rad;
                acc += src[row + sx] * kw;
            }
            horiz[row + x] = acc;
        }
    }
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + h - y);
        for x in 0..w {
            let mut acc = 0.0f32;
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let sy = y + k - rad;
                acc += horiz[sy * w + x] * kw;
            }
            out[row + x] = acc;
        }
    }
    out
}

fn gaussian_blur_rgba(src: &[[f32; 4]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 4]> {
    if sigma < 0.05 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let (rad, kernel) = gaussian_kernel(sigma);
    let ksize = kernel.len();
    let mut horiz = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + w - x);
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let px = src[row + x + k - rad];
                acc[0] += px[0] * kw;
                acc[1] += px[1] * kw;
                acc[2] += px[2] * kw;
                acc[3] += px[3] * kw;
            }
            horiz[row + x] = acc;
        }
    }
    let mut out = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let row = y * w;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + h - y);
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let px = horiz[(y + k - rad) * w + x];
                acc[0] += px[0] * kw;
                acc[1] += px[1] * kw;
                acc[2] += px[2] * kw;
                acc[3] += px[3] * kw;
            }
            out[row + x] = acc;
        }
    }
    out
}

fn pm_to_render_image(pm: &[[f32; 4]], w: u32, h: u32) -> Option<Arc<RenderImage>> {
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let idx = i * 4;
        bgra[idx] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    let img = RgbaImage::from_raw(w, h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

fn build_sky(palette: &CloudPalette, size_px: u32) -> Option<Arc<RenderImage>> {
    let sz = size_px as usize;
    let mut pm = vec![[0.0f32; 4]; sz * sz];
    let inv_sz = 1.0 / (sz as f32);
    for y in 0..sz {
        let vy = (y as f32 + 0.5) * inv_sz;
        let base = lerp_rgb(palette.sky_top, palette.sky_bottom, vy);
        let row = y * sz;
        for x in 0..sz {
            let vx = (x as f32 + 0.5) * inv_sz;
            let mut c = [base[0], base[1], base[2], 1.0];
            // Overlay radial-gradient(60% 55% at 62% 42%, sky-light 0%, transparent 70%)
            let d = ((vx - 0.62) / 0.60).hypot((vy - 0.42) / 0.55);
            if d < 0.70 {
                let falloff = 1.0 - d / 0.70;
                over_pm(
                    &mut c,
                    [
                        palette.sky_light[0],
                        palette.sky_light[1],
                        palette.sky_light[2],
                    ],
                    palette.sky_light[3] * falloff,
                );
            }
            pm[row + x] = c;
        }
    }
    pm_to_render_image(&pm, size_px, size_px)
}

fn build_ground_shadow(palette: &CloudPalette, rast_size: u32) -> Option<Arc<RenderImage>> {
    let s = rast_size as f32 / VIEW_SIZE;
    let w = (SHADOW_BOX_W * s).round().max(16.0) as usize;
    let h = (SHADOW_BOX_H * s).round().max(16.0) as usize;
    let mut raw = vec![0.0f32; w * h];
    for y in 0..h {
        let svg_y = SHADOW_BOX_Y + (y as f32 + 0.5) / s;
        let row = y * w;
        for x in 0..w {
            let svg_x = SHADOW_BOX_X + (x as f32 + 0.5) / s;
            let d = ellipse_sdf(svg_x, svg_y, 120.0, 210.0, 54.0, 7.0);
            raw[row + x] = (0.5 - d * s).clamp(0.0, 1.0);
        }
    }
    let blurred = gaussian_blur_f32(&raw, w, h, 5.0 * s);
    let col = palette.shadow;
    let rgb = [col[0], col[1], col[2]];
    let mut pm = vec![[0.0f32; 4]; w * h];
    for (slot, &a) in pm.iter_mut().zip(blurred.iter()) {
        if a > 0.0 {
            over_pm(slot, rgb, a * col[3]);
        }
    }
    pm_to_render_image(&pm, w as u32, h as u32)
}

fn build_cloud_body(palette: &CloudPalette, rast_size: u32) -> Option<Arc<RenderImage>> {
    let sz = rast_size as usize;
    let n = sz * sz;
    let s = rast_size as f32 / VIEW_SIZE;

    // 1. Goo shape mask: union of PUFFS + CORE -> blur(3.5) -> clamp(28*a - 12, 0, 1)
    let mut raw = vec![0.0f32; n];
    for y in 0..sz {
        let svg_y = (y as f32 + 0.5) / s;
        let row = y * sz;
        for x in 0..sz {
            let svg_x = (x as f32 + 0.5) / s;
            let d = cloud_union_sdf(svg_x, svg_y);
            raw[row + x] = (0.5 - d * s).clamp(0.0, 1.0);
        }
    }
    let goo_blur = gaussian_blur_f32(&raw, sz, sz, 3.5 * s);
    let shape: Vec<f32> = goo_blur
        .into_iter()
        .map(|a| (28.0 * a - 12.0).clamp(0.0, 1.0))
        .collect();

    let mut cloud_pm = vec![[0.0f32; 4]; n];

    // 2. Halo: #shape filled with halo, blur stdDeviation=9
    let halo_a = gaussian_blur_f32(&shape, sz, sz, 9.0 * s);
    let halo_rgb = [palette.halo[0], palette.halo[1], palette.halo[2]];
    for (dst, &a) in cloud_pm.iter_mut().zip(halo_a.iter()) {
        if a > 0.0 {
            over_pm(dst, halo_rgb, a * palette.halo[3]);
        }
    }

    // 3. Edge: #shape filled with edge, blur stdDeviation=1.6
    let edge_a = gaussian_blur_f32(&shape, sz, sz, 1.6 * s);
    let edge_rgb = [palette.edge[0], palette.edge[1], palette.edge[2]];
    for (dst, &a) in cloud_pm.iter_mut().zip(edge_a.iter()) {
        if a > 0.0 {
            over_pm(dst, edge_rgb, a * palette.edge[3]);
        }
    }

    // 4a. Interior base vertical linear gradient (y=56..182): 0 -> rim, 1 -> white
    let mut interior_pm = vec![[0.0f32; 4]; n];
    for y in 0..sz {
        let svg_y = (y as f32 + 0.5) / s;
        let gt = ((svg_y - 56.0) / (182.0 - 56.0)).clamp(0.0, 1.0);
        let rgb = lerp_rgb(palette.rim, palette.white, gt);
        let row = y * sz;
        for slot in &mut interior_pm[row..row + sz] {
            *slot = [rgb[0], rgb[1], rgb[2], 1.0];
        }
    }

    // 4b. Colored body: puffs+core transformed translate(0, 2) + scale(0.9, 0.87)
    //     about (120, 120), radialGradient(cx=120, cy=108, r=78), blur stdDeviation=7
    let mut body_raw = vec![[0.0f32; 4]; n];
    for y in 0..sz {
        let svg_y = (y as f32 + 0.5) / s;
        let ly = 120.0 + (svg_y - 122.0) / 0.87;
        let row = y * sz;
        for x in 0..sz {
            let svg_x = (x as f32 + 0.5) / s;
            let lx = 120.0 + (svg_x - 120.0) / 0.9;
            let d = cloud_union_sdf(lx, ly);
            let cov = (0.5 - d * 0.885 * s).clamp(0.0, 1.0);
            if cov > 0.0 {
                let dist = ((lx - 120.0).hypot(ly - 108.0) / 78.0).clamp(0.0, 1.0);
                let rgb = if dist <= 0.6 {
                    lerp_rgb(palette.body_1, palette.body_2, dist / 0.6)
                } else {
                    lerp_rgb(palette.body_2, palette.body_3, (dist - 0.6) / 0.4)
                };
                body_raw[row + x] = [rgb[0] * cov, rgb[1] * cov, rgb[2] * cov, cov];
            }
        }
    }
    let body_blur = gaussian_blur_rgba(&body_raw, sz, sz, 7.0 * s);
    for (dst, &src) in interior_pm.iter_mut().zip(body_blur.iter()) {
        over_pm_premul(dst, src);
    }

    // 4c. Top specular shine ellipse: cx=104, cy=80, rx=30, ry=12, #fff, opacity 0.32, blur 5
    let mut shine_raw = vec![0.0f32; n];
    for y in 0..sz {
        let svg_y = (y as f32 + 0.5) / s;
        let row = y * sz;
        for x in 0..sz {
            let svg_x = (x as f32 + 0.5) / s;
            let d = ellipse_sdf(svg_x, svg_y, 104.0, 80.0, 30.0, 12.0);
            shine_raw[row + x] = (0.5 - d * s).clamp(0.0, 1.0);
        }
    }
    let shine_a = gaussian_blur_f32(&shine_raw, sz, sz, 5.0 * s);
    for (dst, &a) in interior_pm.iter_mut().zip(shine_a.iter()) {
        if a > 0.0 {
            over_pm(dst, [1.0, 1.0, 1.0], a * 0.32);
        }
    }

    // Mask interior by #shape alpha and composite over halo + edge
    for i in 0..n {
        let m = shape[i];
        if m > 0.0 {
            let p = interior_pm[i];
            over_pm_premul(&mut cloud_pm[i], [p[0] * m, p[1] * m, p[2] * m, p[3] * m]);
        }
    }

    pm_to_render_image(&cloud_pm, rast_size, rast_size)
}

fn build_eye_pill(palette: &CloudPalette) -> Option<Arc<RenderImage>> {
    // Rasterize one crisp 4x pill (18x31 SVG units -> 72x124 px) with padded blur
    let s = 4.0f32;
    let pad_svg = 8.0f32;
    let full_w = ((EYE_W + pad_svg * 2.0) * s).round() as usize;
    let full_h = ((EYE_H + pad_svg * 2.0) * s).round() as usize;

    let mut stroke_raw = vec![0.0f32; full_w * full_h];
    for y in 0..full_h {
        let sy = (y as f32 + 0.5) / s - pad_svg;
        let row = y * full_w;
        for x in 0..full_w {
            let sx = (x as f32 + 0.5) / s - pad_svg;
            // Shifted down y + 2.5, strokeWidth = 5.0 (half-width 2.5)
            let sdf_shifted =
                capsule_sdf(sx, sy - 2.5, EYE_W * 0.5, EYE_RX, EYE_H - EYE_RX, EYE_RX);
            let dist_to_stroke = sdf_shifted.abs() - 2.5;
            stroke_raw[row + x] = (0.5 - dist_to_stroke * s).clamp(0.0, 1.0);
        }
    }
    let shade_blur = gaussian_blur_f32(&stroke_raw, full_w, full_h, 1.6 * s);

    let out_w = (EYE_W * s).round() as usize;
    let out_h = (EYE_H * s).round() as usize;
    let pad_px = (pad_svg * s).round() as usize;
    let mut pm = vec![[0.0f32; 4]; out_w * out_h];
    let shade_rgb = [
        palette.eye_shade[0],
        palette.eye_shade[1],
        palette.eye_shade[2],
    ];

    for y in 0..out_h {
        let sy = (y as f32 + 0.5) / s;
        let gt = (sy / EYE_H).clamp(0.0, 1.0);
        let fill_rgb = lerp_rgb(palette.white, palette.eye, gt);
        let row = y * out_w;
        let src_row = (y + pad_px) * full_w + pad_px;
        for x in 0..out_w {
            let sx = (x as f32 + 0.5) / s;
            let sdf = capsule_sdf(sx, sy, EYE_W * 0.5, EYE_RX, EYE_H - EYE_RX, EYE_RX);
            let cov = (0.5 - sdf * s).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let mut c = [fill_rgb[0], fill_rgb[1], fill_rgb[2], 1.0];
            let sa = shade_blur[src_row + x];
            if sa > 0.0 {
                over_pm(&mut c, shade_rgb, sa * palette.eye_shade[3]);
            }
            pm[row + x] = [c[0] * cov, c[1] * cov, c[2] * cov, cov];
        }
    }

    pm_to_render_image(&pm, out_w as u32, out_h as u32)
}

fn build_assets(key: AssetKey) -> Option<CachedAssets> {
    let palette = CloudPalette::resolve(key.color, key.dark, key.background);
    let sky = if key.background {
        Some(build_sky(&palette, key.sky_size)?)
    } else {
        None
    };
    let shadow = build_ground_shadow(&palette, key.rast_size)?;
    let body = build_cloud_body(&palette, key.rast_size)?;
    let eye = build_eye_pill(&palette)?;
    Some(CachedAssets {
        sky,
        shadow,
        body,
        eye,
    })
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TestProbe {
    pub gaze: (f32, f32),
    pub click_count: usize,
    pub squish_active: bool,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_PROBE: Cell<TestProbe> = const { Cell::new(TestProbe {
        gaze: (0.0, 0.0),
        click_count: 0,
        squish_active: false,
    }) };
}

impl RenderOnce for GlowCloud {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let dark = theme.mode.is_dark();
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.as_ref().and_then(|p| p.freeze);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                let now = Instant::now();
                GlowCloudState {
                    started: now,
                    last_tick: now,
                    hovered: false,
                    gaze: (0.0, 0.0),
                    target_gaze: (0.0, 0.0),
                    click_at: None,
                    click_count: 0,
                    root_bounds: Cell::new(Bounds::default()),
                    assets: None,
                }
            });

        let (t_secs, gaze, squish_elapsed, click_count, measured_w) = {
            let now = Instant::now();
            state.update(cx, |s, _| {
                let dt = now
                    .saturating_duration_since(s.last_tick)
                    .as_secs_f32()
                    .clamp(0.0, 0.05);
                s.last_tick = now;

                if frozen.is_some() || reduce_motion {
                    s.gaze = s.target_gaze;
                } else {
                    let alpha = 1.0 - (-dt * 12.0).exp();
                    s.gaze.0 += (s.target_gaze.0 - s.gaze.0) * alpha;
                    s.gaze.1 += (s.target_gaze.1 - s.gaze.1) * alpha;
                }

                let t_secs = match frozen {
                    Some(d) => d.as_secs_f32(),
                    None if reduce_motion => 0.0,
                    None => now.saturating_duration_since(s.started).as_secs_f32(),
                };
                let squish_elapsed = s
                    .click_at
                    .map(|at| now.saturating_duration_since(at).as_secs_f32());
                if squish_elapsed.is_some_and(|e| e >= 0.42) {
                    s.click_at = None;
                }
                (
                    t_secs,
                    s.gaze,
                    squish_elapsed,
                    s.click_count,
                    s.root_bounds.get().size.width.as_f32(),
                )
            })
        };

        let _ = click_count;
        if frozen.is_none() && !reduce_motion {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let container_px = self.size.map(|s| s.as_f32()).unwrap_or_else(|| {
            if measured_w > 1.0 {
                measured_w
            } else {
                DEFAULT_SIZE
            }
        });
        let svg_px = container_px.min(MAX_SVG_SIZE);
        let scale = window.scale_factor().clamp(1.0, 2.0);
        let rast_size = ((svg_px * scale).round() as u32).clamp(160, 640);
        let sky_size = ((container_px * scale).round() as u32).clamp(160, 640);

        let asset_key = AssetKey {
            color: self.color,
            dark,
            background: self.background,
            rast_size,
            sky_size,
        };
        let assets = state.update(cx, |s, _| {
            if let Some((k, ref cached)) = s.assets
                && k == asset_key
            {
                return Some(cached.clone());
            }
            let built = build_assets(asset_key);
            if let Some(ref c) = built {
                s.assets = Some((asset_key, c.clone()));
            }
            built
        });

        let (float_y, _lift, shadow_scale_x, shadow_opacity) = float_kinematics(t_secs);
        let (squish_sx, squish_sy, wink_r) = match squish_elapsed {
            Some(e) if frozen.is_none() && !reduce_motion => squish_and_wink(e),
            _ => (1.0, 1.0, 1.0),
        };
        let blink = if frozen.is_some() || reduce_motion {
            1.0
        } else {
            idle_blink_scale(t_secs)
        };
        let eye_scale_l = blink;
        let eye_scale_r = blink.min(wink_r);

        #[cfg(test)]
        LAST_PROBE.set(TestProbe {
            gaze,
            click_count,
            squish_active: squish_elapsed.is_some_and(|e| e < 0.42),
        });

        let st_bounds = state.clone();
        let st_hover = state.clone();
        let st_move = state.clone();
        let st_click = state.clone();
        let follow = self.follow_pointer;
        let on_click = self.on_click;
        let explicit_size = self.size;
        let is_frozen = frozen.is_some();

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(self.label)
            .relative()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_hover(move |over, _, cx| {
                st_hover.update(cx, |s, cx| {
                    s.hovered = *over;
                    if !*over {
                        s.target_gaze = (0.0, 0.0);
                        if is_frozen {
                            s.gaze = (0.0, 0.0);
                        }
                        cx.notify();
                    }
                });
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                if !follow {
                    return;
                }
                st_move.update(cx, |s, cx| {
                    let b = s.root_bounds.get();
                    if b.size.width > px(1.) && b.size.height > px(1.) {
                        let target = gaze_target(ev.position, b);
                        s.target_gaze = target;
                        if is_frozen {
                            s.gaze = target;
                        }
                        cx.notify();
                    }
                });
            })
            .on_click(move |_, window, cx| {
                st_click.update(cx, |s, cx| {
                    s.click_at = Some(Instant::now());
                    s.click_count += 1;
                    cx.notify();
                });
                if let Some(cb) = &on_click {
                    cb(window, cx);
                }
            });

        root = if let Some(sz) = explicit_size {
            root.w(sz).h(sz)
        } else {
            root.w_full().h(px(container_px))
        };

        // Measure container bounds for responsive sizing & pointer gaze origin
        let st_resize = state.clone();
        root = root.child(
            canvas(
                move |bounds: Bounds<Pixels>, window, cx| {
                    let s = st_bounds.read(cx);
                    let prev = s.root_bounds.get();
                    s.root_bounds.set(bounds);
                    if explicit_size.is_none()
                        && (prev.size.width - bounds.size.width).abs() > px(1.)
                    {
                        let st = st_resize.clone();
                        window.on_next_frame(move |_, cx| {
                            st.update(cx, |_, cx| cx.notify());
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        );

        if let Some(assets) = assets {
            if let Some(sky_im) = assets.sky {
                root = root.child(
                    img(sky_im)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                );
            }

            let svg_u = svg_px / VIEW_SIZE;
            let shadow_im = assets.shadow;
            let body_im = assets.body;
            let eye_im = assets.eye;

            let sw_px = SHADOW_BOX_W * shadow_scale_x * svg_u;
            let sh_px = SHADOW_BOX_H * svg_u;
            let shadow_left = (120.0 - SHADOW_BOX_W * shadow_scale_x * 0.5) * svg_u;
            let shadow_top = SHADOW_BOX_Y * svg_u;

            let cloud_canvas = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    let ox = bounds.origin.x;
                    let oy = bounds.origin.y;
                    let u = bounds.size.width.as_f32() / VIEW_SIZE;

                    // Cloud body transformed by float_y and squish about (120, 120)
                    let bw = VIEW_SIZE * squish_sx * u;
                    let bh = VIEW_SIZE * squish_sy * u;
                    let bx = ox + px((120.0 - 120.0 * squish_sx) * u);
                    let by = oy + px((120.0 + float_y - 120.0 * squish_sy) * u);
                    let body_bounds = Bounds::new(point(bx, by), size(px(bw), px(bh)));
                    let _ = window.paint_image(
                        body_bounds,
                        body_bounds,
                        Corners::all(px(0.)),
                        body_im.clone(),
                        0,
                        false,
                    );

                    // Left and right pill eyes with gaze, float, squish, and blink/wink
                    for (base_x, eye_sy) in [(EYE_LEFT_X, eye_scale_l), (EYE_RIGHT_X, eye_scale_r)]
                    {
                        let cx_svg = base_x + EYE_W * 0.5 + gaze.0;
                        let cy_svg = EYE_Y + EYE_H * 0.5 + gaze.1;
                        let tx = 120.0 + (cx_svg - 120.0) * squish_sx;
                        let ty = 120.0 + float_y + (cy_svg - 120.0) * squish_sy;
                        let ew = EYE_W * squish_sx * u;
                        let eh = (EYE_H * eye_sy * squish_sy * u).max(1.5);
                        let eb = Bounds::new(
                            point(ox + px(tx * u - ew * 0.5), oy + px(ty * u - eh * 0.5)),
                            size(px(ew), px(eh)),
                        );
                        let _ = window.paint_image(
                            eb,
                            eb,
                            Corners::all(px(0.)),
                            eye_im.clone(),
                            0,
                            false,
                        );
                    }
                },
            )
            .size_full();

            let stage = div()
                .relative()
                .flex_none()
                .w(px(svg_px))
                .h(px(svg_px))
                .child(
                    div()
                        .absolute()
                        .left(px(shadow_left))
                        .top(px(shadow_top))
                        .w(px(sw_px))
                        .h(px(sh_px))
                        .opacity(shadow_opacity)
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |b: Bounds<Pixels>, (), window: &mut Window, _| {
                                    let _ = window.paint_image(
                                        b,
                                        b,
                                        Corners::all(px(0.)),
                                        shadow_im.clone(),
                                        0,
                                        false,
                                    );
                                },
                            )
                            .size_full(),
                        ),
                )
                .child(div().absolute().inset_0().size_full().child(cloud_canvas));

            root = root.child(stage);
        }

        root.test_support()
    }
}

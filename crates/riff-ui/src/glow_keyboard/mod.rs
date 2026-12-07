//! riff-uiux `GlowKeyboard`: floating glass AI chat composer above an
//! interactive 79-key ISO-DE QWERTZ glass keyboard and a 2-layer morphing
//! gradient floor that launches rising color waves on every keystroke.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::f32::consts::{PI, TAU};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, BoxShadow, Corners, CursorStyle, Edges, ElementId,
    FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ObjectFit,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, img, point, prelude::FluentBuilder as _, px, quad,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{Fill as PaintFill, Scale, paint_box, parse_svg_path};
use crate::theme::{RiffTheme, css_shadow};
use style::{
    ASPECT_H_OVER_W, BOARD_BORDER, BOARD_H, BOARD_LEFT, BOARD_RADIUS, BOARD_TOP, BOARD_W,
    CARET_BLINK_MS, CARET_H, CARET_W, COLOR_GEOM, COMPOSER_BORDER, COMPOSER_GAP, COMPOSER_H,
    COMPOSER_LEFT, COMPOSER_PAD, COMPOSER_TOP, COMPOSER_W, DEFAULT_WIDTH, DEMO_KEY_HOLD_MS,
    DEMO_START_MS, FLASH_DURATION_MS, FLOOR_CYCLE_MS, FloorLayerGeom, GLOW_BOX_H, GLOW_BOX_LEFT,
    GLOW_BOX_TOP, GLOW_BOX_W, HARD_GLOW_PERIOD_MS, INPUT_FS, KEY_DOWN_DY, KEY_DOWN_SCALE,
    KEY_PRESS_HOLD_MS, KEYS, KeyKind, LIGHT_GEOM, Look, MAX_WAVES, MID_GLOW_PERIOD_MS, ORB_SIZE,
    STAGE_W, TOUCHID_BORDER, TOUCHID_DIAM, WAVE_TOTAL_MS, build_wave_path, find_key_index,
    keys_for_char, morph_angle, sample_crest_gradient, sample_drift, wave_rise,
};
pub use style::{DEFAULT_LABEL, DEFAULT_PLACEHOLDER, DEFAULT_PROMPTS};

pub type GlowKeyboardSubmitHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Deterministic overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlowKeyboardPin {
    pub freeze: Option<Duration>,
    pub value: Option<SharedString>,
    pub active_keys: Vec<SharedString>,
}

/// Interactive AI chat composer floating over an ISO-DE QWERTZ glass keyboard
/// and a morphing multi-layer gradient floor.
#[derive(IntoElement)]
pub struct GlowKeyboard {
    id: ElementId,
    prompts: Vec<SharedString>,
    placeholder: SharedString,
    label: SharedString,
    width: Option<Pixels>,
    reduced_motion: bool,
    on_submit: Option<GlowKeyboardSubmitHandler>,
    pin: Option<GlowKeyboardPin>,
}

impl GlowKeyboard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            prompts: DEFAULT_PROMPTS
                .iter()
                .map(|&s| SharedString::from(s))
                .collect(),
            placeholder: DEFAULT_PLACEHOLDER.into(),
            label: DEFAULT_LABEL.into(),
            width: None,
            reduced_motion: false,
            on_submit: None,
            pin: None,
        }
    }

    pub fn prompts(mut self, prompts: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.prompts = prompts.into_iter().map(Into::into).collect();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets an explicit stage width; height scales proportionally (`11:6`).
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    pub fn on_submit(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: GlowKeyboardPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

/* ---------- Gaussian blur & RenderImage rasterizers ---------- */

/// Kovesi 3-pass box-blur radii matching a Gaussian of standard deviation `sigma`.
fn box_blur_radii(sigma: f32) -> [usize; 3] {
    if sigma < 0.25 {
        return [0, 0, 0];
    }
    let s2 = sigma * sigma;
    let w_ideal = (4.0 * s2 + 1.0).sqrt();
    let mut wl = w_ideal.floor() as usize;
    if wl.is_multiple_of(2) {
        wl = wl.saturating_sub(1);
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let m_ideal =
        (12.0 * s2 - 3.0 * (wl * wl) as f32 - 12.0 * wl as f32 - 9.0) / (-4.0 * wl as f32 - 4.0);
    let m = (m_ideal.round() as isize).clamp(0, 3) as usize;
    let mut radii = [0usize; 3];
    for (i, slot) in radii.iter_mut().enumerate() {
        let width = if i < m { wl } else { wu };
        *slot = (width - 1) / 2;
    }
    radii
}

fn gaussian_kernel(sigma: f32) -> (usize, Vec<f32>) {
    if sigma < 0.25 {
        return (0, vec![1.0]);
    }
    let rad = (sigma * 3.0).ceil() as usize;
    let mut k = vec![0.0f32; rad * 2 + 1];
    let inv2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut sum = 0.0f32;
    for (i, slot) in k.iter_mut().enumerate() {
        let d = i as f32 - rad as f32;
        let v = (-d * d * inv2s2).exp();
        *slot = v;
        sum += v;
    }
    for v in &mut k {
        *v /= sum;
    }
    (rad, k)
}

fn box_blur_rgba_h(src: &[[f32; 4]], dst: &mut [[f32; 4]], w: usize, h: usize, r: usize) {
    let inv_k = 1.0 / (2 * r + 1) as f64;
    let init_end = (r + 1).min(w);
    for y in 0..h {
        let row = y * w;
        let mut acc = [0.0f64; 4];
        for p in &src[row..row + init_end] {
            acc[0] += f64::from(p[0]);
            acc[1] += f64::from(p[1]);
            acc[2] += f64::from(p[2]);
            acc[3] += f64::from(p[3]);
        }
        for x in 0..w {
            dst[row + x] = [
                (acc[0] * inv_k) as f32,
                (acc[1] * inv_k) as f32,
                (acc[2] * inv_k) as f32,
                (acc[3] * inv_k) as f32,
            ];
            let add_x = x + r + 1;
            if add_x < w {
                let p = src[row + add_x];
                acc[0] += f64::from(p[0]);
                acc[1] += f64::from(p[1]);
                acc[2] += f64::from(p[2]);
                acc[3] += f64::from(p[3]);
            }
            if x >= r {
                let p = src[row + x - r];
                acc[0] -= f64::from(p[0]);
                acc[1] -= f64::from(p[1]);
                acc[2] -= f64::from(p[2]);
                acc[3] -= f64::from(p[3]);
            }
        }
    }
}

fn box_blur_rgba_v(src: &[[f32; 4]], dst: &mut [[f32; 4]], w: usize, h: usize, r: usize) {
    let inv_k = 1.0 / (2 * r + 1) as f64;
    let init_end = (r + 1).min(h);
    for x in 0..w {
        let mut acc = [0.0f64; 4];
        for y in 0..init_end {
            let p = src[y * w + x];
            acc[0] += f64::from(p[0]);
            acc[1] += f64::from(p[1]);
            acc[2] += f64::from(p[2]);
            acc[3] += f64::from(p[3]);
        }
        for y in 0..h {
            dst[y * w + x] = [
                (acc[0] * inv_k) as f32,
                (acc[1] * inv_k) as f32,
                (acc[2] * inv_k) as f32,
                (acc[3] * inv_k) as f32,
            ];
            let add_y = y + r + 1;
            if add_y < h {
                let p = src[add_y * w + x];
                acc[0] += f64::from(p[0]);
                acc[1] += f64::from(p[1]);
                acc[2] += f64::from(p[2]);
                acc[3] += f64::from(p[3]);
            }
            if y >= r {
                let p = src[(y - r) * w + x];
                acc[0] -= f64::from(p[0]);
                acc[1] -= f64::from(p[1]);
                acc[2] -= f64::from(p[2]);
                acc[3] -= f64::from(p[3]);
            }
        }
    }
}

fn box_blur_scalar_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let inv_k = 1.0 / (2 * r + 1) as f64;
    let init_end = (r + 1).min(w);
    for y in 0..h {
        let row = y * w;
        let mut acc = 0.0f64;
        for &p in &src[row..row + init_end] {
            acc += f64::from(p);
        }
        for x in 0..w {
            dst[row + x] = (acc * inv_k) as f32;
            let add_x = x + r + 1;
            if add_x < w {
                acc += f64::from(src[row + add_x]);
            }
            if x >= r {
                acc -= f64::from(src[row + x - r]);
            }
        }
    }
}

fn box_blur_scalar_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let inv_k = 1.0 / (2 * r + 1) as f64;
    let init_end = (r + 1).min(h);
    for x in 0..w {
        let mut acc = 0.0f64;
        for y in 0..init_end {
            acc += f64::from(src[y * w + x]);
        }
        for y in 0..h {
            dst[y * w + x] = (acc * inv_k) as f32;
            let add_y = y + r + 1;
            if add_y < h {
                acc += f64::from(src[add_y * w + x]);
            }
            if y >= r {
                acc -= f64::from(src[(y - r) * w + x]);
            }
        }
    }
}

fn blur_rgba(src: &[[f32; 4]], w: usize, h: usize, sx: f32, sy: f32) -> Vec<[f32; 4]> {
    let mut cur = src.to_vec();
    let mut tmp = vec![[0.0f32; 4]; w * h];

    if sx >= 3.0 {
        for r in box_blur_radii(sx) {
            if r > 0 {
                box_blur_rgba_h(&cur, &mut tmp, w, h, r);
                std::mem::swap(&mut cur, &mut tmp);
            }
        }
    } else {
        let (rad_x, kx) = gaussian_kernel(sx);
        if rad_x > 0 {
            for y in 0..h {
                let row = y * w;
                for x in 0..w {
                    let mut acc = [0.0f32; 4];
                    let ks = rad_x.saturating_sub(x);
                    let ke = kx.len().min(rad_x + w - x);
                    for (ki, &kw) in kx.iter().enumerate().take(ke).skip(ks) {
                        let p = cur[row + x + ki - rad_x];
                        acc[0] += p[0] * kw;
                        acc[1] += p[1] * kw;
                        acc[2] += p[2] * kw;
                        acc[3] += p[3] * kw;
                    }
                    tmp[row + x] = acc;
                }
            }
            std::mem::swap(&mut cur, &mut tmp);
        }
    }

    if sy >= 3.0 {
        for r in box_blur_radii(sy) {
            if r > 0 {
                box_blur_rgba_v(&cur, &mut tmp, w, h, r);
                std::mem::swap(&mut cur, &mut tmp);
            }
        }
    } else {
        let (rad_y, ky) = gaussian_kernel(sy);
        if rad_y > 0 {
            for y in 0..h {
                let ks = rad_y.saturating_sub(y);
                let ke = ky.len().min(rad_y + h - y);
                let row = y * w;
                for x in 0..w {
                    let mut acc = [0.0f32; 4];
                    for (ki, &kw) in ky.iter().enumerate().take(ke).skip(ks) {
                        let p = cur[(y + ki - rad_y) * w + x];
                        acc[0] += p[0] * kw;
                        acc[1] += p[1] * kw;
                        acc[2] += p[2] * kw;
                        acc[3] += p[3] * kw;
                    }
                    tmp[row + x] = acc;
                }
            }
            std::mem::swap(&mut cur, &mut tmp);
        }
    }
    cur
}

fn blur_scalar(src: &[f32], w: usize, h: usize, sx: f32, sy: f32) -> Vec<f32> {
    let mut cur = src.to_vec();
    let mut tmp = vec![0.0f32; w * h];

    if sx >= 3.0 {
        for r in box_blur_radii(sx) {
            if r > 0 {
                box_blur_scalar_h(&cur, &mut tmp, w, h, r);
                std::mem::swap(&mut cur, &mut tmp);
            }
        }
    } else {
        let (rad_x, kx) = gaussian_kernel(sx);
        if rad_x > 0 {
            for y in 0..h {
                let row = y * w;
                for x in 0..w {
                    let mut acc = 0.0f32;
                    let ks = rad_x.saturating_sub(x);
                    let ke = kx.len().min(rad_x + w - x);
                    for (ki, &kw) in kx.iter().enumerate().take(ke).skip(ks) {
                        acc += cur[row + x + ki - rad_x] * kw;
                    }
                    tmp[row + x] = acc;
                }
            }
            std::mem::swap(&mut cur, &mut tmp);
        }
    }

    if sy >= 3.0 {
        for r in box_blur_radii(sy) {
            if r > 0 {
                box_blur_scalar_v(&cur, &mut tmp, w, h, r);
                std::mem::swap(&mut cur, &mut tmp);
            }
        }
    } else {
        let (rad_y, ky) = gaussian_kernel(sy);
        if rad_y > 0 {
            for y in 0..h {
                let ks = rad_y.saturating_sub(y);
                let ke = ky.len().min(rad_y + h - y);
                let row = y * w;
                for x in 0..w {
                    let mut acc = 0.0f32;
                    for (ki, &kw) in ky.iter().enumerate().take(ke).skip(ks) {
                        acc += cur[(y + ki - rad_y) * w + x] * kw;
                    }
                    tmp[row + x] = acc;
                }
            }
            std::mem::swap(&mut cur, &mut tmp);
        }
    }
    cur
}

#[inline]
fn over_pm(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 1e-5 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * inv;
    dst[1] = rgb[1] * a + dst[1] * inv;
    dst[2] = rgb[2] * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

#[inline]
fn over_pm_premul(dst: &mut [f32; 4], src: [f32; 4]) {
    if src[3] <= 1e-5 {
        return;
    }
    let inv = 1.0 - src[3];
    dst[0] = src[0] + dst[0] * inv;
    dst[1] = src[1] + dst[1] * inv;
    dst[2] = src[2] + dst[2] * inv;
    dst[3] = src[3] + dst[3] * inv;
}

#[inline]
fn rounded_rect_sdf(x: f32, y: f32, rect: [f32; 4], r: f32) -> f32 {
    let r = r.min(rect[2] * 0.5).min(rect[3] * 0.5);
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let hx = rect[2] * 0.5 - r;
    let hy = rect[3] * 0.5 - r;
    let qx = (x - cx).abs() - hx;
    let qy = (y - cy).abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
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

fn floor_layer_mapping(
    geom: &FloorLayerGeom,
    drift: (f32, f32, f32, f32),
    scale_res: f32,
    pad: f32,
) -> (f32, f32, f32, f32, f32, f32) {
    let (tx, ty, sx, sy) = drift;
    let bleed_x = geom.box_left - 0.1017 * geom.box_w;
    let bleed_w = geom.box_w * 1.2034;
    let bleed_y = geom.box_top - 0.3127 * geom.box_h;
    let bleed_h = geom.box_h * 1.6254;

    let ox = bleed_x + 0.50 * bleed_w;
    let oy = bleed_y + 0.70 * bleed_h;
    let eff_x = ox + (bleed_x - ox) * sx + tx;
    let eff_y = oy + (bleed_y - oy) * sy + ty;
    let eff_w = bleed_w * sx;
    let eff_h = bleed_h * sy;

    let map_sx = (eff_w / geom.vb_w) * scale_res;
    let map_sy = (eff_h / geom.vb_h) * scale_res;
    let map_dx = eff_x * scale_res + pad;
    let map_dy = eff_y * scale_res + pad;
    (map_sx, map_sy, map_dx, map_dy, bleed_x, bleed_y)
}

/// Active rising elliptical keypress wave `(cx_stage, rise)` in `0.0..=1.0`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ActiveWaveSample {
    pub cx_stage: f32,
    pub rise: f32,
}

/// Rasterizes the 2-layer morphing gradient floor + rising keypress waves onto
/// `--ui-gk-bg`, optionally compositing the floating composer glow directly
/// into the same full-bleed stage image so there is no inner texture seam.
#[cfg(test)]
pub(crate) fn rasterize_floor(
    dark: bool,
    elapsed_ms: f32,
    waves: &[ActiveWaveSample],
) -> Option<Arc<RenderImage>> {
    rasterize_floor_with_glow(dark, elapsed_ms, waves, None)
}

fn rasterize_floor_with_glow(
    dark: bool,
    elapsed_ms: f32,
    waves: &[ActiveWaveSample],
    glow: Option<(f32, f32)>,
) -> Option<Arc<RenderImage>> {
    const RW: u32 = 440;
    const RH: u32 = 240;
    let scale_res = RW as f32 / STAGE_W;
    let angle = morph_angle(elapsed_ms);

    let c_drift = sample_drift(elapsed_ms, false);
    let l_drift = sample_drift(elapsed_ms, true);

    let c_sig_x = COLOR_GEOM.blur_u * c_drift.2 * scale_res;
    let c_sig_y = COLOR_GEOM.blur_u * c_drift.3 * scale_res;
    let l_sig_x = LIGHT_GEOM.blur_u * l_drift.2 * scale_res;
    let l_sig_y = LIGHT_GEOM.blur_u * l_drift.3 * scale_res;

    let max_sig = c_sig_x.max(c_sig_y).max(l_sig_x).max(l_sig_y);
    let pad = (max_sig * 3.0).ceil() as u32 + 2;
    let pw = RW + pad * 2;
    let ph = RH + pad * 2;
    let pwi = pw as usize;
    let phi = ph as usize;
    let p_len = pwi * phi;

    // 1. Color wave layer + rising color ellipses
    let (c_sx, c_sy, c_dx, c_dy, c_bleed_x, c_bleed_y) =
        floor_layer_mapping(&COLOR_GEOM, c_drift, scale_res, pad as f32);
    let c_path = build_wave_path(&COLOR_GEOM, angle);
    let c_cmds = parse_svg_path(&c_path);
    let mut c_mask = vec![0u8; p_len];
    let c_xform = Transform::scale(c_sx, c_sy).then(&Transform::translation(c_dx, c_dy));
    Mask::new(c_cmds.as_slice())
        .size(pw, ph)
        .origin(Origin::TopLeft)
        .transform(Some(c_xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut c_mask, None);

    // Stamp active rising color ellipses (`rx=230, ry=320, cy=1361.7 - r*470 - 461.7`)
    for wv in waves {
        let ex = wv.cx_stage - c_bleed_x;
        let ey = 1361.7 - wv.rise * 470.0 - c_bleed_y;
        let rx = 230.0f32;
        let ry = 320.0f32;
        let x0 = ((ex - rx) * c_sx + c_dx).floor().max(0.0) as usize;
        let x1 = (((ex + rx) * c_sx + c_dx).ceil().max(0.0) as usize).min(pwi);
        let y0 = ((ey - ry) * c_sy + c_dy).floor().max(0.0) as usize;
        let y1 = (((ey + ry) * c_sy + c_dy).ceil().max(0.0) as usize).min(phi);
        for py in y0..y1 {
            let vy = ((py as f32 + 0.5) - c_dy) / c_sy;
            let ny = (vy - ey) / ry;
            let row = py * pwi;
            for px_i in x0..x1 {
                let vx = ((px_i as f32 + 0.5) - c_dx) / c_sx;
                let nx = (vx - ex) / rx;
                let d2 = nx * nx + ny * ny;
                if d2 <= 1.0 {
                    c_mask[row + px_i] = 255;
                }
            }
        }
    }

    let mut color_pm = vec![[0.0f32; 4]; p_len];
    for y in 0..phi {
        let y_svg = ((y as f32 + 0.5) - c_dy) / c_sy.max(1e-5);
        let rgb = sample_crest_gradient(y_svg);
        let row = y * pwi;
        for x in 0..pwi {
            let cov = c_mask[row + x];
            if cov > 0 {
                let a = f32::from(cov) / 255.0;
                color_pm[row + x] = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
            }
        }
    }
    let color_blur = blur_rgba(&color_pm, pwi, phi, c_sig_x, c_sig_y);

    // 2. White additive light layer + rising white ellipses
    let (l_sx, l_sy, l_dx, l_dy, l_bleed_x, l_bleed_y) =
        floor_layer_mapping(&LIGHT_GEOM, l_drift, scale_res, pad as f32);
    let l_path = build_wave_path(&LIGHT_GEOM, angle);
    let l_cmds = parse_svg_path(&l_path);
    let mut l_mask = vec![0u8; p_len];
    let l_xform = Transform::scale(l_sx, l_sy).then(&Transform::translation(l_dx, l_dy));
    Mask::new(l_cmds.as_slice())
        .size(pw, ph)
        .origin(Origin::TopLeft)
        .transform(Some(l_xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut l_mask, None);

    for wv in waves {
        let ex = wv.cx_stage - l_bleed_x;
        let ey = 1401.7 - wv.rise * 330.0 - l_bleed_y;
        let rx = 200.0f32;
        let ry = 260.0f32;
        let x0 = ((ex - rx) * l_sx + l_dx).floor().max(0.0) as usize;
        let x1 = (((ex + rx) * l_sx + l_dx).ceil().max(0.0) as usize).min(pwi);
        let y0 = ((ey - ry) * l_sy + l_dy).floor().max(0.0) as usize;
        let y1 = (((ey + ry) * l_sy + l_dy).ceil().max(0.0) as usize).min(phi);
        for py in y0..y1 {
            let vy = ((py as f32 + 0.5) - l_dy) / l_sy;
            let ny = (vy - ey) / ry;
            let row = py * pwi;
            for px_i in x0..x1 {
                let vx = ((px_i as f32 + 0.5) - l_dx) / l_sx;
                let nx = (vx - ex) / rx;
                let d2 = nx * nx + ny * ny;
                if d2 <= 1.0 {
                    l_mask[row + px_i] = 255;
                }
            }
        }
    }

    let light_f: Vec<f32> = l_mask.iter().map(|&a| f32::from(a) / 255.0).collect();
    let light_blur = blur_scalar(&light_f, pwi, phi, l_sig_x, l_sig_y);

    // 3. Composite over `--ui-gk-bg`
    let bg = if dark {
        [17.0 / 255.0, 17.0 / 255.0, 19.0 / 255.0]
    } else {
        [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0]
    };
    let light_op = if dark { 0.8 * 0.3 } else { 0.8 };
    let rwi = RW as usize;
    let rhi = RH as usize;
    let pad_i = pad as usize;
    let mut bgra = vec![0u8; rwi * rhi * 4];

    let glow_buf = glow.map(|(glow_ms, flash)| rasterize_composer_glow_pm(dark, glow_ms, flash));

    for y in 0..rhi {
        let src_row = (y + pad_i) * pwi + pad_i;
        let dst_row = y * rwi;
        let ay = (y as f32 + 0.5) / scale_res;
        for x in 0..rwi {
            let si = src_row + x;
            let c = color_blur[si];
            let ca = c[3].clamp(0.0, 1.0);
            let inv = 1.0 - ca;
            let mut r = c[0] + bg[0] * inv;
            let mut g = c[1] + bg[1] * inv;
            let mut b = c[2] + bg[2] * inv;

            let la = (light_blur[si] * light_op).clamp(0.0, 1.0);
            r = (r + la).clamp(0.0, 1.0);
            g = (g + la).clamp(0.0, 1.0);
            b = (b + la).clamp(0.0, 1.0);

            if let Some((gw, gh, ref g_pm)) = glow_buf {
                let ax = (x as f32 + 0.5) / scale_res;
                let gx = (ax - GLOW_BOX_LEFT) * (gw as f32 / GLOW_BOX_W) - 0.5;
                let gy = (ay - GLOW_BOX_TOP) * (gh as f32 / GLOW_BOX_H) - 0.5;
                if gx >= 0.0 && gy >= 0.0 && gx < (gw - 1) as f32 && gy < (gh - 1) as f32 {
                    let x0 = gx.floor() as usize;
                    let y0 = gy.floor() as usize;
                    let fx = gx - x0 as f32;
                    let fy = gy - y0 as f32;
                    let p00 = g_pm[y0 * gw + x0];
                    let p10 = g_pm[y0 * gw + x0 + 1];
                    let p01 = g_pm[(y0 + 1) * gw + x0];
                    let p11 = g_pm[(y0 + 1) * gw + x0 + 1];
                    let mut gp = [0.0f32; 4];
                    for ch in 0..4 {
                        let top = p00[ch] + (p10[ch] - p00[ch]) * fx;
                        let bot = p01[ch] + (p11[ch] - p01[ch]) * fx;
                        gp[ch] = top + (bot - top) * fy;
                    }
                    let ga = gp[3].clamp(0.0, 1.0);
                    if ga > 1e-4 {
                        let ginv = 1.0 - ga;
                        r = (gp[0] + r * ginv).clamp(0.0, 1.0);
                        g = (gp[1] + g * ginv).clamp(0.0, 1.0);
                        b = (gp[2] + b * ginv).clamp(0.0, 1.0);
                    }
                }
            }

            let di = (dst_row + x) * 4;
            bgra[di] = (b * 255.0).round() as u8;
            bgra[di + 1] = (g * 255.0).round() as u8;
            bgra[di + 2] = (r * 255.0).round() as u8;
            bgra[di + 3] = 255;
        }
    }

    let img = RgbaImage::from_raw(RW, RH, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

/// Rasterizes the 4 floating composer glow layers into a premultiplied buffer.
fn rasterize_composer_glow_pm(
    dark: bool,
    elapsed_ms: f32,
    flash: f32,
) -> (usize, usize, Vec<[f32; 4]>) {
    const GW: u32 = 340;
    const GH: u32 = 118;
    let wi = GW as usize;
    let hi = GH as usize;
    let n = wi * hi;
    let scale = GW as f32 / GLOW_BOX_W;
    let sy = GH as f32 / GLOW_BOX_H;

    let orange = [1.0f32, 119.0 / 255.0, 0.0];
    let pink = [1.0f32, 0.0, 85.0 / 255.0];
    let red_mid = [1.0f32, 60.0 / 255.0, 45.0 / 255.0];

    let breathe = 0.80 + 0.20 * (0.5 + 0.5 * ((elapsed_ms / MID_GLOW_PERIOD_MS) * TAU).cos());
    let mid_mult = (breathe + 0.35 * flash).clamp(0.0, 1.45);
    let swap = 0.5 - 0.5 * ((elapsed_ms / HARD_GLOW_PERIOD_MS) * TAU).cos();

    let soft_rect = [578.36, 230.0, 1037.79, 152.94];
    let ring_rect = [576.86, 228.5, 1040.79, 155.94];

    // 1. Soft glow (blur 54u)
    let mut soft_raw = vec![[0.0f32; 4]; n];
    for py in 0..hi {
        let ay = GLOW_BOX_TOP + (py as f32 + 0.5) / sy;
        let row = py * wi;
        for px_i in 0..wi {
            let ax = GLOW_BOX_LEFT + (px_i as f32 + 0.5) / scale;
            let d = rounded_rect_sdf(ax, ay, soft_rect, 163.86);
            let cov = (0.5 - d * scale).clamp(0.0, 1.0);
            if cov > 0.0 {
                let u = ((ax - soft_rect[0]) / soft_rect[2]).clamp(0.0, 1.0);
                let rgb = [
                    orange[0] + (pink[0] - orange[0]) * u,
                    orange[1] + (pink[1] - orange[1]) * u,
                    orange[2] + (pink[2] - orange[2]) * u,
                ];
                let a = cov * 0.30 * (1.0 + 0.30 * flash);
                soft_raw[row + px_i] = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
            }
        }
    }
    let mut acc = blur_rgba(&soft_raw, wi, hi, 54.0 * scale, 54.0 * sy);

    // 2. Mid glow (radial centered at 817.25 + 280, 230 + 76.47, blur 22u)
    let mut mid_raw = vec![0.0f32; n];
    for py in 0..hi {
        let ay = GLOW_BOX_TOP + (py as f32 + 0.5) / sy;
        let ny = (ay - 306.47) / 76.47;
        let row = py * wi;
        for px_i in 0..wi {
            let ax = GLOW_BOX_LEFT + (px_i as f32 + 0.5) / scale;
            let nx = (ax - 1097.25) / 280.0;
            let r = nx.hypot(ny);
            if r < 1.0 {
                mid_raw[row + px_i] = (1.0 - r) * 0.75 * mid_mult;
            }
        }
    }
    let mid_blur = blur_scalar(&mid_raw, wi, hi, 22.0 * scale, 22.0 * sy);
    for (dst, &a) in acc.iter_mut().zip(mid_blur.iter()) {
        if a > 1e-4 {
            over_pm(dst, red_mid, a.clamp(0.0, 1.0));
        }
    }

    // 3. Hard glow (#f70 -> #f05 swapping over 6s, blur 9.5u)
    let mut hard_raw = vec![[0.0f32; 4]; n];
    let left_col = [
        orange[0] + (pink[0] - orange[0]) * swap,
        orange[1] + (pink[1] - orange[1]) * swap,
        orange[2] + (pink[2] - orange[2]) * swap,
    ];
    let right_col = [
        pink[0] + (orange[0] - pink[0]) * swap,
        pink[1] + (orange[1] - pink[1]) * swap,
        pink[2] + (orange[2] - pink[2]) * swap,
    ];
    for py in 0..hi {
        let ay = GLOW_BOX_TOP + (py as f32 + 0.5) / sy;
        let row = py * wi;
        for px_i in 0..wi {
            let ax = GLOW_BOX_LEFT + (px_i as f32 + 0.5) / scale;
            let d = rounded_rect_sdf(ax, ay, soft_rect, 163.86);
            let cov = (0.5 - d * scale).clamp(0.0, 1.0);
            if cov > 0.0 {
                let u = ((ax - soft_rect[0]) / soft_rect[2]).clamp(0.0, 1.0);
                let rgb = [
                    left_col[0] + (right_col[0] - left_col[0]) * u,
                    left_col[1] + (right_col[1] - left_col[1]) * u,
                    left_col[2] + (right_col[2] - left_col[2]) * u,
                ];
                let a = (cov * (0.90 + 0.10 * flash)).clamp(0.0, 1.0);
                hard_raw[row + px_i] = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
            }
        }
    }
    let hard_blur = blur_rgba(&hard_raw, wi, hi, 9.5 * scale, 9.5 * sy);
    for (dst, &src) in acc.iter_mut().zip(hard_blur.iter()) {
        over_pm_premul(dst, src);
    }

    // 4. Specular white top/bottom ring (3u border, blur 5.74u, opacity 1.0 light / 0.55 dark)
    let mut ring_raw = vec![0.0f32; n];
    for py in 0..hi {
        let ay = GLOW_BOX_TOP + (py as f32 + 0.5) / sy;
        let row = py * wi;
        for px_i in 0..wi {
            let ax = GLOW_BOX_LEFT + (px_i as f32 + 0.5) / scale;
            let d = rounded_rect_sdf(ax, ay, ring_rect, 77.97);
            let stroke_cov = (1.5 - d.abs()) * scale + 0.5;
            if stroke_cov > 0.0 {
                let fx = ((ax - ring_rect[0]) / ring_rect[2]).clamp(0.0, 1.0);
                let center_fade = (fx * PI).sin().powf(1.4);
                ring_raw[row + px_i] = stroke_cov.clamp(0.0, 1.0) * center_fade;
            }
        }
    }
    let ring_blur = blur_scalar(&ring_raw, wi, hi, 5.74 * scale, 5.74 * sy);
    let ring_op = if dark { 0.55 } else { 1.0 };
    for (dst, &a) in acc.iter_mut().zip(ring_blur.iter()) {
        if a > 1e-4 {
            over_pm(dst, [1.0, 1.0, 1.0], (a * ring_op).clamp(0.0, 1.0));
        }
    }

    (wi, hi, acc)
}

/// Rasterizes the 4 floating composer glow layers into a standalone `340×118` halo image.
#[cfg(test)]
pub(crate) fn rasterize_composer_glow(
    dark: bool,
    elapsed_ms: f32,
    flash: f32,
) -> Option<Arc<RenderImage>> {
    let (wi, hi, acc) = rasterize_composer_glow_pm(dark, elapsed_ms, flash);
    pm_to_render_image(&acc, wi as u32, hi as u32)
}

/// Rasterizes the glowing orange-pink composer orb (`95.59 × 95.59`, radial
/// `#FF7700 (22.1%) -> #FF2A91 (100%)` centered `(47.8, 9.56)` r=`86.03`, plus
/// bright `stdDeviation=21.37` inset white edge glow).
pub(crate) fn orb_image() -> Arc<RenderImage> {
    static ORB: OnceLock<Arc<RenderImage>> = OnceLock::new();
    ORB.get_or_init(|| {
        const SZ: u32 = 128;
        let szi = SZ as usize;
        let s = SZ as f32 / ORB_SIZE;
        let r = ORB_SIZE * 0.5;

        let mut circle_cov = vec![0.0f32; szi * szi];
        let mut outside = vec![0.0f32; szi * szi];
        for y in 0..szi {
            let oy = (y as f32 + 0.5) / s;
            let row = y * szi;
            for x in 0..szi {
                let ox = (x as f32 + 0.5) / s;
                let dist = (ox - r).hypot(oy - r) - r;
                let cov = (0.5 - dist * s).clamp(0.0, 1.0);
                circle_cov[row + x] = cov;
                outside[row + x] = 1.0 - cov;
            }
        }

        let inset_glow = blur_scalar(&outside, szi, szi, 21.37 * s, 21.37 * s);
        let c0 = [1.0f32, 119.0 / 255.0, 0.0]; // #FF7700
        let c1 = [1.0f32, 42.0 / 255.0, 145.0 / 255.0]; // #FF2A91

        let mut pm = vec![[0.0f32; 4]; szi * szi];
        for y in 0..szi {
            let oy = (y as f32 + 0.5) / s;
            let row = y * szi;
            for x in 0..szi {
                let cov = circle_cov[row + x];
                if cov <= 1e-4 {
                    continue;
                }
                let ox = (x as f32 + 0.5) / s;
                let d = (ox - 47.8).hypot(oy - 9.56) / 86.03;
                let t = ((d - 0.221) / (1.0 - 0.221)).clamp(0.0, 1.0);
                let mut col = [
                    c0[0] + (c1[0] - c0[0]) * t,
                    c0[1] + (c1[1] - c0[1]) * t,
                    c0[2] + (c1[2] - c0[2]) * t,
                    1.0,
                ];
                let rim = (inset_glow[row + x] * 1.15).clamp(0.0, 0.92);
                over_pm(&mut col, [1.0, 1.0, 1.0], rim);
                pm[row + x] = [col[0] * cov, col[1] * cov, col[2] * cov, cov];
            }
        }

        pm_to_render_image(&pm, SZ, SZ).expect("valid orb image")
    })
    .clone()
}

/* ---------- Live state, demo autoplay & key handling ---------- */

#[derive(Clone, Copy)]
struct LiveWave {
    started: Instant,
    cx_stage: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FloorCacheKey {
    dark: bool,
    ms_bucket: u32,
    glow_bucket: u32,
    flash_bucket: u8,
    wave_hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DemoPhase {
    InitialWait,
    Typing { prompt_idx: usize, char_idx: usize },
    HoldBeforeEnter { prompt_idx: usize },
    PostEnter { prompt_idx: usize },
    BetweenPrompts { next_prompt: usize },
}

struct GlowKeyboardState {
    started: Instant,
    focus: FocusHandle,
    root_width: Cell<Pixels>,
    value: String,
    caps_lock: bool,
    user_taken_over: bool,
    demo_phase: DemoPhase,
    demo_next_at: Instant,
    pressed_until: HashMap<usize, Instant>,
    waves: Vec<LiveWave>,
    wave_seq: u32,
    last_flash: Option<Instant>,
    last_floor: Option<(FloorCacheKey, Arc<RenderImage>)>,
}

impl GlowKeyboardState {
    fn spawn_wave_for_key(&mut self, key_idx: usize, now: Instant) {
        let norm_x = KEYS[key_idx].norm_x();
        self.wave_seq = self.wave_seq.wrapping_add(1);
        let jitter = (((self.wave_seq.wrapping_mul(73) % 100) as f32 / 100.0) - 0.5) * 90.0;
        let cx_stage = 120.0 + norm_x * 1960.0 + jitter;
        self.waves.push(LiveWave {
            started: now,
            cx_stage,
        });
        if self.waves.len() > MAX_WAVES {
            let overflow = self.waves.len() - MAX_WAVES;
            self.waves.drain(0..overflow);
        }
        self.last_flash = Some(now);
    }

    fn press_key_visual(&mut self, key_idx: usize, hold_ms: f32, now: Instant) {
        let until = now + Duration::from_millis(hold_ms as u64);
        self.pressed_until.insert(key_idx, until);
        self.spawn_wave_for_key(key_idx, now);
    }

    fn take_over_from_demo(&mut self) {
        if !self.user_taken_over {
            self.user_taken_over = true;
            self.value.clear();
            self.pressed_until.clear();
        }
    }

    fn prune(&mut self, now: Instant) {
        self.pressed_until.retain(|_, until| *until > now);
        self.waves.retain(|w| {
            now.saturating_duration_since(w.started).as_secs_f32() * 1000.0 < WAVE_TOTAL_MS
        });
        if let Some(f) = self.last_flash
            && now.saturating_duration_since(f).as_secs_f32() * 1000.0 >= FLASH_DURATION_MS
        {
            self.last_flash = None;
        }
    }

    fn step_demo(&mut self, prompts: &[SharedString], now: Instant) {
        if self.user_taken_over || prompts.is_empty() || now < self.demo_next_at {
            return;
        }
        match self.demo_phase {
            DemoPhase::InitialWait => {
                self.demo_phase = DemoPhase::Typing {
                    prompt_idx: 0,
                    char_idx: 0,
                };
                self.demo_next_at = now;
            }
            DemoPhase::Typing {
                prompt_idx,
                char_idx,
            } => {
                let prompt = &prompts[prompt_idx % prompts.len()];
                let chars: Vec<char> = prompt.chars().collect();
                if let Some(&ch) = chars.get(char_idx) {
                    self.value.push(ch);
                    let mapped = keys_for_char(ch);
                    if let Some(&primary) = mapped.last() {
                        self.press_key_visual(primary, DEMO_KEY_HOLD_MS, now);
                    }
                    for &k_idx in &mapped {
                        self.pressed_until
                            .insert(k_idx, now + Duration::from_millis(DEMO_KEY_HOLD_MS as u64));
                    }
                    let delay_ms = if ch == ' ' { 110 } else { 78 };
                    self.demo_phase = DemoPhase::Typing {
                        prompt_idx,
                        char_idx: char_idx + 1,
                    };
                    self.demo_next_at = now + Duration::from_millis(delay_ms);
                } else {
                    self.demo_phase = DemoPhase::HoldBeforeEnter { prompt_idx };
                    self.demo_next_at = now + Duration::from_millis(1300);
                }
            }
            DemoPhase::HoldBeforeEnter { prompt_idx } => {
                if let Some(enter_idx) = find_key_index("Enter") {
                    self.press_key_visual(enter_idx, 140.0, now);
                }
                self.demo_phase = DemoPhase::PostEnter { prompt_idx };
                self.demo_next_at = now + Duration::from_millis(500);
            }
            DemoPhase::PostEnter { prompt_idx } => {
                self.value.clear();
                self.demo_phase = DemoPhase::BetweenPrompts {
                    next_prompt: (prompt_idx + 1) % prompts.len(),
                };
                self.demo_next_at = now + Duration::from_millis(600);
            }
            DemoPhase::BetweenPrompts { next_prompt } => {
                self.demo_phase = DemoPhase::Typing {
                    prompt_idx: next_prompt,
                    char_idx: 0,
                };
                self.demo_next_at = now;
            }
        }
    }

    fn apply_virtual_key(&mut self, key_idx: usize, now: Instant) -> Option<String> {
        self.take_over_from_demo();
        self.press_key_visual(key_idx, KEY_PRESS_HOLD_MS, now);
        let key = KEYS[key_idx];
        match key.id {
            "Backspace" => {
                self.value.pop();
                None
            }
            "Escape" => {
                self.value.clear();
                None
            }
            "CapsLock" => {
                self.caps_lock = !self.caps_lock;
                None
            }
            "Space" => {
                self.value.push(' ');
                None
            }
            "Enter" => {
                let submitted = self.value.trim().to_owned();
                self.value.clear();
                (!submitted.is_empty()).then_some(submitted)
            }
            _ => {
                if key.kind == KeyKind::Normal
                    && let Some(ch) = key.label.chars().next()
                {
                    if self.caps_lock {
                        for uc in ch.to_uppercase() {
                            self.value.push(uc);
                        }
                    } else {
                        self.value.push(ch);
                    }
                }
                None
            }
        }
    }

    fn apply_physical_keydown(&mut self, ev: &KeyDownEvent, now: Instant) -> Option<String> {
        if ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform {
            return None;
        }
        let key_name = ev.keystroke.key.as_str();
        match key_name {
            "enter" => {
                self.take_over_from_demo();
                if let Some(i) = find_key_index("Enter") {
                    self.press_key_visual(i, KEY_PRESS_HOLD_MS, now);
                }
                let submitted = self.value.trim().to_owned();
                self.value.clear();
                (!submitted.is_empty()).then_some(submitted)
            }
            "backspace" => {
                self.take_over_from_demo();
                if let Some(i) = find_key_index("Backspace") {
                    self.press_key_visual(i, KEY_PRESS_HOLD_MS, now);
                }
                self.value.pop();
                None
            }
            "escape" => {
                self.take_over_from_demo();
                if let Some(i) = find_key_index("Escape") {
                    self.press_key_visual(i, KEY_PRESS_HOLD_MS, now);
                }
                self.value.clear();
                None
            }
            "space" => {
                self.take_over_from_demo();
                if let Some(i) = find_key_index("Space") {
                    self.press_key_visual(i, KEY_PRESS_HOLD_MS, now);
                }
                self.value.push(' ');
                None
            }
            "tab" | "left" | "up" | "down" | "right" => {
                let mapped_id = match key_name {
                    "tab" => "Tab",
                    "left" => "ArrowLeft",
                    "up" => "ArrowUp",
                    "down" => "ArrowDown",
                    "right" => "ArrowRight",
                    _ => unreachable!(),
                };
                self.take_over_from_demo();
                if let Some(i) = find_key_index(mapped_id) {
                    self.press_key_visual(i, KEY_PRESS_HOLD_MS, now);
                }
                None
            }
            _ => {
                if let Some(fk) = find_key_index(key_name)
                    && KEYS[fk].kind == KeyKind::FKey
                {
                    self.take_over_from_demo();
                    self.press_key_visual(fk, KEY_PRESS_HOLD_MS, now);
                    return None;
                }
                let raw = ev.keystroke.key_char.as_deref().unwrap_or(key_name);
                let mut chars = raw.chars();
                let ch = chars.next()?;
                if chars.next().is_some() || ch.is_control() {
                    return None;
                }
                let out_ch = if ev.keystroke.modifiers.shift && ev.keystroke.key_char.is_none() {
                    ch.to_ascii_uppercase()
                } else {
                    ch
                };
                self.take_over_from_demo();
                self.value.push(out_ch);
                let mapped = keys_for_char(out_ch);
                if let Some(&primary) = mapped.last() {
                    self.press_key_visual(primary, KEY_PRESS_HOLD_MS, now);
                }
                for &idx in &mapped {
                    self.pressed_until
                        .insert(idx, now + Duration::from_millis(KEY_PRESS_HOLD_MS as u64));
                }
                if ev.keystroke.modifiers.shift
                    && let Some(s) = find_key_index("ShiftLeft")
                {
                    self.pressed_until
                        .insert(s, now + Duration::from_millis(KEY_PRESS_HOLD_MS as u64));
                }
                None
            }
        }
    }
}

#[cfg(test)]
#[derive(Clone, Debug, Default)]
pub(super) struct TestProbe {
    pub value: String,
    pub active_keys: usize,
    pub wave_count: usize,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_PROBE: std::cell::RefCell<TestProbe> =
        std::cell::RefCell::new(TestProbe::default());
}

fn hash_waves(waves: &[ActiveWaveSample]) -> u64 {
    let mut h = DefaultHasher::new();
    waves.len().hash(&mut h);
    for w in waves {
        (w.cx_stage.round() as i32).hash(&mut h);
        ((w.rise * 40.0).round() as i32).hash(&mut h);
    }
    h.finish()
}

impl RenderOnce for GlowKeyboard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let look = Look::resolve(&theme);
        let reduce_motion = self.reduced_motion || cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let now = Instant::now();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                let start = Instant::now();
                GlowKeyboardState {
                    started: start,
                    focus: cx.focus_handle().tab_stop(true),
                    root_width: Cell::new(px(0.)),
                    value: String::new(),
                    caps_lock: false,
                    user_taken_over: false,
                    demo_phase: DemoPhase::InitialWait,
                    demo_next_at: start + Duration::from_millis(DEMO_START_MS as u64),
                    pressed_until: HashMap::new(),
                    waves: Vec::new(),
                    wave_seq: 0,
                    last_flash: None,
                    last_floor: None,
                }
            });

        let prompts_ref = &self.prompts;
        let (focus_handle, root_w, elapsed_ms, live_value, live_pressed, live_waves, live_flash) =
            state.update(cx, |s, _| {
                s.prune(now);
                if frozen.is_none() && !reduce_motion {
                    s.step_demo(prompts_ref, now);
                }
                let elapsed_ms = if let Some(at) = frozen {
                    at.as_secs_f32() * 1000.0
                } else if reduce_motion {
                    0.0
                } else {
                    now.saturating_duration_since(s.started).as_secs_f32() * 1000.0
                };
                let pressed: Vec<usize> = s.pressed_until.keys().copied().collect();
                let waves: Vec<ActiveWaveSample> = s
                    .waves
                    .iter()
                    .filter_map(|w| {
                        let dt = now.saturating_duration_since(w.started).as_secs_f32() * 1000.0;
                        wave_rise(dt).map(|rise| ActiveWaveSample {
                            cx_stage: w.cx_stage,
                            rise,
                        })
                    })
                    .collect();
                let flash = s
                    .last_flash
                    .map(|f| {
                        let dt = now.saturating_duration_since(f).as_secs_f32() * 1000.0;
                        (1.0 - dt / FLASH_DURATION_MS).clamp(0.0, 1.0)
                    })
                    .unwrap_or(0.0);
                (
                    s.focus.clone(),
                    s.root_width.get().as_f32(),
                    elapsed_ms,
                    s.value.clone(),
                    pressed,
                    waves,
                    flash,
                )
            });

        let has_live_fx = !live_pressed.is_empty() || !live_waves.is_empty() || live_flash > 0.0;
        if (frozen.is_none() && !reduce_motion) || has_live_fx {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        // Resolve pinned vs live text, active keys, waves, and flash
        let display_value = pin
            .as_ref()
            .and_then(|p| p.value.as_ref().map(|v| v.to_string()))
            .unwrap_or(live_value);

        let mut active_keys = [false; KEYS.len()];
        let mut wave_samples = live_waves;
        let mut flash = live_flash;

        if let Some(p) = &pin
            && !p.active_keys.is_empty()
        {
            for name in &p.active_keys {
                if let Some(idx) = find_key_index(name.as_ref()) {
                    active_keys[idx] = true;
                    wave_samples.push(ActiveWaveSample {
                        cx_stage: 120.0 + KEYS[idx].norm_x() * 1960.0,
                        rise: 1.0,
                    });
                }
            }
            flash = flash.max(0.65);
        } else {
            for idx in live_pressed {
                if idx < active_keys.len() {
                    active_keys[idx] = true;
                }
            }
        }

        #[cfg(test)]
        LAST_PROBE.with(|slot| {
            *slot.borrow_mut() = TestProbe {
                value: display_value.clone(),
                active_keys: active_keys.iter().filter(|&&on| on).count(),
                wave_count: wave_samples.len(),
            };
        });

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if root_w > 1.0 {
            root_w
        } else {
            DEFAULT_WIDTH
        };
        let u = disp_w / STAGE_W;
        let disp_h = disp_w * ASPECT_H_OVER_W;

        // 1. Floor + Composer glow composited into a single full-bleed RenderImage (cached)
        let floor_ms = elapsed_ms.rem_euclid(FLOOR_CYCLE_MS);
        let floor_bucket = if frozen.is_some() || reduce_motion {
            floor_ms.round() as u32
        } else {
            ((floor_ms / 33.0).floor() as u32) * 33
        };
        let glow_ms = elapsed_ms.rem_euclid(12_000.0);
        let glow_bucket = if frozen.is_some() || reduce_motion {
            glow_ms.round() as u32
        } else {
            ((glow_ms / 50.0).floor() as u32) * 50
        };
        let floor_key = FloorCacheKey {
            dark,
            ms_bucket: floor_bucket,
            glow_bucket,
            flash_bucket: (flash * 20.0).round() as u8,
            wave_hash: hash_waves(&wave_samples),
        };
        let (floor_img, stale_floor) = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.last_floor
                && k == floor_key
            {
                return (Some(im.clone()), None);
            }
            let built = rasterize_floor_with_glow(
                dark,
                floor_bucket as f32,
                &wave_samples,
                Some((glow_bucket as f32, flash)),
            );
            let old = if let Some(ref im) = built {
                s.last_floor
                    .replace((floor_key, im.clone()))
                    .map(|(_, prev)| prev)
            } else {
                None
            };
            (built, old)
        });
        if let Some(old) = stale_floor {
            let _ = window.drop_image(old);
        }

        // 3. Floating glass AI chat composer pill
        let caret_on = if reduce_motion {
            true
        } else {
            (elapsed_ms.rem_euclid(CARET_BLINK_MS)) < (CARET_BLINK_MS * 0.5)
        };
        let st_comp_click = state.clone();
        let fh_comp = focus_handle.clone();
        let orb = orb_image();

        let text_area: AnyElement = if display_value.is_empty() {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .overflow_hidden()
                .child(
                    div()
                        .flex_none()
                        .w(px((CARET_W * u).max(1.0)))
                        .h(px(CARET_H * u))
                        .rounded_full()
                        .bg(if caret_on {
                            look.caret
                        } else {
                            Hsla::transparent_black()
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .ml(px(3.0 * u))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(INPUT_FS * u))
                        .line_height(px(CARET_H * u))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(look.placeholder)
                        .child(self.placeholder.clone()),
                )
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .overflow_hidden()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(INPUT_FS * u))
                        .line_height(px(CARET_H * u))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(look.text)
                        .child(display_value),
                )
                .into_any_element()
        };

        let composer_el = div()
            .id(ElementId::from((self.id.clone(), "composer")))
            .role(Role::TextInput)
            .aria_label(self.placeholder.clone())
            .absolute()
            .left(px(COMPOSER_LEFT * u))
            .top(px(COMPOSER_TOP * u))
            .w(px(COMPOSER_W * u))
            .h(px(COMPOSER_H * u))
            .p(px(COMPOSER_PAD * u))
            .rounded_full()
            .bg(look.composer_bg)
            .border(px((COMPOSER_BORDER * u).max(1.0)))
            .border_color(look.composer_border)
            .flex()
            .items_center()
            .gap(px(COMPOSER_GAP * u))
            .cursor(CursorStyle::IBeam)
            .on_click(move |_, window, cx| {
                fh_comp.focus(window, cx);
                st_comp_click.update(cx, |s, cx| {
                    s.take_over_from_demo();
                    cx.notify();
                });
            })
            .child(
                img(orb)
                    .flex_none()
                    .w(px(ORB_SIZE * u))
                    .h(px(ORB_SIZE * u))
                    .object_fit(ObjectFit::Contain),
            )
            .child(text_area)
            .test_support();

        // 4. Glass ISO-DE QWERTZ Keyboard chassis + 79 interactive keycaps
        let board_shadow = css_shadow(22.0 * u, 48.0 * u, 0.0, look.board_shadow);
        let board_radius = px(BOARD_RADIUS * u);
        let board_border_w = px((BOARD_BORDER * u).max(0.75));
        let board_bg = look.board_bg;
        let board_border = look.board_border;
        let board_inner = look.board_inner;

        let board_surface = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                paint_box(
                    bounds,
                    board_radius,
                    board_border_w,
                    PaintFill::Solid(board_bg),
                    board_border,
                    std::slice::from_ref(&board_shadow),
                    Scale {
                        center: bounds.center(),
                        factor: 1.0,
                    },
                    true,
                    window,
                );
                let inner = bounds.dilate(-board_border_w);
                window.paint_quad(quad(
                    inner,
                    Corners::all((board_radius - board_border_w).max(px(0.))),
                    Hsla::transparent_black(),
                    Edges {
                        top: px((1.5 * u).max(0.75)),
                        right: px(0.),
                        bottom: px(0.),
                        left: px(0.),
                    },
                    board_inner,
                    BorderStyle::Solid,
                ));
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let on_submit = self.on_submit;
        let mut key_els: Vec<AnyElement> = Vec::with_capacity(KEYS.len());

        for (idx, key) in KEYS.iter().enumerate() {
            let is_down = active_keys[idx];
            let k_scale = if is_down { KEY_DOWN_SCALE } else { 1.0 };
            let kw = key.w * k_scale * u;
            let kh = key.h * k_scale * u;
            let kx = (key.x + (key.w - key.w * k_scale) * 0.5) * u;
            let ky =
                (key.y + (key.h - key.h * k_scale) * 0.5 + if is_down { KEY_DOWN_DY } else { 0.0 })
                    * u;
            let kr = px(key.radius() * k_scale * u);
            let fs = px(key.font_size() * k_scale * u);

            let bg = if is_down {
                look.key_down_bg
            } else {
                look.key_bg
            };
            let border = if is_down {
                look.key_down_border
            } else {
                look.key_border
            };
            let fg = if is_down {
                look.key_down_text
            } else {
                look.key_text
            };

            let st_key = state.clone();
            let fh_key = focus_handle.clone();
            let submit_cb = on_submit.clone();

            let mut cap = div()
                .id(ElementId::from((self.id.clone(), format!("key-{idx}"))))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Key {}", key.id)))
                .absolute()
                .left(px(kx))
                .top(px(ky))
                .w(px(kw))
                .h(px(kh))
                .rounded(kr)
                .bg(bg)
                .border_1()
                .border_color(border)
                .when(!is_down, |d| {
                    d.shadow(vec![BoxShadow {
                        color: look.key_shadow,
                        offset: point(px(0.), px((1.5 * u).max(0.75))),
                        blur_radius: px(0.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                })
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_click(move |_, window, cx| {
                    fh_key.focus(window, cx);
                    let submitted = st_key.update(cx, |s, cx| {
                        let out = s.apply_virtual_key(idx, Instant::now());
                        cx.notify();
                        out
                    });
                    if let Some(text) = submitted
                        && let Some(cb) = &submit_cb
                    {
                        cb(&text, window, cx);
                    }
                });

            if key.kind == KeyKind::TouchId {
                cap = cap.child(
                    div()
                        .w(px(TOUCHID_DIAM * k_scale * u))
                        .h(px(TOUCHID_DIAM * k_scale * u))
                        .rounded_full()
                        .border(px((TOUCHID_BORDER * k_scale * u).max(1.0)))
                        .border_color(look.touchid),
                );
            } else if !key.label.is_empty() {
                cap = cap.child(
                    div()
                        .whitespace_nowrap()
                        .text_size(fs)
                        .line_height(fs)
                        .font_weight(FontWeight::NORMAL)
                        .text_color(fg)
                        .child(key.label),
                );
            }

            key_els.push(cap.test_support().into_any_element());
        }

        let board_el = div()
            .absolute()
            .left(px(BOARD_LEFT * u))
            .top(px(BOARD_TOP * u))
            .w(px(BOARD_W * u))
            .h(px(BOARD_H * u))
            .child(board_surface)
            .children(key_els);

        // 5. Root 11:6 stage with keyboard input listener & width probe
        let st_measure = state.clone();
        let st_notify = state.clone();
        let st_keydown = state.clone();
        let submit_kd = on_submit;
        let explicit_w = self.width;

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Region)
            .aria_label(self.label)
            .relative()
            .when_some(explicit_w, |d, w| d.w(w))
            .when(explicit_w.is_none(), |d| d.w_full())
            .h(px(disp_h))
            .overflow_hidden()
            .bg(look.bg)
            .font_family(theme.font_family)
            .track_focus(&focus_handle)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let submitted = st_keydown.update(cx, |s, cx| {
                    let out = s.apply_physical_keydown(ev, Instant::now());
                    cx.notify();
                    out
                });
                if let Some(text) = submitted
                    && let Some(cb) = &submit_kd
                {
                    cb(&text, window, cx);
                }
            })
            .when(explicit_w.is_none(), |d| {
                d.child(
                    canvas(
                        move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                            let w = bounds.size.width;
                            let s = st_measure.read(cx);
                            if w > px(1.) && (s.root_width.get() - w).abs() > px(1.) {
                                s.root_width.set(w);
                                let st = st_notify.clone();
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
                )
            });

        if let Some(im) = floor_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        root.child(composer_el).child(board_el).test_support()
    }
}

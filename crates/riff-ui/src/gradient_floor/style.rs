use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

use gpui_kit::base::Easing;
use gpui_kit::{Hsla, RenderImage};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::hex;

pub(crate) const DEFAULT_SPEED_SECS: f32 = 3.0;
pub(crate) const DRIFT_PERIOD_MS: f32 = 2500.0;
pub(crate) const DEFAULT_COLOR_HEX: [u32; 3] = [0xFF7700, 0xFF0055, 0x0073FF];

pub(crate) fn default_colors() -> [Hsla; 3] {
    [
        hex(DEFAULT_COLOR_HEX[0]),
        hex(DEFAULT_COLOR_HEX[1]),
        hex(DEFAULT_COLOR_HEX[2]),
    ]
}

pub(crate) fn bg_rgb(dark: bool) -> [f32; 3] {
    if dark {
        [17.0 / 255.0, 17.0 / 255.0, 19.0 / 255.0]
    } else {
        [250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0]
    }
}

pub(crate) fn bg_hsla(dark: bool) -> Hsla {
    if dark { hex(0x111113) } else { hex(0xfafafa) }
}

pub(crate) struct WaveGeom {
    pub v1: (f32, f32),
    pub c: (f32, f32),
    pub l: (f32, f32),
    pub bottom: f32,
    pub r: (f32, f32),
    pub v4: (f32, f32),
    pub v3: (f32, f32),
    pub m2: (f32, f32),
    pub m1: (f32, f32),
    pub v2: (f32, f32),
    pub k: f32,
    pub box_left_u: f32,
    pub box_bottom_u: f32,
    pub box_w_u: f32,
    pub box_h_u: f32,
    pub vb_w: f32,
    pub vb_h: f32,
    pub blur_u: f32,
}

pub(crate) const COLOR_GEOM: WaveGeom = WaveGeom {
    v1: (926.8, 565.8),
    c: (302.1, 297.3),
    l: (291.3, 291.3),
    bottom: 1222.8,
    r: (3155.8, 361.3),
    v4: (2493.8, 565.8),
    v3: (2189.3, 565.8),
    m2: (1898.8, 428.8),
    m1: (1510.8, 428.8),
    v2: (1230.8, 565.8),
    k: 1.0,
    box_left_u: -290.0,
    box_bottom_u: -484.5,
    box_w_u: 2864.5,
    box_h_u: 931.5,
    vb_w: 3447.1,
    vb_h: 1514.1,
    blur_u: 145.65,
};

pub(crate) const LIGHT_GEOM: WaveGeom = WaveGeom {
    v1: (781.039, 476.815),
    c: (254.588, 250.543),
    l: (245.486, 245.486),
    bottom: 1030.49,
    r: (2659.48, 304.477),
    v4: (2101.59, 476.815),
    v3: (1844.98, 476.815),
    m2: (1600.17, 361.361),
    m1: (1273.19, 361.361),
    v2: (1037.23, 476.815),
    k: 0.8427,
    box_left_u: -65.0,
    box_bottom_u: -507.0,
    box_w_u: 2414.0,
    box_h_u: 785.0,
    vb_w: 2904.96,
    vb_h: 1275.97,
    blur_u: 122.74,
};

#[derive(Clone, Copy)]
struct DriftKey {
    t: f32,
    tx_u: f32,
    ty_u: f32,
    sx: f32,
    sy: f32,
}

const COLOR_DRIFT: [DriftKey; 4] = [
    DriftKey {
        t: 0.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
    DriftKey {
        t: 0.33,
        tx_u: -120.0,
        ty_u: -20.0,
        sx: 1.05,
        sy: 1.08,
    },
    DriftKey {
        t: 0.66,
        tx_u: 100.0,
        ty_u: 12.0,
        sx: 0.98,
        sy: 0.96,
    },
    DriftKey {
        t: 1.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
];

const LIGHT_DRIFT: [DriftKey; 4] = [
    DriftKey {
        t: 0.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
    DriftKey {
        t: 0.33,
        tx_u: -100.0,
        ty_u: -10.0,
        sx: 1.03,
        sy: 1.00,
    },
    DriftKey {
        t: 0.66,
        tx_u: 85.0,
        ty_u: 10.0,
        sx: 0.98,
        sy: 0.94,
    },
    DriftKey {
        t: 1.00,
        tx_u: 0.0,
        ty_u: 0.0,
        sx: 1.00,
        sy: 1.00,
    },
];

/// Evaluates the 2.5s `ease-in-out` drift transform `(tx_px, ty_px, sx, sy)`.
pub(crate) fn sample_drift(elapsed_ms: f32, u: f32, is_light: bool) -> (f32, f32, f32, f32) {
    let phase = (elapsed_ms / DRIFT_PERIOD_MS).rem_euclid(1.0);
    let keys = if is_light { &LIGHT_DRIFT } else { &COLOR_DRIFT };
    for pair in keys.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if phase <= b.t || b.t >= 1.0 {
            let span = (b.t - a.t).max(1e-5);
            let local = ((phase - a.t) / span).clamp(0.0, 1.0);
            let e = Easing::EaseInOut.sample(local);
            let tx = (a.tx_u + (b.tx_u - a.tx_u) * e) * u;
            let ty = (a.ty_u + (b.ty_u - a.ty_u) * e) * u;
            let sx = a.sx + (b.sx - a.sx) * e;
            let sy = a.sy + (b.sy - a.sy) * e;
            return (tx, ty, sx, sy);
        }
    }
    (0.0, 0.0, 1.0, 1.0)
}

/// Computes the SVG path morph angle `t` in radians (`0` when `speed_secs <= 0`).
pub(crate) fn morph_angle(elapsed_ms: f32, speed_secs: f32) -> f32 {
    if !speed_secs.is_finite() || speed_secs <= 0.0 {
        0.0
    } else {
        (elapsed_ms / (speed_secs * 1000.0)) * TAU
    }
}

/// Builds the animated wave SVG path `d` matching upstream `c(geom, phase)`.
pub(crate) fn build_wave_path(geom: &WaveGeom, angle: f32) -> String {
    let k = geom.k;
    let dl = 110.0 * angle.sin() * k;
    let dm = -110.0 * (angle + 0.5).sin() * k;
    let dr = 110.0 * (angle + 1.0).sin() * k;
    let dv_l = 80.0 * (angle + FRAC_PI_2 + 0.25).sin() * k;
    let dv_r = 80.0 * (angle - FRAC_PI_2 + 0.75).sin() * k;

    format!(
        "M {v1x:.3} {v1y:.3} C {v1x:.3} {v1y:.3} {cx:.3} {cy:.3} {lx:.3} {ly:.3} \
         V {bot:.3} H {rx:.3} V {ry:.3} L {v4x:.3} {v4y:.3} H {v3x:.3} V {v3y:.3} \
         L {m2x:.3} {m2y:.3} H {m1x:.3} V {m1y:.3} L {v2x:.3} {v2y:.3} H {v1x:.3} V {v1y:.3} Z",
        v1x = geom.v1.0,
        v1y = geom.v1.1 + dv_l,
        cx = geom.c.0,
        cy = geom.c.1 + dl,
        lx = geom.l.0,
        ly = geom.l.1 + dl,
        bot = geom.bottom,
        rx = geom.r.0,
        ry = geom.r.1 + dr,
        v4x = geom.v4.0,
        v4y = geom.v4.1 + dv_r,
        v3x = geom.v3.0,
        v3y = geom.v3.1 + dv_r,
        m2x = geom.m2.0,
        m2y = geom.m2.1 + dm,
        m1x = geom.m1.0,
        m1y = geom.m1.1 + dm,
        v2x = geom.v2.0,
        v2y = geom.v2.1 + dv_l,
    )
}

fn hsla_to_rgb(c: Hsla) -> [f32; 3] {
    let r = c.to_rgb();
    [r.r, r.g, r.b]
}

fn sample_crest_gradient(y_svg: f32, colors: &[[f32; 3]; 3]) -> [f32; 3] {
    let t = ((y_svg - 423.3) / (894.3 - 423.3)).clamp(0.0, 1.0);
    const S1: f32 = 0.302885;
    const S2: f32 = 0.673077;
    if t <= S1 {
        let f = (t / S1).clamp(0.0, 1.0);
        [
            colors[0][0] + (colors[1][0] - colors[0][0]) * f,
            colors[0][1] + (colors[1][1] - colors[0][1]) * f,
            colors[0][2] + (colors[1][2] - colors[0][2]) * f,
        ]
    } else if t <= S2 {
        let f = ((t - S1) / (S2 - S1)).clamp(0.0, 1.0);
        [
            colors[1][0] + (colors[2][0] - colors[1][0]) * f,
            colors[1][1] + (colors[2][1] - colors[1][1]) * f,
            colors[1][2] + (colors[2][2] - colors[1][2]) * f,
        ]
    } else {
        colors[2]
    }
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

fn blur_rgba_separable(
    src: &[[f32; 4]],
    w: usize,
    h: usize,
    sigma_x: f32,
    sigma_y: f32,
) -> Vec<[f32; 4]> {
    let (rad_x, kx) = gaussian_kernel(sigma_x);
    let (rad_y, ky) = gaussian_kernel(sigma_y);

    let mut horiz = vec![[0.0f32; 4]; w * h];
    if rad_x == 0 {
        horiz.copy_from_slice(src);
    } else {
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                let k_start = rad_x.saturating_sub(x);
                let k_end = kx.len().min(rad_x + w - x);
                for (ki, &kw) in kx.iter().enumerate().take(k_end).skip(k_start) {
                    let p = src[row + x + ki - rad_x];
                    acc[0] += p[0] * kw;
                    acc[1] += p[1] * kw;
                    acc[2] += p[2] * kw;
                    acc[3] += p[3] * kw;
                }
                horiz[row + x] = acc;
            }
        }
    }

    if rad_y == 0 {
        return horiz;
    }
    let mut out = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        let k_start = rad_y.saturating_sub(y);
        let k_end = ky.len().min(rad_y + h - y);
        let row = y * w;
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (ki, &kw) in ky.iter().enumerate().take(k_end).skip(k_start) {
                let p = horiz[(y + ki - rad_y) * w + x];
                acc[0] += p[0] * kw;
                acc[1] += p[1] * kw;
                acc[2] += p[2] * kw;
                acc[3] += p[3] * kw;
            }
            out[row + x] = acc;
        }
    }
    out
}

fn blur_scalar_separable(src: &[f32], w: usize, h: usize, sigma_x: f32, sigma_y: f32) -> Vec<f32> {
    let (rad_x, kx) = gaussian_kernel(sigma_x);
    let (rad_y, ky) = gaussian_kernel(sigma_y);

    let mut horiz = vec![0.0f32; w * h];
    if rad_x == 0 {
        horiz.copy_from_slice(src);
    } else {
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let mut acc = 0.0f32;
                let k_start = rad_x.saturating_sub(x);
                let k_end = kx.len().min(rad_x + w - x);
                for (ki, &kw) in kx.iter().enumerate().take(k_end).skip(k_start) {
                    acc += src[row + x + ki - rad_x] * kw;
                }
                horiz[row + x] = acc;
            }
        }
    }

    if rad_y == 0 {
        return horiz;
    }
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let k_start = rad_y.saturating_sub(y);
        let k_end = ky.len().min(rad_y + h - y);
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kw) in ky.iter().enumerate().take(k_end).skip(k_start) {
                acc += horiz[(y + ki - rad_y) * w + x] * kw;
            }
            out[row + x] = acc;
        }
    }
    out
}

fn layer_mapping(
    geom: &WaveGeom,
    w_css: f32,
    h_css: f32,
    drift: (f32, f32, f32, f32),
    scale_res: f32,
    pad: f32,
) -> (f32, f32, f32, f32) {
    let u = w_css / 2200.0;
    let (tx, ty, sx, sy) = drift;
    let box_left = geom.box_left_u * u;
    let box_top = h_css - geom.box_bottom_u * u - geom.box_h_u * u;
    let bleed_x = box_left - 0.1017 * geom.box_w_u * u;
    let bleed_w = geom.box_w_u * u * 1.2034;
    let bleed_y = box_top - 0.3127 * geom.box_h_u * u;
    let bleed_h = geom.box_h_u * u * 1.6254;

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
    (map_sx, map_sy, map_dx, map_dy)
}

/// Inputs for rasterizing one [`GradientFloor`] frame.
pub(crate) struct FloorRenderSpec {
    pub w_css: f32,
    pub h_css: f32,
    pub dark: bool,
    pub colors: [Hsla; 3],
    pub morph_rad: f32,
    pub drift_ms: f32,
}

/// Rasterizes both blurred wave layers (color `source-over` + white `plus-lighter`)
/// onto `--ui-gf-bg` at ~1/4 resolution, returning `(rw, rh, bgra_bytes)`.
pub(crate) fn rasterize_floor_bgra(spec: &FloorRenderSpec) -> (u32, u32, Vec<u8>) {
    let w_css = spec.w_css.max(16.0);
    let h_css = spec.h_css.max(16.0);
    let u = w_css / 2200.0;

    // ~25% internal resolution (matching upstream's 25% SVG scaled 4x),
    // clamped cleanly to 120..240px wide so every size stays crisp and <1ms.
    let target_w = (w_css * 0.25).clamp(120.0, 240.0);
    let scale_res = target_w / w_css;
    let rw = target_w.round().max(16.0) as u32;
    let rh = (h_css * scale_res).round().max(16.0) as u32;

    let c_drift = sample_drift(spec.drift_ms, u, false);
    let l_drift = sample_drift(spec.drift_ms, u, true);

    let c_sig_x = COLOR_GEOM.blur_u * u * c_drift.2 * scale_res;
    let c_sig_y = COLOR_GEOM.blur_u * u * c_drift.3 * scale_res;
    let l_sig_x = LIGHT_GEOM.blur_u * u * l_drift.2 * scale_res;
    let l_sig_y = LIGHT_GEOM.blur_u * u * l_drift.3 * scale_res;

    let max_sig = c_sig_x.max(c_sig_y).max(l_sig_x).max(l_sig_y);
    let pad = (max_sig * 3.0).ceil() as u32 + 2;
    let pw = rw + pad * 2;
    let ph = rh + pad * 2;
    let p_len = (pw as usize) * (ph as usize);

    // 1. Rasterize and blur color wave layer
    let (c_sx, c_sy, c_dx, c_dy) =
        layer_mapping(&COLOR_GEOM, w_css, h_css, c_drift, scale_res, pad as f32);
    let color_path = build_wave_path(&COLOR_GEOM, spec.morph_rad);
    let mut color_mask = vec![0u8; p_len];
    let c_xform = Transform::scale(c_sx, c_sy).then(&Transform::translation(c_dx, c_dy));
    Mask::new(color_path.as_str())
        .size(pw, ph)
        .origin(Origin::TopLeft)
        .transform(Some(c_xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut color_mask, None);

    let palette = [
        hsla_to_rgb(spec.colors[0]),
        hsla_to_rgb(spec.colors[1]),
        hsla_to_rgb(spec.colors[2]),
    ];
    let mut color_pm = vec![[0.0f32; 4]; p_len];
    let pwi = pw as usize;
    let phi = ph as usize;
    for y in 0..phi {
        let y_svg = ((y as f32 + 0.5) - c_dy) / c_sy.max(1e-5);
        let rgb = sample_crest_gradient(y_svg, &palette);
        let row = y * pwi;
        for x in 0..pwi {
            let cov = color_mask[row + x];
            if cov > 0 {
                let a = cov as f32 / 255.0;
                color_pm[row + x] = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
            }
        }
    }
    let color_blurred = blur_rgba_separable(&color_pm, pwi, phi, c_sig_x, c_sig_y);

    // 2. Rasterize and blur light wave layer (white at 0.8 fill-opacity)
    let (l_sx, l_sy, l_dx, l_dy) =
        layer_mapping(&LIGHT_GEOM, w_css, h_css, l_drift, scale_res, pad as f32);
    let light_path = build_wave_path(&LIGHT_GEOM, spec.morph_rad);
    let mut light_mask = vec![0u8; p_len];
    let l_xform = Transform::scale(l_sx, l_sy).then(&Transform::translation(l_dx, l_dy));
    Mask::new(light_path.as_str())
        .size(pw, ph)
        .origin(Origin::TopLeft)
        .transform(Some(l_xform))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut light_mask, None);

    let light_f: Vec<f32> = light_mask.iter().map(|&a| a as f32 / 255.0).collect();
    let light_blurred = blur_scalar_separable(&light_f, pwi, phi, l_sig_x, l_sig_y);

    // 3. Composite visible window [pad..pad+rw, pad..pad+rh] -> straight BGRA
    let bg = bg_rgb(spec.dark);
    let rwi = rw as usize;
    let rhi = rh as usize;
    let pad_i = pad as usize;
    let mut bgra = vec![0u8; rwi * rhi * 4];

    for y in 0..rhi {
        let src_row = (y + pad_i) * pwi + pad_i;
        let dst_row = y * rwi;
        for x in 0..rwi {
            let si = src_row + x;
            let c = color_blurred[si];
            let ca = c[3].clamp(0.0, 1.0);
            let inv = 1.0 - ca;
            let mut r = c[0] + bg[0] * inv;
            let mut g = c[1] + bg[1] * inv;
            let mut b = c[2] + bg[2] * inv;

            // mix-blend-mode: plus-lighter (additive white @ 0.8)
            let la = (light_blurred[si] * 0.8).clamp(0.0, 1.0);
            r = (r + la).clamp(0.0, 1.0);
            g = (g + la).clamp(0.0, 1.0);
            b = (b + la).clamp(0.0, 1.0);

            let di = (dst_row + x) * 4;
            bgra[di] = (b * 255.0).round() as u8;
            bgra[di + 1] = (g * 255.0).round() as u8;
            bgra[di + 2] = (r * 255.0).round() as u8;
            bgra[di + 3] = 255;
        }
    }

    (rw, rh, bgra)
}

pub(crate) fn rasterize_floor_image(spec: &FloorRenderSpec) -> Option<Arc<RenderImage>> {
    let (rw, rh, bgra) = rasterize_floor_bgra(spec);
    let img = RgbaImage::from_raw(rw, rh, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

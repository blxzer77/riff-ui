//! riff-uiux `EnrichmentOrbit`: central Grok tile surrounded by two concentric
//! rings, counter-rotating pastel gradient comets, and three upright orbiting
//! data nodes with drop shadows and recessed bottom lips.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ElementId, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    Pixels, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, TestSupportExt as _, Window, canvas, div, img, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Style};

use crate::map_render::{gaussian_blur_alpha, rasterize_paths_alpha};
use crate::theme::RiffTheme;
use style::{
    ASPECT_H_OVER_W, CENTER_X, CENTER_Y, GROK_PATH_1, GROK_PATH_2, INNER_RING_R, NODE_ICON_PATH,
    NODE_RADIUS, OUTER_RING_R, Palette, TILE_RECT, TILE_RX, VIEW_H, VIEW_W, comet_angles,
    node_position, sample_comet_gradient,
};

pub const DEFAULT_LABEL: &str = "A Grok tile with data nodes orbiting around it";

/// Deterministic pin state for stories and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnrichmentOrbitPin {
    pub freeze: Option<Duration>,
}

/* ---------- Geometry & compositing helpers ---------- */

#[inline]
fn over_pm(dst: &mut [f32; 4], src_rgb: [f32; 3], src_a: f32) {
    if src_a <= 1e-5 {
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
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let hx = rect[2] * 0.5 - r;
    let hy = rect[3] * 0.5 - r;
    let qx = (x - cx).abs() - hx;
    let qy = (y - cy).abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

#[inline]
fn stroke_cov(dist: f32, stroke_w: f32, ppu: f32) -> f32 {
    let half_px = 0.5 * stroke_w * ppu;
    let d_px = dist * ppu;
    ((d_px + 0.5).min(half_px) - (d_px - 0.5).max(-half_px)).clamp(0.0, 1.0)
}

fn sample_pm_bilinear(buf: &[[f32; 4]], w: usize, h: usize, fx: f32, fy: f32) -> [f32; 4] {
    let x = fx - 0.5;
    let y = fy - 0.5;
    if x < -1.0 || y < -1.0 || x >= w as f32 || y >= h as f32 {
        return [0.0; 4];
    }
    let x0 = x.floor() as isize;
    let y0 = y.floor() as isize;
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;

    let fetch = |ix: isize, iy: isize| -> [f32; 4] {
        if ix < 0 || iy < 0 || ix >= w as isize || iy >= h as isize {
            [0.0; 4]
        } else {
            buf[iy as usize * w + ix as usize]
        }
    };

    let c00 = fetch(x0, y0);
    let c10 = fetch(x0 + 1, y0);
    let c01 = fetch(x0, y0 + 1);
    let c11 = fetch(x0 + 1, y0 + 1);
    let w00 = (1.0 - tx) * (1.0 - ty);
    let w10 = tx * (1.0 - ty);
    let w01 = (1.0 - tx) * ty;
    let w11 = tx * ty;
    [
        c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
        c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
        c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
        c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
    ]
}

/* ---------- Cached static sprites (rings, central Grok tile, upright node) ---------- */

const TILE_BOX_X0: f32 = 114.0;
const TILE_BOX_Y0: f32 = 74.0;
const TILE_BOX_W_VB: f32 = 92.0;
const TILE_BOX_H_VB: f32 = 96.0;

const NODE_BOX_MIN_X: f32 = -27.0;
const NODE_BOX_MIN_Y: f32 = -26.0;
const NODE_BOX_SIZE_VB: f32 = 56.0;

struct Sprite {
    w: usize,
    h: usize,
    scale: f32,
    pm: Vec<[f32; 4]>,
}

struct CachedOrbitBase {
    w: u32,
    h: u32,
    rings_pm: Vec<[f32; 4]>,
    tile: Sprite,
    node: Sprite,
}

fn build_tile_sprite(palette: &Palette, scale: f32) -> Sprite {
    let w = (TILE_BOX_W_VB * scale).round() as usize;
    let h = (TILE_BOX_H_VB * scale).round() as usize;
    let n = w * h;
    let mut pm = vec![[0.0f32; 4]; n];

    // 1. Tile drop shadow: dx=0, dy=3, stdDeviation=4
    let mut shadow_raw = vec![0u8; n];
    let shadow_rect = [TILE_RECT[0], TILE_RECT[1] + 3.0, TILE_RECT[2], TILE_RECT[3]];
    for py in 0..h {
        let vy = TILE_BOX_Y0 + (py as f32 + 0.5) / scale;
        let row = py * w;
        for px_i in 0..w {
            let vx = TILE_BOX_X0 + (px_i as f32 + 0.5) / scale;
            let d = rounded_rect_sdf(vx, vy, shadow_rect, TILE_RX);
            let cov = (0.5 - d * scale).clamp(0.0, 1.0);
            if cov > 0.0 {
                shadow_raw[row + px_i] = (cov * 255.0).round() as u8;
            }
        }
    }
    let shadow_blur = gaussian_blur_alpha(&shadow_raw, w as u32, h as u32, 4.0 * scale);
    for (dst, &a8) in pm.iter_mut().zip(shadow_blur.iter()) {
        if a8 > 0 {
            over_pm(
                dst,
                [0.0, 0.0, 0.0],
                (a8 as f32 / 255.0) * palette.tile_shadow_a,
            );
        }
    }

    // 2. Rounded rect fill + 4px bottom inner sliver (SourceAlpha out shifted dy=-4) + 0.5px border
    let up4_rect = [TILE_RECT[0], TILE_RECT[1] - 4.0, TILE_RECT[2], TILE_RECT[3]];
    let bg_rgb = [palette.tile_bg[0], palette.tile_bg[1], palette.tile_bg[2]];
    let sliver_rgb = [palette.sliver[0], palette.sliver[1], palette.sliver[2]];
    let border_rgb = [
        palette.tile_border[0],
        palette.tile_border[1],
        palette.tile_border[2],
    ];

    for py in 0..h {
        let vy = TILE_BOX_Y0 + (py as f32 + 0.5) / scale;
        let row = py * w;
        for px_i in 0..w {
            let vx = TILE_BOX_X0 + (px_i as f32 + 0.5) / scale;
            let d_main = rounded_rect_sdf(vx, vy, TILE_RECT, TILE_RX);
            let cov_main = (0.5 - d_main * scale).clamp(0.0, 1.0);
            let dst = &mut pm[row + px_i];
            if cov_main > 0.0 {
                over_pm(dst, bg_rgb, cov_main * palette.tile_bg[3]);
                let d_up4 = rounded_rect_sdf(vx, vy, up4_rect, TILE_RX);
                let cov_up4 = (0.5 - d_up4 * scale).clamp(0.0, 1.0);
                let sliver_cov = cov_main * (1.0 - cov_up4);
                if sliver_cov > 1e-4 {
                    over_pm(dst, sliver_rgb, sliver_cov * palette.sliver[3]);
                }
            }
            let b_cov = stroke_cov(d_main.abs(), 0.5, scale);
            if b_cov > 0.0 {
                over_pm(dst, border_rgb, b_cov * palette.tile_border[3]);
            }
        }
    }

    // 3. GrokLogo at x=147, y=107, size=26, viewBox="0 0 33.4 32" (xMidYMid meet)
    let logo_s = 26.0 / 33.4;
    let y_pad = (26.0 - 32.0 * logo_s) * 0.5;
    let logo_alpha = rasterize_paths_alpha(
        &[GROK_PATH_1, GROK_PATH_2],
        Style::Fill(Fill::NonZero),
        (logo_s * scale, logo_s * scale),
        (
            (147.0 - TILE_BOX_X0) * scale,
            (107.0 + y_pad - TILE_BOX_Y0) * scale,
        ),
        (w as u32, h as u32),
    );
    let logo_rgb = [palette.logo[0], palette.logo[1], palette.logo[2]];
    for (dst, &a8) in pm.iter_mut().zip(logo_alpha.iter()) {
        if a8 > 0 {
            over_pm(dst, logo_rgb, (a8 as f32 / 255.0) * palette.logo[3]);
        }
    }

    Sprite { w, h, scale, pm }
}

fn build_node_sprite(palette: &Palette, out_scale: f32) -> Sprite {
    // Supersample the node sprite at 1.5x output density for crisp bilinear stamping
    let scale = (out_scale * 1.5).clamp(2.0, 4.0);
    let w = (NODE_BOX_SIZE_VB * scale).round() as usize;
    let h = w;
    let n = w * h;
    let mut pm = vec![[0.0f32; 4]; n];

    // 1. Node drop shadow: dx=0, dy=2, stdDeviation=2.5
    let mut shadow_raw = vec![0u8; n];
    for py in 0..h {
        let ly = NODE_BOX_MIN_Y + (py as f32 + 0.5) / scale;
        let row = py * w;
        for px_i in 0..w {
            let lx = NODE_BOX_MIN_X + (px_i as f32 + 0.5) / scale;
            let d = lx.hypot(ly - 2.0) - NODE_RADIUS;
            let cov = (0.5 - d * scale).clamp(0.0, 1.0);
            if cov > 0.0 {
                shadow_raw[row + px_i] = (cov * 255.0).round() as u8;
            }
        }
    }
    let shadow_blur = gaussian_blur_alpha(&shadow_raw, w as u32, h as u32, 2.5 * scale);
    for (dst, &a8) in pm.iter_mut().zip(shadow_blur.iter()) {
        if a8 > 0 {
            over_pm(
                dst,
                [0.0, 0.0, 0.0],
                (a8 as f32 / 255.0) * palette.node_shadow_a,
            );
        }
    }

    // 2. Circle r=17 fill + 3px bottom inner sliver + 0.5px border
    let bg_rgb = [palette.tile_bg[0], palette.tile_bg[1], palette.tile_bg[2]];
    let sliver_rgb = [palette.sliver[0], palette.sliver[1], palette.sliver[2]];
    let border_rgb = [
        palette.tile_border[0],
        palette.tile_border[1],
        palette.tile_border[2],
    ];

    for py in 0..h {
        let ly = NODE_BOX_MIN_Y + (py as f32 + 0.5) / scale;
        let row = py * w;
        for px_i in 0..w {
            let lx = NODE_BOX_MIN_X + (px_i as f32 + 0.5) / scale;
            let d_main = lx.hypot(ly) - NODE_RADIUS;
            let cov_main = (0.5 - d_main * scale).clamp(0.0, 1.0);
            let dst = &mut pm[row + px_i];
            if cov_main > 0.0 {
                over_pm(dst, bg_rgb, cov_main * palette.tile_bg[3]);
                let d_up3 = lx.hypot(ly + 3.0) - NODE_RADIUS;
                let cov_up3 = (0.5 - d_up3 * scale).clamp(0.0, 1.0);
                let sliver_cov = cov_main * (1.0 - cov_up3);
                if sliver_cov > 1e-4 {
                    over_pm(dst, sliver_rgb, sliver_cov * palette.sliver[3]);
                }
            }
            let b_cov = stroke_cov(d_main.abs(), 0.5, scale);
            if b_cov > 0.0 {
                over_pm(dst, border_rgb, b_cov * palette.tile_border[3]);
            }
        }
    }

    // 3. Upright inner icon centered at (-6, -6), scale(0.0288) on 416x416 path
    let icon_s = 0.0288 * scale;
    let icon_alpha = rasterize_paths_alpha(
        &[NODE_ICON_PATH],
        Style::Fill(Fill::NonZero),
        (icon_s, icon_s),
        (
            (-6.0 - NODE_BOX_MIN_X) * scale,
            (-6.0 - NODE_BOX_MIN_Y) * scale,
        ),
        (w as u32, h as u32),
    );
    let icon_rgb = [
        palette.node_icon[0],
        palette.node_icon[1],
        palette.node_icon[2],
    ];
    for (dst, &a8) in pm.iter_mut().zip(icon_alpha.iter()) {
        if a8 > 0 {
            over_pm(dst, icon_rgb, (a8 as f32 / 255.0) * palette.node_icon[3]);
        }
    }

    Sprite { w, h, scale, pm }
}

fn build_orbit_base(w: u32, h: u32, palette: &Palette) -> CachedOrbitBase {
    let wi = w as usize;
    let hi = h as usize;
    let sx = wi as f32 / VIEW_W;
    let sy = hi as f32 / VIEW_H;
    let mut rings_pm = vec![[0.0f32; 4]; wi * hi];
    let ring_rgb = [palette.ring[0], palette.ring[1], palette.ring[2]];

    for py in 0..hi {
        let vy = (py as f32 + 0.5) / sy;
        let dy = vy - CENTER_Y;
        let row = py * wi;
        for px_i in 0..wi {
            let vx = (px_i as f32 + 0.5) / sx;
            let dist = (vx - CENTER_X).hypot(dy);
            let dst = &mut rings_pm[row + px_i];

            let c_in = stroke_cov((dist - INNER_RING_R).abs(), 1.2, sx);
            if c_in > 0.0 {
                over_pm(dst, ring_rgb, c_in * palette.ring[3] * 0.45);
            }
            let c_out = stroke_cov((dist - OUTER_RING_R).abs(), 1.2, sx);
            if c_out > 0.0 {
                over_pm(dst, ring_rgb, c_out * palette.ring[3]);
            }
        }
    }

    let tile = build_tile_sprite(palette, sx);
    let node = build_node_sprite(palette, sx);
    CachedOrbitBase {
        w,
        h,
        rings_pm,
        tile,
        node,
    }
}

struct CometSpec {
    radius: f32,
    half_angle: f32,
    x_min: f32,
    x_max: f32,
    theta: f32,
}

fn paint_comet(frame: &mut [[f32; 4]], w: usize, h: usize, sx: f32, sy: f32, comet: &CometSpec) {
    let (sin_t, cos_t) = comet.theta.sin_cos();
    let (sin_a, cos_a) = comet.half_angle.sin_cos();
    let r_min = comet.radius - 2.2;
    let r_max = comet.radius + 2.2;
    let span_x = (comet.x_max - comet.x_min).max(1.0);

    let y_start = (((CENTER_Y - r_max) * sy).floor().max(0.0) as usize).min(h);
    let y_end = (((CENTER_Y + r_max) * sy).ceil().max(0.0) as usize).min(h);
    let x_start = (((CENTER_X - r_max) * sx).floor().max(0.0) as usize).min(w);
    let x_end = (((CENTER_X + r_max) * sx).ceil().max(0.0) as usize).min(w);

    for py in y_start..y_end {
        let ry = (py as f32 + 0.5) / sy - CENTER_Y;
        let row = py * w;
        for px_i in x_start..x_end {
            let rx = (px_i as f32 + 0.5) / sx - CENTER_X;
            let rad = rx.hypot(ry);
            if rad < r_min || rad > r_max {
                continue;
            }
            // Inverse-rotate by -theta into unrotated arc frame centered at top (0, -r)
            let dx = rx * cos_t + ry * sin_t;
            let dy = -rx * sin_t + ry * cos_t;
            let phi = dx.atan2(-dy);
            let dist = if phi.abs() <= comet.half_angle {
                (rad - comet.radius).abs()
            } else {
                let ex = sin_a * comet.radius * phi.signum();
                let ey = -cos_a * comet.radius;
                (dx - ex).hypot(dy - ey)
            };
            let cov = stroke_cov(dist, 1.6, sx);
            if cov > 0.0 {
                let u = ((dx + CENTER_X - comet.x_min) / span_x).clamp(0.0, 1.0);
                let col = sample_comet_gradient(u);
                let a = col[3] * cov;
                if a > 1e-4 {
                    over_pm(&mut frame[row + px_i], [col[0], col[1], col[2]], a);
                }
            }
        }
    }
}

fn compose_orbit_frame(base: &CachedOrbitBase, t_secs: f32) -> Option<Arc<RenderImage>> {
    let wi = base.w as usize;
    let hi = base.h as usize;
    let sx = wi as f32 / VIEW_W;
    let sy = hi as f32 / VIEW_H;
    let mut frame = base.rings_pm.clone();

    // 1. Two counter-rotating pastel comets over the rings
    let (outer_theta, inner_theta) = comet_angles(t_secs);
    paint_comet(
        &mut frame,
        wi,
        hi,
        sx,
        sy,
        &CometSpec {
            radius: OUTER_RING_R,
            half_angle: 45.9_f32.atan2(65.5),
            x_min: 114.1,
            x_max: 205.9,
            theta: outer_theta,
        },
    );
    paint_comet(
        &mut frame,
        wi,
        hi,
        sx,
        sy,
        &CometSpec {
            radius: INNER_RING_R,
            half_angle: 39.6_f32.atan2(39.6),
            x_min: 120.4,
            x_max: 199.6,
            theta: inner_theta,
        },
    );

    // 2. Central Grok tile
    {
        let ty0 = ((TILE_BOX_Y0 * sy).floor().max(0.0) as usize).min(hi);
        let ty1 = (((TILE_BOX_Y0 + TILE_BOX_H_VB) * sy).ceil().max(0.0) as usize).min(hi);
        let tx0 = ((TILE_BOX_X0 * sx).floor().max(0.0) as usize).min(wi);
        let tx1 = (((TILE_BOX_X0 + TILE_BOX_W_VB) * sx).ceil().max(0.0) as usize).min(wi);
        for py in ty0..ty1 {
            let vy = (py as f32 + 0.5) / sy;
            let fy = (vy - TILE_BOX_Y0) * base.tile.scale;
            let row = py * wi;
            for px_i in tx0..tx1 {
                let vx = (px_i as f32 + 0.5) / sx;
                let fx = (vx - TILE_BOX_X0) * base.tile.scale;
                let src = sample_pm_bilinear(&base.tile.pm, base.tile.w, base.tile.h, fx, fy);
                over_pm_premul(&mut frame[row + px_i], src);
            }
        }
    }

    // 3. Three upright orbiting data nodes on outer ring (r=80)
    for node_idx in 0..3 {
        let (nx, ny) = node_position(node_idx, t_secs);
        let x_min_vb = nx + NODE_BOX_MIN_X;
        let y_min_vb = ny + NODE_BOX_MIN_Y;
        let ny0 = ((y_min_vb * sy).floor().max(0.0) as usize).min(hi);
        let ny1 = (((y_min_vb + NODE_BOX_SIZE_VB) * sy).ceil().max(0.0) as usize).min(hi);
        let nx0 = ((x_min_vb * sx).floor().max(0.0) as usize).min(wi);
        let nx1 = (((x_min_vb + NODE_BOX_SIZE_VB) * sx).ceil().max(0.0) as usize).min(wi);

        for py in ny0..ny1 {
            let vy = (py as f32 + 0.5) / sy;
            let fy = (vy - y_min_vb) * base.node.scale;
            let row = py * wi;
            for px_i in nx0..nx1 {
                let vx = (px_i as f32 + 0.5) / sx;
                let fx = (vx - x_min_vb) * base.node.scale;
                let src = sample_pm_bilinear(&base.node.pm, base.node.w, base.node.h, fx, fy);
                over_pm_premul(&mut frame[row + px_i], src);
            }
        }
    }

    // Convert premultiplied RGBA -> straight BGRA for GPUI RenderImage
    let mut bgra = vec![0u8; wi * hi * 4];
    for (i, &[r, g, b, a]) in frame.iter().enumerate() {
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

    let img = RgbaImage::from_raw(base.w, base.h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

/* ---------- Component state & RenderOnce ---------- */

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BaseKey {
    dark: bool,
    w: u32,
    h: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    base: BaseKey,
    phase_ms_bucket: u32,
}

struct OrbitState {
    started: Instant,
    root_width: Cell<Pixels>,
    bases: HashMap<BaseKey, CachedOrbitBase>,
    last_frame: Option<(FrameKey, Arc<RenderImage>)>,
}

/// Animated Grok enrichment orbit illustration matching riff-uiux `EnrichmentOrbit`.
#[derive(IntoElement)]
pub struct EnrichmentOrbit {
    id: ElementId,
    label: SharedString,
    pin: Option<EnrichmentOrbitPin>,
}

impl EnrichmentOrbit {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: DEFAULT_LABEL.into(),
            pin: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: EnrichmentOrbitPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for EnrichmentOrbit {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let palette = Palette::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                OrbitState {
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                    bases: HashMap::new(),
                    last_frame: None,
                }
            });

        let (root_w, started) = {
            let s = state.read(cx);
            (s.root_width.get().as_f32(), s.started)
        };

        let disp_w = if root_w > 1.0 { root_w } else { 360.0 };
        let disp_h = disp_w * ASPECT_H_OVER_W;

        let scale = window.scale_factor().clamp(1.0, 2.0);
        let contained_w = disp_h * (VIEW_W / VIEW_H);
        let rast_w = ((contained_w * scale).round() as u32).clamp(320, 640);
        let rast_h = ((rast_w as f32 * (VIEW_H / VIEW_W)).round() as u32).max(240);

        let t_secs = if let Some(at) = frozen {
            at.as_secs_f32()
        } else if reduce_motion {
            0.0
        } else {
            started.elapsed().as_secs_f32()
        };

        if frozen.is_none() && !reduce_motion {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let base_key = BaseKey {
            dark,
            w: rast_w,
            h: rast_h,
        };
        let phase_ms_bucket = if frozen.is_some() || reduce_motion {
            (t_secs * 1000.0).round() as u32
        } else {
            ((t_secs * 30.0).floor() as u32) * 33
        };
        let frame_key = FrameKey {
            base: base_key,
            phase_ms_bucket,
        };

        let frame_img = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.last_frame
                && k == frame_key
            {
                return Some(im.clone());
            }
            let base = s
                .bases
                .entry(base_key)
                .or_insert_with(|| build_orbit_base(rast_w, rast_h, &palette));
            let built = compose_orbit_frame(base, t_secs);
            if let Some(ref im) = built {
                s.last_frame = Some((frame_key, im.clone()));
            }
            built
        });

        let st_w = state.clone();
        let mut root = div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.label)
            .test_support()
            .relative()
            .w_full()
            .h(px(disp_h))
            .overflow_hidden()
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );

        if let Some(im) = frame_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
        }

        root
    }
}

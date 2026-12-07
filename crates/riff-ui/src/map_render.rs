//! Shared 2D vector map rasterization, animated pastel coastline band
//! compositor (powered by `swash::zeno`), and floating pill switcher UI
//! shared by [`crate::world_map`] and [`crate::region_dach`].

use std::sync::Arc;

use gpui_kit::{
    AnyElement, Bounds, BoxShadow, CursorStyle, ElementId, FontWeight, Hsla,
    InteractiveElement as _, IntoElement as _, MouseButton, ParentElement as _, PathBuilder,
    Pixels, RenderImage, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, deferred, div, point, prelude::FluentBuilder as _, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Command, Fill, Join, Mask, Origin, PathData, Stroke, Style, Transform};

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub(crate) const BAND_PERIOD_SECS: f32 = 14.0;

/// Returns the first closed subpath of an SVG path string (up to and including
/// the first `'z'` or `'Z'`), matching JS `d.slice(0, d.indexOf("z") + 1)`.
pub(crate) fn first_subpath(d: &str) -> &str {
    if let Some(i) = d.find(['z', 'Z']) {
        &d[..=i]
    } else {
        d
    }
}

/// Computes the exact Euclidean arc-length of an SVG polyline path in viewBox units.
pub(crate) fn path_arc_length(d: &str) -> f32 {
    let mut len = 0.0f32;
    let mut start = (0.0f32, 0.0f32);
    let mut cur = (0.0f32, 0.0f32);
    for cmd in d.commands() {
        match cmd {
            Command::MoveTo(p) => {
                start = (p.x, p.y);
                cur = start;
            }
            Command::LineTo(p) => {
                len += ((p.x - cur.0).powi(2) + (p.y - cur.1).powi(2)).sqrt();
                cur = (p.x, p.y);
            }
            Command::Close => {
                len += ((start.0 - cur.0).powi(2) + (start.1 - cur.1).powi(2)).sqrt();
                cur = start;
            }
            Command::QuadTo(c, p) => {
                let mid = (
                    0.25 * cur.0 + 0.5 * c.x + 0.25 * p.x,
                    0.25 * cur.1 + 0.5 * c.y + 0.25 * p.y,
                );
                len += ((mid.0 - cur.0).powi(2) + (mid.1 - cur.1).powi(2)).sqrt()
                    + ((p.x - mid.0).powi(2) + (p.y - mid.1).powi(2)).sqrt();
                cur = (p.x, p.y);
            }
            Command::CurveTo(c1, c2, p) => {
                let p1 = (0.5 * (cur.0 + c1.x), 0.5 * (cur.1 + c1.y));
                let p2 = (0.5 * (c2.x + p.x), 0.5 * (c2.y + p.y));
                len += ((p1.0 - cur.0).powi(2) + (p1.1 - cur.1).powi(2)).sqrt()
                    + ((p2.0 - p1.0).powi(2) + (p2.1 - p1.1).powi(2)).sqrt()
                    + ((p.x - p2.0).powi(2) + (p.y - p2.1).powi(2)).sqrt();
                cur = (p.x, p.y);
            }
        }
    }
    len
}

fn hsla_to_rgba(c: Hsla) -> [f32; 4] {
    let r = c.to_rgb();
    [r.r, r.g, r.b, r.a]
}

/// Premultiplied Porter-Duff `source-over` onto `dst`.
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

/// Rasterizes a slice of SVG paths into an accumulated 8-bit alpha mask.
pub(crate) fn rasterize_paths_alpha(
    paths: &[&str],
    style: Style<'_>,
    scale: (f32, f32),
    offset: (f32, f32),
    size: (u32, u32),
) -> Vec<u8> {
    let (sx, sy) = scale;
    let (dx, dy) = offset;
    let (w, h) = size;
    let n = (w as usize) * (h as usize);
    let mut acc = vec![0u8; n];
    let mut tmp = vec![0u8; n];
    let xform = Transform::scale(sx, sy).then(&Transform::translation(dx, dy));

    for &d in paths {
        tmp.fill(0);
        Mask::new(d)
            .size(w, h)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(style)
            .render_into(&mut tmp, None);
        for (a, &b) in acc.iter_mut().zip(tmp.iter()) {
            if b > 0 {
                if *a == 0 {
                    *a = b;
                } else {
                    let af = *a as u32;
                    let bf = b as u32;
                    *a = (af + bf - (af * bf) / 255).min(255) as u8;
                }
            }
        }
    }
    acc
}

/// Fast separable Gaussian blur of an 8-bit alpha buffer, restricted to the
/// non-zero bounding box expanded by `3 * sigma`.
pub(crate) fn gaussian_blur_alpha(src: &[u8], w: u32, h: u32, sigma: f32) -> Vec<u8> {
    let (wi, hi) = (w as usize, h as usize);
    if sigma < 0.25 || wi == 0 || hi == 0 {
        return src.to_vec();
    }

    // Find tight non-zero bbox
    let mut min_x = wi;
    let mut max_x = 0usize;
    let mut min_y = hi;
    let mut max_y = 0usize;
    for y in 0..hi {
        let row = &src[y * wi..(y + 1) * wi];
        for (x, &v) in row.iter().enumerate() {
            if v > 0 {
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }
    if min_x > max_x {
        return vec![0u8; wi * hi];
    }

    let rad = (sigma * 3.0).ceil() as usize;
    let ksize = rad * 2 + 1;
    let mut kernel = vec![0.0f32; ksize];
    let inv2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut ksum = 0.0f32;
    for (i, slot) in kernel.iter_mut().enumerate() {
        let d = i as f32 - rad as f32;
        let v = (-d * d * inv2s2).exp();
        *slot = v;
        ksum += v;
    }
    for v in &mut kernel {
        *v /= ksum;
    }

    let x0 = min_x.saturating_sub(rad);
    let x1 = (max_x + rad).min(wi - 1);
    let y0 = min_y.saturating_sub(rad);
    let y1 = (max_y + rad).min(hi - 1);

    let mut horiz = vec![0.0f32; wi * hi];
    for y in min_y..=max_y {
        let row_off = y * wi;
        for x in x0..=x1 {
            let mut sum = 0.0f32;
            let k_start = rad.saturating_sub(x);
            let k_end = ksize.min(rad + wi - x);
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let sx = x + k - rad;
                sum += src[row_off + sx] as f32 * kw;
            }
            horiz[row_off + x] = sum;
        }
    }

    let mut out = vec![0u8; wi * hi];
    for y in y0..=y1 {
        let row_off = y * wi;
        let k_start = rad.saturating_sub(y);
        let k_end = ksize.min(rad + hi - y);
        for x in x0..=x1 {
            let mut sum = 0.0f32;
            for (k, &kw) in kernel.iter().enumerate().take(k_end).skip(k_start) {
                let sy = y + k - rad;
                sum += horiz[sy * wi + x] * kw;
            }
            out[row_off + x] = sum.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Evaluates the 4-stop pastel linear gradient (`#FFA0AB -> #FFB89E -> #C8A8E5 -> #A8B5FF`)
/// along `(0, 0) -> (x2, y2)` at viewBox coordinates `(vx, vy)`.
#[inline]
fn sample_shine_gradient(vx: f32, vy: f32, x2: f32, y2: f32) -> [f32; 3] {
    const STOPS: [(f32, [f32; 3]); 4] = [
        (0.00, [1.0, 160.0 / 255.0, 171.0 / 255.0]), // #FFA0AB
        (0.33, [1.0, 184.0 / 255.0, 158.0 / 255.0]), // #FFB89E
        (0.66, [200.0 / 255.0, 168.0 / 255.0, 229.0 / 255.0]), // #C8A8E5
        (1.00, [168.0 / 255.0, 181.0 / 255.0, 1.0]), // #A8B5FF
    ];
    let denom = (x2 * x2 + y2 * y2).max(1.0);
    let t = ((vx * x2 + vy * y2) / denom).clamp(0.0, 1.0);
    for pair in STOPS.windows(2) {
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
    STOPS[3].1
}

/// Pre-rendered static base map + outside mask ready for fast per-frame band compositing.
pub(crate) struct CachedMapBase {
    pub w: u32,
    pub h: u32,
    pub view_w: f32,
    pub view_h: f32,
    pub shine_x2: f32,
    pub shine_y2: f32,
    pub base_pm: Vec<[f32; 4]>,
    pub outside_mask: Vec<u8>,
    pub perim_len: f32,
}

/// Layer specification for building a [`CachedMapBase`].
pub(crate) struct MapBaseSpec<'a> {
    pub w: u32,
    pub h: u32,
    pub view_w: f32,
    pub view_h: f32,
    pub shine_x2: f32,
    pub shine_y2: f32,
    /// Optional filled background paths (used by `world-map` for all 6 continents).
    pub bg_fill_paths: &'a [&'a str],
    pub bg_fill_color: Hsla,
    pub bg_stroke_width: f32,
    /// Optional stroked neighbor paths with radial fade (used by `region-dach`).
    pub neighbor_paths: &'a [&'a str],
    pub neighbor_stroke_color: Hsla,
    pub neighbor_stroke_width: f32,
    /// `(cx, cy, r)` in viewBox units for radial fade of neighbors.
    pub neighbor_fade: Option<(f32, f32, f32)>,
    /// Focus landmass paths (receive drop shadow, fill, stroke, and generate the outside mask).
    pub focus_paths: &'a [&'a str],
    pub focus_fill_color: Hsla,
    pub focus_stroke_color: Hsla,
    pub focus_stroke_width: f32,
    /// Drop shadow `(dy, std_dev, color)`.
    pub drop_dy: f32,
    pub drop_sigma: f32,
    pub drop_color: Hsla,
    /// Perimeter path where the animated pastel band travels.
    pub perimeter_path: &'a str,
}

pub(crate) fn build_map_base(spec: &MapBaseSpec<'_>) -> CachedMapBase {
    let w = spec.w;
    let h = spec.h;
    let n = (w as usize) * (h as usize);
    let sx = w as f32 / spec.view_w;
    let sy = h as f32 / spec.view_h;
    let mut base_pm = vec![[0.0f32; 4]; n];

    // 1. Optional background filled landmasses (world-map)
    if !spec.bg_fill_paths.is_empty() {
        let fill_a = rasterize_paths_alpha(
            spec.bg_fill_paths,
            Style::Fill(Fill::NonZero),
            (sx, sy),
            (0.0, 0.0),
            (w, h),
        );
        let mut st = Stroke::new(spec.bg_stroke_width);
        st.join(Join::Round);
        let stroke_a = rasterize_paths_alpha(
            spec.bg_fill_paths,
            Style::Stroke(st),
            (sx, sy),
            (0.0, 0.0),
            (w, h),
        );
        let col = hsla_to_rgba(spec.bg_fill_color);
        let rgb = [col[0], col[1], col[2]];
        for i in 0..n {
            let a = fill_a[i].max(stroke_a[i]);
            if a > 0 {
                over_pm(&mut base_pm[i], rgb, (a as f32 / 255.0) * col[3]);
            }
        }
    }

    // 2. Optional radially faded neighbor outlines (region-dach)
    if !spec.neighbor_paths.is_empty() {
        let mut st = Stroke::new(spec.neighbor_stroke_width);
        st.join(Join::Round).cap(Cap::Round);
        let neigh_a = rasterize_paths_alpha(
            spec.neighbor_paths,
            Style::Stroke(st),
            (sx, sy),
            (0.0, 0.0),
            (w, h),
        );
        let col = hsla_to_rgba(spec.neighbor_stroke_color);
        let rgb = [col[0], col[1], col[2]];
        let fade = spec.neighbor_fade;
        let wi = w as usize;
        for (i, &a) in neigh_a.iter().enumerate() {
            if a == 0 {
                continue;
            }
            let mask_op = if let Some((cx, cy, r)) = fade {
                let px_x = (i % wi) as f32 + 0.5;
                let px_y = (i / wi) as f32 + 0.5;
                let vx = px_x / sx;
                let vy = px_y / sy;
                let dist = ((vx - cx).powi(2) + (vy - cy).powi(2)).sqrt() / r.max(1.0);
                // Matches SVG stops: 0% -> 0.9, 65% -> 0.6, 90% -> 0.18, 100% -> 0
                if dist <= 0.65 {
                    0.9 + (0.6 - 0.9) * (dist / 0.65)
                } else if dist <= 0.90 {
                    0.6 + (0.18 - 0.6) * ((dist - 0.65) / 0.25)
                } else if dist < 1.0 {
                    0.18 * (1.0 - (dist - 0.90) / 0.10)
                } else {
                    0.0
                }
            } else {
                1.0
            };
            if mask_op > 0.0 {
                over_pm(&mut base_pm[i], rgb, (a as f32 / 255.0) * col[3] * mask_op);
            }
        }
    }

    // 3. Focus landmass fill alpha (reused for drop shadow, focus fill, and outside mask)
    let focus_fill_a = rasterize_paths_alpha(
        spec.focus_paths,
        Style::Fill(Fill::NonZero),
        (sx, sy),
        (0.0, 0.0),
        (w, h),
    );

    // 3a. Soft drop shadow underneath focus landmass
    if spec.drop_sigma > 0.0 {
        let shifted = rasterize_paths_alpha(
            spec.focus_paths,
            Style::Fill(Fill::NonZero),
            (sx, sy),
            (0.0, spec.drop_dy * sy),
            (w, h),
        );
        let blurred = gaussian_blur_alpha(&shifted, w, h, spec.drop_sigma * sx);
        let col = hsla_to_rgba(spec.drop_color);
        let rgb = [col[0], col[1], col[2]];
        for (i, &a) in blurred.iter().enumerate() {
            if a > 0 {
                over_pm(&mut base_pm[i], rgb, (a as f32 / 255.0) * col[3]);
            }
        }
    }

    // 3b. Focus landmass fill
    {
        let col = hsla_to_rgba(spec.focus_fill_color);
        let rgb = [col[0], col[1], col[2]];
        for (i, &a) in focus_fill_a.iter().enumerate() {
            if a > 0 {
                over_pm(&mut base_pm[i], rgb, (a as f32 / 255.0) * col[3]);
            }
        }
    }

    // 3c. Focus landmass border stroke
    {
        let mut st = Stroke::new(spec.focus_stroke_width);
        st.join(Join::Round);
        let focus_stroke_a = rasterize_paths_alpha(
            spec.focus_paths,
            Style::Stroke(st),
            (sx, sy),
            (0.0, 0.0),
            (w, h),
        );
        let col = hsla_to_rgba(spec.focus_stroke_color);
        let rgb = [col[0], col[1], col[2]];
        for (i, &a) in focus_stroke_a.iter().enumerate() {
            if a > 0 {
                over_pm(&mut base_pm[i], rgb, (a as f32 / 255.0) * col[3]);
            }
        }
    }

    let outside_mask: Vec<u8> = focus_fill_a
        .iter()
        .map(|&a| 255u8.saturating_sub(a))
        .collect();
    let perim_len = path_arc_length(spec.perimeter_path).max(1.0);

    CachedMapBase {
        w,
        h,
        view_w: spec.view_w,
        view_h: spec.view_h,
        shine_x2: spec.shine_x2,
        shine_y2: spec.shine_y2,
        base_pm,
        outside_mask,
        perim_len,
    }
}

/// Composites the animated pastel travelling band (blurred outside-masked glow
/// and 3 staggered crisp layers) over `base` at elapsed time `phase_secs`, and
/// returns a GPUI `RenderImage` (straight BGRA).
pub(crate) fn compose_map_frame(
    base: &CachedMapBase,
    perimeter: &str,
    phase_secs: f32,
) -> Option<Arc<RenderImage>> {
    let w = base.w;
    let h = base.h;
    let wi = w as usize;
    let n = wi * (h as usize);
    let sx = w as f32 / base.view_w;
    let sy = h as f32 / base.view_h;
    let len_scale = base.perim_len / 1000.0;

    let mut frame_pm = base.base_pm.clone();
    let base_u = (phase_secs / BAND_PERIOD_SECS).rem_euclid(1.0) * 1000.0;

    let apply_gradient_alpha =
        |pm: &mut [[f32; 4]], alpha: &[u8], opacity: f32, mask: Option<&[u8]>| {
            for (i, &a) in alpha.iter().enumerate() {
                if a == 0 {
                    continue;
                }
                let m = mask.map_or(1.0, |ms| ms[i] as f32 / 255.0);
                if m <= 0.0 {
                    continue;
                }
                let vx = ((i % wi) as f32 + 0.5) / sx;
                let vy = ((i / wi) as f32 + 0.5) / sy;
                let rgb = sample_shine_gradient(vx, vy, base.shine_x2, base.shine_y2);
                over_pm(&mut pm[i], rgb, (a as f32 / 255.0) * opacity * m);
            }
        };

    // Helper: SVG stroke-dashoffset = -u (moves dash forward along path by +u)
    let raster_dash = |width: f32, on_u: f32, off_u: f32, shift_u: f32| -> Vec<u8> {
        let dashes = [on_u * len_scale, off_u * len_scale];
        let offset = -shift_u.rem_euclid(1000.0) * len_scale;
        let mut st = Stroke::new(width);
        st.cap(Cap::Round).join(Join::Round).dash(&dashes, offset);
        rasterize_paths_alpha(
            &[perimeter],
            Style::Stroke(st),
            (sx, sy),
            (0.0, 0.0),
            (w, h),
        )
    };

    // Layer 0: blurred outside-only glow (width=6, dash=180/820, blur stdDev=4, opacity=0.45)
    let glow_raw = raster_dash(6.0, 180.0, 820.0, base_u);
    let glow_blur = gaussian_blur_alpha(&glow_raw, w, h, 4.0 * sx);
    apply_gradient_alpha(&mut frame_pm, &glow_blur, 0.45, Some(&base.outside_mask));

    // Layer 1: crisp band 0 (width=1.4, dash=200/800, opacity=0.32)
    let band0 = raster_dash(1.4, 200.0, 800.0, base_u);
    apply_gradient_alpha(&mut frame_pm, &band0, 0.32, None);

    // Layer 2: crisp band 1 (width=1.4, dash=140/860, delay -0.42s => +30, opacity=0.55)
    let band1 = raster_dash(1.4, 140.0, 860.0, base_u + 30.0);
    apply_gradient_alpha(&mut frame_pm, &band1, 0.55, None);

    // Layer 3: crisp band 2 (width=1.4, dash=80/920, delay -0.84s => +60, opacity=1.0)
    let band2 = raster_dash(1.4, 80.0, 920.0, base_u + 60.0);
    apply_gradient_alpha(&mut frame_pm, &band2, 1.0, None);

    // Convert premultiplied RGBA -> straight BGRA for GPUI RenderImage
    let mut bgra = vec![0u8; n * 4];
    for (i, &[r, g, b, a]) in frame_pm.iter().enumerate() {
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

/* ---------- Shared top-left pill switcher UI (world-map & region-dach) ---------- */

fn chevron_glyph(color: Hsla, open: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        let yy = if open { 24.0 - y } else { y };
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (yy / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(pt(6.0, 9.0));
                    pb.line_to(pt(12.0, 15.0));
                    pb.line_to(pt(18.0, 9.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn tick_glyph(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(15.))
        .h(px(15.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.75));
                    pb.move_to(pt(5.0, 14.0));
                    pb.line_to(pt(8.5, 17.5));
                    pb.line_to(pt(19.0, 6.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

pub(crate) struct SwitcherProps<'a> {
    pub id: ElementId,
    pub trigger_aria: SharedString,
    pub listbox_aria: SharedString,
    pub current_name: &'a str,
    pub options: &'a [&'a str],
    pub selected_idx: usize,
    pub open: bool,
    pub scale: f32,
}

/// Renders the shared top-left pill trigger + floating 172px dropdown panel
/// used identically by `WorldMapContinental` and `RegionDach`.
pub(crate) fn render_map_switcher(
    props: SwitcherProps<'_>,
    theme: &RiffTheme,
    on_toggle: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
    on_close: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
    on_pick: impl Fn(usize, &mut Window, &mut gpui_kit::App) + Clone + 'static,
) -> AnyElement {
    let dark = theme.mode.is_dark();
    let s = props.scale.clamp(0.62, 1.0);
    let bg = if dark { hex(0x232326) } else { hex(0xffffff) };
    let border = if dark {
        rgba(255, 255, 255, 0.08)
    } else {
        hex(0xe5e5e5)
    };
    let ink = if dark { hex(0xededed) } else { hex(0x171717) };
    let chev = if dark { hex(0x8f8f8f) } else { hex(0x737373) };
    let fill_hov = if dark { hex(0x2a2a2d) } else { hex(0xf5f5f5) };

    let trig_shadow = vec![BoxShadow {
        color: rgba(0, 0, 0, if dark { 0.4 } else { 0.04 }),
        offset: point(px(0.), px(1.)),
        blur_radius: px(2.),
        spread_radius: px(0.),
        inset: false,
    }];
    let menu_shadow = vec![
        BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.4 } else { 0.08 }),
            offset: point(px(0.), px(6.)),
            blur_radius: px(12.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: rgba(0, 0, 0, if dark { 0.35 } else { 0.05 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.5),
            spread_radius: px(0.),
            inset: false,
        },
    ];

    let trigger = div()
        .id(ElementId::from((props.id.clone(), "trigger")))
        .role(Role::Button)
        .aria_label(props.trigger_aria)
        .test_support()
        .h(px(28.0 * s))
        .pl(px(12.0 * s))
        .pr(px(8.0 * s))
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(border)
        .shadow(trig_shadow)
        .flex()
        .items_center()
        .gap(px(4.0 * s))
        .text_size(px(13.0 * s))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(13.0 * s))
        .text_color(ink)
        .whitespace_nowrap()
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| on_toggle(window, cx))
        .child(props.current_name.to_owned())
        .child(chevron_glyph(chev, props.open));

    let mut wrap = div()
        .absolute()
        .top(px(12.0 * s))
        .left(px(12.0 * s))
        .font_family(theme.font_family.clone())
        .child(trigger);

    if props.open {
        let mut panel = div()
            .id(ElementId::from((props.id.clone(), "panel")))
            .role(Role::ListBox)
            .aria_label(props.listbox_aria)
            .w(px(172.0 * s))
            .p(px(5.0 * s))
            .rounded(px(16.0 * s))
            .bg(bg)
            .border_1()
            .border_color(border)
            .shadow(menu_shadow)
            .flex()
            .flex_col()
            .on_mouse_down_out(move |_, window, cx| on_close(window, cx));

        for (idx, &name) in props.options.iter().enumerate() {
            let selected = idx == props.selected_idx;
            let pick = on_pick.clone();
            panel = panel.child(
                div()
                    .id(ElementId::from((props.id.clone(), format!("opt-{idx}"))))
                    .role(Role::MenuItem)
                    .aria_label(SharedString::from(name))
                    .test_support()
                    .py(px(7.0 * s))
                    .pl(px(10.0 * s))
                    .pr(px(8.0 * s))
                    .rounded(px(10.0 * s))
                    .hover(move |st| st.bg(fill_hov))
                    .flex()
                    .items_center()
                    .gap(px(8.0 * s))
                    .text_size(px(13.0 * s))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(18.0 * s))
                    .text_color(ink)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| pick(idx, window, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .child(name.to_owned()),
                    )
                    .when(selected, |d| d.child(tick_glyph(ink))),
            );
        }

        wrap = wrap.child(
            deferred(
                div()
                    .absolute()
                    .top(px((28.0 + 6.0) * s))
                    .left_0()
                    .child(panel),
            )
            .with_priority(3),
        );
    }

    wrap.into_any_element()
}

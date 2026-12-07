//! Cloud mascot (`AIAnswerSub2`) rasterizer and built-in 16×16 source favicons
//! matching `ai-answer.tsx`.

use std::sync::{Arc, OnceLock};

use gpui_kit::base::Easing;
use gpui_kit::{
    AnyElement, BorderStyle, Bounds, Corners, Edges, Hsla, IntoElement as _, ParentElement as _,
    PathBuilder, Pixels, RenderImage, Styled as _, Window, canvas, div, linear_color_stop,
    linear_gradient, point, px, quad, size,
};
use image::Frame;
use smallvec::SmallVec;

use super::style::{FAVICON_SIZE, MASCOT_H, MASCOT_W};
use crate::paint::{hex, rgba};

/// Animation phase of the cloud mascot eyes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MascotMode {
    Reading,
    Writing,
    Idle,
}

const FULL_SIZE: usize = 120; // 240 SVG units at 0.5 px/unit
const CROP_X: usize = 15; // SVG x = 30
const CROP_Y: usize = 20; // SVG y = 40
const CROP_W: usize = 90; // SVG w = 180
const CROP_H: usize = 80; // SVG h = 160
const SCALE: f32 = 0.5;

const CIRCLES: [(f32, f32, f32); 5] = [
    (115., 93., 43.),
    (163., 111., 39.),
    (156., 155., 31.),
    (107., 155., 35.),
    (72., 126., 34.),
];

const RECT: (f32, f32, f32, f32) = (80., 100., 80., 65.);

fn mascot_body_image(dark: bool, blue: Hsla) -> Arc<RenderImage> {
    static LIGHT: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static DARK: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    slot.get_or_init(|| build_mascot_body(dark, blue)).clone()
}

fn build_mascot_body(dark: bool, blue: Hsla) -> Arc<RenderImage> {
    let mut raw = vec![0f32; FULL_SIZE * FULL_SIZE];
    // 4×4 supersampling of the 5 circles + center rect in SVG 0..240 space.
    for py in 0..FULL_SIZE {
        for px_i in 0..FULL_SIZE {
            let mut hits = 0u32;
            for sy in 0..4 {
                let y = (py as f32 + (sy as f32 + 0.5) * 0.25) / SCALE;
                for sx in 0..4 {
                    let x = (px_i as f32 + (sx as f32 + 0.5) * 0.25) / SCALE;
                    let in_rect =
                        x >= RECT.0 && x <= RECT.0 + RECT.2 && y >= RECT.1 && y <= RECT.1 + RECT.3;
                    let inside = in_rect
                        || CIRCLES.iter().any(|&(cx, cy, r)| {
                            let dx = x - cx;
                            let dy = y - cy;
                            dx * dx + dy * dy <= r * r
                        });
                    if inside {
                        hits += 1;
                    }
                }
            }
            raw[py * FULL_SIZE + px_i] = hits as f32 / 16.0;
        }
    }

    // 1. Goo filter: feGaussianBlur stdDeviation=3.5 -> feColorMatrix alpha = 28*a - 12
    let goo_blur = gaussian_blur(&raw, FULL_SIZE, FULL_SIZE, 3.5 * SCALE);
    let shape: Vec<f32> = goo_blur
        .into_iter()
        .map(|a| (28.0 * a - 12.0).clamp(0.0, 1.0))
        .collect();

    // 2. Outline edge: feMorphology dilate radius=6 -> feGaussianBlur stdDeviation=0.8
    let dilated = dilate_disc(&shape, FULL_SIZE, FULL_SIZE, (6.0 * SCALE).round() as isize);
    let edge_a = gaussian_blur(&dilated, FULL_SIZE, FULL_SIZE, 0.8 * SCALE);

    // 3. Inner rim glow: SourceAlpha out (blur stdDeviation=15)
    let soft_a = gaussian_blur(&shape, FULL_SIZE, FULL_SIZE, 15.0 * SCALE);

    let (top, bottom, glow, edge) = if dark {
        (
            hex(0x0070d6).to_rgb(),
            blue.to_rgb(),
            hex(0x082036).to_rgb(),
            hex(0x174066).to_rgb(),
        )
    } else {
        (
            hex(0x7dc5fe).to_rgb(),
            blue.to_rgb(),
            hex(0xffffff).to_rgb(),
            hex(0xb3ddff).to_rgb(),
        )
    };

    // GPUI RenderImage expects BGRA byte order.
    let mut bgra = vec![0u8; CROP_W * CROP_H * 4];
    for y in 0..CROP_H {
        let fy = CROP_Y + y;
        let svg_y = (fy as f32 + 0.5) / SCALE;
        let gt = ((svg_y - 50.0) / (192.0 - 50.0)).clamp(0.0, 1.0);
        let grad_r = top.r + (bottom.r - top.r) * gt;
        let grad_g = top.g + (bottom.g - top.g) * gt;
        let grad_b = top.b + (bottom.b - top.b) * gt;

        for x in 0..CROP_W {
            let fx = CROP_X + x;
            let idx = fy * FULL_SIZE + fx;
            let sa = shape[idx];
            let ea = edge_a[idx];
            let rim = (sa * (1.0 - soft_a[idx])).clamp(0.0, 1.0);

            // Body color: gradient with inner rim glow composited over it inside the mask
            let body_r = grad_r * (1.0 - rim) + glow.r * rim;
            let body_g = grad_g * (1.0 - rim) + glow.g * rim;
            let body_b = grad_b * (1.0 - rim) + glow.b * rim;

            // Composite masked body (alpha sa) over outline edge (alpha ea)
            let out_a = sa + ea * (1.0 - sa);
            let (out_r, out_g, out_b) = if out_a > 1e-5 {
                (
                    (body_r * sa + edge.r * ea * (1.0 - sa)) / out_a,
                    (body_g * sa + edge.g * ea * (1.0 - sa)) / out_a,
                    (body_b * sa + edge.b * ea * (1.0 - sa)) / out_a,
                )
            } else {
                (0.0, 0.0, 0.0)
            };

            let off = (y * CROP_W + x) * 4;
            bgra[off] = (out_b.clamp(0.0, 1.0) * 255.0).round() as u8;
            bgra[off + 1] = (out_g.clamp(0.0, 1.0) * 255.0).round() as u8;
            bgra[off + 2] = (out_r.clamp(0.0, 1.0) * 255.0).round() as u8;
            bgra[off + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    let img = image::RgbaImage::from_raw(CROP_W as u32, CROP_H as u32, bgra)
        .expect("mascot buffer dimensions match");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn gaussian_blur(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.05 {
        return src.to_vec();
    }
    let radius = (sigma * 3.0).ceil() as isize;
    let mut kernel = Vec::with_capacity((radius * 2 + 1) as usize);
    let mut sum = 0.0f32;
    for i in -radius..=radius {
        let v = (-0.5 * (i as f32 / sigma).powi(2)).exp();
        kernel.push(v);
        sum += v;
    }
    for v in &mut kernel {
        *v /= sum;
    }

    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sx = (x as isize + ki as isize - radius).clamp(0, w as isize - 1) as usize;
                acc += src[row + sx] * kv;
            }
            tmp[row + x] = acc;
        }
    }

    let mut out = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sy = (y as isize + ki as isize - radius).clamp(0, h as isize - 1) as usize;
                acc += tmp[sy * w + x] * kv;
            }
            out[y * w + x] = acc;
        }
    }
    out
}

fn dilate_disc(src: &[f32], w: usize, h: usize, radius: isize) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    let r2 = radius * radius;
    for y in 0..h {
        for x in 0..w {
            let mut best = 0.0f32;
            for dy in -radius..=radius {
                let sy = y as isize + dy;
                if sy < 0 || sy >= h as isize {
                    continue;
                }
                for dx in -radius..=radius {
                    if dx * dx + dy * dy > r2 {
                        continue;
                    }
                    let sx = x as isize + dx;
                    if sx < 0 || sx >= w as isize {
                        continue;
                    }
                    let v = src[sy as usize * w + sx as usize];
                    if v > best {
                        best = v;
                    }
                }
            }
            out[y * w + x] = best;
        }
    }
    out
}

/// Evaluates the eye offset `(dx, dy)` in SVG units and `(scale_l, scale_r)`
/// blink scales for the given animation time `elapsed_ms`.
fn eye_motion(mode: MascotMode, elapsed_ms: f32) -> (f32, f32, f32, f32) {
    let ease_io = Easing::EaseInOut;
    let follow_ease = Easing::cubic_bezier(0.45, 0.0, 0.55, 1.0).expect("valid cubic bezier");

    // Blink runs on a 7s cycle for all phases (left eye blinks once, right eye
    // blinks + winks near the end).
    let bt = (elapsed_ms % 7000.0) / 7000.0;
    let blink_l = if (0.16..=0.185).contains(&bt) {
        let u = ease_io.sample((bt - 0.16) / 0.025);
        1.0 - 0.9 * u
    } else if bt > 0.185 && bt <= 0.21 {
        let u = ease_io.sample((bt - 0.185) / 0.025);
        0.1 + 0.9 * u
    } else {
        1.0
    };
    let blink_r = if (0.84..0.87).contains(&bt) {
        let u = ease_io.sample((bt - 0.84) / 0.03);
        1.0 - 0.9 * u
    } else if (0.87..=0.90).contains(&bt) {
        0.1
    } else if bt > 0.90 && bt <= 0.93 {
        let u = ease_io.sample((bt - 0.90) / 0.03);
        0.1 + 0.9 * u
    } else {
        blink_l
    };

    let (dx, dy) = match mode {
        MascotMode::Reading => {
            // 1.4s ease-in-out: (-11, 1) -> (11, 1) -> (-11, 1)
            let p = (elapsed_ms % 1400.0) / 1400.0;
            let u = if p < 0.5 {
                ease_io.sample(p * 2.0)
            } else {
                1.0 - ease_io.sample((p - 0.5) * 2.0)
            };
            (-11.0 + 22.0 * u, 1.0)
        }
        MascotMode::Writing => {
            // 1.9s cubic-bezier(0.45,0,0.55,1): 0% (-10,5), 82% (10,5), 100% (-10,5)
            let p = (elapsed_ms % 1900.0) / 1900.0;
            let u = if p < 0.82 {
                follow_ease.sample(p / 0.82)
            } else {
                1.0 - follow_ease.sample((p - 0.82) / 0.18)
            };
            (-10.0 + 20.0 * u, 5.0)
        }
        MascotMode::Idle => {
            // 7s ease-in-out look cycle
            if bt <= 0.26 || bt >= 0.68 {
                (0.0, 0.0)
            } else if bt < 0.32 {
                let u = ease_io.sample((bt - 0.26) / 0.06);
                (-12.0 * u, 1.0 * u)
            } else if bt <= 0.44 {
                (-12.0, 1.0)
            } else if bt < 0.50 {
                let u = ease_io.sample((bt - 0.44) / 0.06);
                (-12.0 + 24.0 * u, 1.0 - 3.0 * u)
            } else if bt <= 0.62 {
                (12.0, -2.0)
            } else {
                let u = ease_io.sample((bt - 0.62) / 0.06);
                (12.0 * (1.0 - u), -2.0 * (1.0 - u))
            }
        }
    };

    (dx, dy, blink_l, blink_r)
}

/// Renders the 27×24px blue cloud mascot with animated eyes.
pub(crate) fn mascot_el(dark: bool, blue: Hsla, mode: MascotMode, elapsed_ms: f32) -> AnyElement {
    let image = mascot_body_image(dark, blue);
    let (dx, dy, scale_l, scale_r) = eye_motion(mode, elapsed_ms);
    let eye_top = hex(0xffffff);
    let eye_bottom = hex(0xd6edff);
    let mut eye_shade = blue;
    eye_shade.a *= 0.22;

    div()
        .flex_none()
        .w(MASCOT_W)
        .h(MASCOT_H)
        .ml(px(-2.))
        .mr(px(-1.))
        .my(px(-3.))
        .child(
            canvas(
                move |_, _, _| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                    let _ = window.paint_image(
                        bounds,
                        bounds,
                        Corners::all(px(0.)),
                        image.clone(),
                        0,
                        false,
                    );

                    // Map SVG viewBox(30, 40, 180, 160) -> bounds
                    let sx = bounds.size.width / 180.0;
                    let sy = bounds.size.height / 160.0;

                    for (svg_x, sy_scale) in [(96.5f32, scale_l), (127.5f32, scale_r)] {
                        let cx = svg_x + 9.0 + dx;
                        let cy = 106.0 + 15.5 + dy;
                        let h_svg = 31.0 * sy_scale;
                        let x0 = cx - 9.0;
                        let y0 = cy - h_svg * 0.5;
                        let w = sx * 18.0;
                        let h = sy * h_svg;
                        let rx = (w * 0.5).min(h * 0.5);
                        let eye_bounds = Bounds::new(
                            point(
                                bounds.origin.x + sx * (x0 - 30.0),
                                bounds.origin.y + sy * (y0 - 40.0),
                            ),
                            size(w, h),
                        );
                        window.paint_quad(quad(
                            eye_bounds,
                            Corners::all(rx),
                            linear_gradient(
                                180.,
                                linear_color_stop(eye_top, 0.),
                                linear_color_stop(eye_bottom, 1.),
                            ),
                            Edges::all(px(0.5)),
                            eye_shade,
                            BorderStyle::Solid,
                        ));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Built-in 16×16 brand favicons matching the demo sources in `ai-answer.tsx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceBrand {
    Notion,
    Slack,
    Wikipedia,
    Google,
    Airbnb,
    Booking,
}

pub(crate) fn brand_favicon_el(brand: SourceBrand, ring: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(FAVICON_SIZE)
        .h(FAVICON_SIZE)
        .rounded(px(4.))
        .overflow_hidden()
        .bg(hex(0xffffff))
        .shadow(vec![gpui_kit::BoxShadow {
            color: ring,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        }])
        .child(
            canvas(
                move |_, _, _| (),
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                    paint_brand(brand, bounds, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint_brand(brand: SourceBrand, b: Bounds<Pixels>, window: &mut Window) {
    let ox = b.origin.x;
    let oy = b.origin.y;
    let w = b.size.width;
    let h = b.size.height;
    let pt = |x: f32, y: f32| point(ox + w * x, oy + h * y);
    let sw = |v: f32| w * v;

    match brand {
        SourceBrand::Notion => {
            // Crisp Notion cube + "N" silhouette on white
            let pad = 0.14;
            let box_b = Bounds::new(pt(pad, pad), size(w * (1. - 2. * pad), h * (1. - 2. * pad)));
            window.paint_quad(quad(
                box_b,
                Corners::all(w * 0.10),
                hex(0xffffff),
                Edges::all(sw(0.08)),
                hex(0x111111),
                BorderStyle::Solid,
            ));
            let mut pb = PathBuilder::stroke(sw(0.095));
            pb.move_to(pt(0.34, 0.72));
            pb.line_to(pt(0.34, 0.31));
            pb.line_to(pt(0.66, 0.72));
            pb.line_to(pt(0.66, 0.31));
            if let Ok(path) = pb.build() {
                window.paint_path(path, hex(0x111111));
            }
        }
        SourceBrand::Slack => {
            // Four-color Slack hash marks (cyan, green, amber, pink)
            let mut pill = |x: f32, y: f32, pw: f32, ph: f32, col: u32| {
                let pb = Bounds::new(pt(x, y), size(w * pw, h * ph));
                let r = (w * pw).min(h * ph) * 0.5;
                window.paint_quad(quad(
                    pb,
                    Corners::all(r),
                    hex(col),
                    Edges::all(px(0.)),
                    Hsla::transparent_black(),
                    BorderStyle::Solid,
                ));
            };
            // Top-left blue
            pill(0.18, 0.35, 0.28, 0.13, 0x36c5f0);
            pill(0.34, 0.18, 0.13, 0.13, 0x36c5f0);
            // Top-right green
            pill(0.53, 0.18, 0.13, 0.28, 0x2eb67d);
            pill(0.69, 0.34, 0.13, 0.13, 0x2eb67d);
            // Bottom-left pink
            pill(0.34, 0.54, 0.13, 0.28, 0xe01e5a);
            pill(0.18, 0.53, 0.13, 0.13, 0xe01e5a);
            // Bottom-right amber
            pill(0.54, 0.53, 0.28, 0.13, 0xecb22e);
            pill(0.53, 0.69, 0.13, 0.13, 0xecb22e);
        }
        SourceBrand::Wikipedia => {
            // Interlaced serif "W" mark
            let mut pb = PathBuilder::stroke(sw(0.085));
            pb.move_to(pt(0.18, 0.28));
            pb.line_to(pt(0.35, 0.74));
            pb.line_to(pt(0.52, 0.28));
            pb.move_to(pt(0.48, 0.28));
            pb.line_to(pt(0.65, 0.74));
            pb.line_to(pt(0.82, 0.28));
            if let Ok(path) = pb.build() {
                window.paint_path(path, hex(0x111111));
            }
        }
        SourceBrand::Google => {
            // Four-quadrant Google "G" ring + horizontal bar
            let cx = 0.5;
            let cy = 0.5;
            let r = 0.28;
            let stroke = sw(0.125);
            let mut arc = |a0: f32, a1: f32, col: u32| {
                let mut pb = PathBuilder::stroke(stroke);
                let steps = 12;
                for i in 0..=steps {
                    let t = a0 + (a1 - a0) * (i as f32 / steps as f32);
                    let p = pt(cx + r * t.cos(), cy + r * t.sin());
                    if i == 0 {
                        pb.move_to(p);
                    } else {
                        pb.line_to(p);
                    }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, hex(col));
                }
            };
            use std::f32::consts::PI;
            arc(-0.22 * PI, -0.82 * PI, 0xea4335); // red top
            arc(-0.82 * PI, -1.20 * PI, 0xfbbc05); // yellow left
            arc(0.80 * PI, 0.22 * PI, 0x34a853); // green bottom
            arc(0.22 * PI, -0.04 * PI, 0x4285f4); // blue right
            // Blue crossbar
            let bar = Bounds::new(pt(0.50, 0.44), size(w * 0.32, h * 0.12));
            window.paint_quad(quad(
                bar,
                Corners::all(px(0.)),
                hex(0x4285f4),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
        }
        SourceBrand::Airbnb => {
            // Coral Bélo loop
            let mut pb = PathBuilder::stroke(sw(0.085));
            pb.move_to(pt(0.50, 0.20));
            pb.cubic_bezier_to(pt(0.24, 0.66), pt(0.36, 0.36), pt(0.20, 0.56));
            pb.cubic_bezier_to(pt(0.50, 0.68), pt(0.28, 0.80), pt(0.42, 0.78));
            pb.cubic_bezier_to(pt(0.76, 0.66), pt(0.58, 0.78), pt(0.72, 0.80));
            pb.cubic_bezier_to(pt(0.50, 0.20), pt(0.80, 0.56), pt(0.64, 0.36));
            if let Ok(path) = pb.build() {
                window.paint_path(path, hex(0xe0565b));
            }
            let dot = Bounds::new(pt(0.43, 0.48), size(w * 0.14, h * 0.16));
            window.paint_quad(quad(
                dot,
                Corners::all(w * 0.08),
                Hsla::transparent_black(),
                Edges::all(sw(0.07)),
                hex(0xe0565b),
                BorderStyle::Solid,
            ));
        }
        SourceBrand::Booking => {
            // Deep blue Booking.com square with white "B."
            window.paint_quad(quad(
                b,
                Corners::all(px(0.)),
                hex(0x003a9a),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
            let mut pb = PathBuilder::stroke(sw(0.11));
            pb.move_to(pt(0.32, 0.28));
            pb.line_to(pt(0.32, 0.72));
            pb.move_to(pt(0.32, 0.28));
            pb.line_to(pt(0.48, 0.28));
            pb.cubic_bezier_to(pt(0.48, 0.49), pt(0.60, 0.28), pt(0.60, 0.49));
            pb.line_to(pt(0.32, 0.49));
            pb.move_to(pt(0.49, 0.49));
            pb.cubic_bezier_to(pt(0.49, 0.72), pt(0.64, 0.49), pt(0.64, 0.72));
            pb.line_to(pt(0.32, 0.72));
            if let Ok(path) = pb.build() {
                window.paint_path(path, rgba(255, 255, 255, 0.98));
            }
            let dot = Bounds::new(pt(0.68, 0.64), size(w * 0.11, h * 0.11));
            window.paint_quad(quad(
                dot,
                Corners::all(w * 0.06),
                hex(0x00aaff),
                Edges::all(px(0.)),
                Hsla::transparent_black(),
                BorderStyle::Solid,
            ));
        }
    }
}

//! Geometry, color tokens, shadows, binary-partition treemap layout, token
//! formatting, diagonal hatch, dashed outline, and vector glyphs for
//! riff-uiux `ContextMap`.

use std::collections::HashMap;
use std::f32::consts::{SQRT_2, TAU};

use gpui_kit::{
    Bounds, BoxShadow, Hsla, PathBuilder, Pixels, Point, SharedString, Window, point, px,
};

use crate::paint::{hex, mix, paint_circle, rgba};
use crate::theme::{RiffTheme, css_shadow};

use super::ContextKind;

pub(crate) const AREA_HEIGHT_WIDE: f32 = 280.0;
pub(crate) const AREA_HEIGHT_NARROW: f32 = 240.0;
pub(crate) const NARROW_BP: f32 = 480.0;
pub(crate) const AREA_PAD: f32 = 3.0;
pub(crate) const TILE_GAP: f32 = 3.0;
pub(crate) const MENU_WIDTH: f32 = 268.0;
pub(crate) const SPINNER_PERIOD_MS: f32 = 800.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct KindPalette {
    pub bg: Hsla,
    pub edge: Hsla,
    pub ink: Hsla,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub strong: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub accent: Hsla,
    pub hover: Hsla,
    pub high: Hsla,
    pub high_bg: Hsla,
    pub full: Hsla,
    pub full_bg: Hsla,
    pub free_edge: Hsla,
    pub free_hatch: Hsla,
    pub kinds: [KindPalette; 7],
    pub area_shadow: Vec<BoxShadow>,
    pub pill_shadow: Vec<BoxShadow>,
    pub pop_shadow: Vec<BoxShadow>,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        let ring = |color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        };

        if dark {
            Self {
                tray: hex(0x1a1a1c),
                panel: hex(0x232326),
                card: hex(0x2a2a2e),
                strong: hex(0xf5f5f5),
                ink: hex(0xf0f0f0),
                text: hex(0xa1a1a1),
                muted: hex(0x8a8a8a),
                faint: hex(0x5c5c5c),
                line: hex(0x2e2e31),
                accent: hex(0x4fb0fe),
                hover: rgba(255, 255, 255, 0.07),
                high: hex(0xffb35c),
                high_bg: hex(0x3a2712),
                full: hex(0xff8a7a),
                full_bg: hex(0x3d1e16),
                free_edge: hex(0x3a3a40),
                free_hatch: rgba(255, 255, 255, 0.04),
                kinds: [
                    // System
                    KindPalette {
                        bg: hex(0x2b2b2f),
                        edge: hex(0x3a3a40),
                        ink: hex(0xbdbdbd),
                    },
                    // Tools
                    KindPalette {
                        bg: hex(0x122f3b),
                        edge: hex(0x0a85b8),
                        ink: hex(0x5cc6ee),
                    },
                    // Memory
                    KindPalette {
                        bg: hex(0x38244a),
                        edge: hex(0x8a35d6),
                        ink: hex(0xd7bcf6),
                    },
                    // File
                    KindPalette {
                        bg: hex(0x1d364d),
                        edge: hex(0x0190fe),
                        ink: hex(0x8bcbfe),
                    },
                    // Chat
                    KindPalette {
                        bg: hex(0x312041),
                        edge: hex(0x714896),
                        ink: hex(0xd1b2f5),
                    },
                    // Result
                    KindPalette {
                        bg: hex(0x3a2712),
                        edge: hex(0xb25e00),
                        ink: hex(0xffb35c),
                    },
                    // Summary
                    KindPalette {
                        bg: hex(0x153222),
                        edge: hex(0x1e8a4f),
                        ink: hex(0x5fc88a),
                    },
                ],
                area_shadow: vec![
                    ring(rgba(255, 255, 255, 0.07)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.4)),
                ],
                pill_shadow: vec![
                    ring(rgba(255, 255, 255, 0.08)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3)),
                ],
                pop_shadow: vec![
                    ring(rgba(255, 255, 255, 0.10)),
                    css_shadow(12., 32., -8., rgba(0, 0, 0, 0.6)),
                ],
            }
        } else {
            Self {
                tray: hex(0xf0f0f0),
                panel: hex(0xffffff),
                card: hex(0xffffff),
                strong: hex(0x171717),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line: hex(0xececec),
                accent: hex(0x4fb0fe),
                hover: rgba(0, 0, 0, 0.05),
                high: hex(0xb25e00),
                high_bg: hex(0xffecd6),
                full: hex(0xc4320a),
                full_bg: hex(0xfde3df),
                free_edge: hex(0xd6d6d6),
                free_hatch: rgba(0, 0, 0, 0.035),
                kinds: [
                    // System
                    KindPalette {
                        bg: hex(0xf3f3f3),
                        edge: hex(0xe1e1e1),
                        ink: hex(0x5c5c5c),
                    },
                    // Tools
                    KindPalette {
                        bg: hex(0xe2f3f9),
                        edge: hex(0xa6d7ea),
                        ink: hex(0x08658c),
                    },
                    // Memory
                    KindPalette {
                        bg: hex(0xf3ecfc),
                        edge: hex(0xd4bdf0),
                        ink: hex(0x8a35d6),
                    },
                    // File
                    KindPalette {
                        bg: hex(0xe6f3fd),
                        edge: hex(0xa9d3f5),
                        ink: hex(0x0190fe),
                    },
                    // Chat
                    KindPalette {
                        bg: hex(0xf1eafa),
                        edge: hex(0xb98af0),
                        ink: hex(0x8a35d6),
                    },
                    // Result
                    KindPalette {
                        bg: hex(0xffecd6),
                        edge: hex(0xffb35c),
                        ink: hex(0xb25e00),
                    },
                    // Summary
                    KindPalette {
                        bg: hex(0xddf2e6),
                        edge: hex(0x9fd9b7),
                        ink: hex(0x1e8a4f),
                    },
                ],
                area_shadow: vec![
                    ring(rgba(0, 0, 0, 0.06)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05)),
                ],
                pill_shadow: vec![
                    ring(rgba(0, 0, 0, 0.07)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.04)),
                ],
                pop_shadow: vec![
                    ring(rgba(0, 0, 0, 0.08)),
                    css_shadow(12., 32., -8., rgba(0, 0, 0, 0.16)),
                ],
            }
        }
    }

    pub fn kind(&self, kind: ContextKind) -> KindPalette {
        self.kinds[kind.index()]
    }

    pub fn desaturate(color: Hsla) -> Hsla {
        Hsla { s: 0.0, ..color }
    }

    pub fn dashed_summarized_color(ink: Hsla) -> Hsla {
        mix(Hsla::transparent_black(), ink, 0.55)
    }
}

/// Rectangle in local area pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Binary-partition treemap preserving item order, matching `g(items, rect, out)`
/// in `context-map.tsx`.
pub(crate) fn layout_treemap(
    items: &[(SharedString, f64)],
    rect: Rect,
) -> HashMap<SharedString, Rect> {
    let mut out = HashMap::with_capacity(items.len());
    partition(items, rect, &mut out);
    out
}

fn partition(items: &[(SharedString, f64)], rect: Rect, out: &mut HashMap<SharedString, Rect>) {
    if items.is_empty() {
        return;
    }
    if items.len() == 1 {
        out.insert(items[0].0.clone(), rect);
        return;
    }
    let total: f64 = items.iter().map(|(_, v)| *v).sum();
    let total = if total > 0.0 { total } else { 1.0 };
    let half = total * 0.5;
    let mut acc = 0.0;
    let mut split = 1usize;
    for (t, (_, val)) in items.iter().enumerate().take(items.len() - 1) {
        acc += *val;
        split = t + 1;
        if acc >= half {
            break;
        }
    }
    let ratio = (items[..split].iter().map(|(_, v)| *v).sum::<f64>() / total) as f32;
    let (first, second) = if rect.w >= rect.h {
        let w1 = rect.w * ratio;
        (
            Rect {
                x: rect.x,
                y: rect.y,
                w: w1,
                h: rect.h,
            },
            Rect {
                x: rect.x + w1,
                y: rect.y,
                w: rect.w - w1,
                h: rect.h,
            },
        )
    } else {
        let h1 = rect.h * ratio;
        (
            Rect {
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: h1,
            },
            Rect {
                x: rect.x,
                y: rect.y + h1,
                w: rect.w,
                h: rect.h - h1,
            },
        )
    };
    partition(&items[..split], first, out);
    partition(&items[split..], second, out);
}

/// Formats token counts matching `f(n)` in `context-map.tsx`:
/// `>= 999_500` => `"{:.1}M"` (or `"{:.0}M"` if `>= 9_950_000`, trimming `.0`);
/// `>= 100_000` => `"{round(n/1000)}k"`;
/// `>= 1_000` => `"{:.1}k"` trimming `.0`;
/// else `"{round(n)}"`.
pub fn format_tokens(n: f64) -> String {
    if !n.is_finite() || n <= 0.0 {
        return "0".to_owned();
    }
    let trim1 = |v: f64| -> String {
        let s = format!("{v:.1}");
        s.strip_suffix(".0").unwrap_or(&s).to_owned()
    };
    if n >= 999_500.0 {
        if n >= 9_950_000.0 {
            format!("{}M", (n / 1_000_000.0).round() as u64)
        } else {
            format!("{}M", trim1(n / 1_000_000.0))
        }
    } else if n >= 100_000.0 {
        format!("{}k", (n / 1_000.0).round() as u64)
    } else if n >= 1_000.0 {
        format!("{}k", trim1(n / 1_000.0))
    } else {
        format!("{}", n.round() as u64)
    }
}

/// Paints 135° diagonal hatch lines spaced by `spacing` px inside a rounded
/// rectangle (`bounds`, corner radius `r`).
pub(crate) fn paint_diagonal_hatch(
    bounds: Bounds<Pixels>,
    radius: f32,
    spacing: f32,
    stroke_w: f32,
    color: Hsla,
    window: &mut Window,
) {
    let l = bounds.left().as_f32() + 1.0;
    let t = bounds.top().as_f32() + 1.0;
    let rt = bounds.right().as_f32() - 1.0;
    let bt = bounds.bottom().as_f32() - 1.0;
    let w = rt - l;
    let h = bt - t;
    if w <= 1.0 || h <= 1.0 {
        return;
    }
    let rad = (radius - 1.0).clamp(0.0, (w * 0.5).min(h * 0.5));
    let step = spacing * SQRT_2;

    // Lines run parallel to (+1, -1): x + y = c (perpendicular to 135deg axis)
    let c_min = l + t;
    let c_max = rt + bt;
    let mut c = c_min + step * 0.5;
    while c < c_max {
        // Intersect x + y = c with [l, rt] x [t, bt]:
        // y = c - x in [t, bt] => x in [c - bt, c - t]
        let mut x0 = l.max(c - bt);
        let mut x1 = rt.min(c - t);

        // Trim against top-left and bottom-right rounded corners
        if rad > 0.5 {
            let clip_corner = |cx: f32, cy: f32, keep_above_x: bool, x0: &mut f32, x1: &mut f32| {
                // Distance from (cx, cy) along x + y = c:
                // Substitute y = c - x into (x - cx)^2 + (c - x - cy)^2 = rad^2
                let d = c - cy;
                // 2x^2 - 2(cx + d)x + (cx^2 + d^2 - rad^2) = 0
                let mid = (cx + d) * 0.5;
                let diff = (cx - d) * 0.5;
                let disc = rad * rad * 0.5 - diff * diff;
                if disc <= 0.0 {
                    // Line misses the corner circle completely: check if it lies outside corner
                    let dist_corner = (c - (cx + cy)).abs();
                    if (keep_above_x && c < cx + cy && dist_corner > 0.0)
                        || (!keep_above_x && c > cx + cy && dist_corner > 0.0)
                    {
                        *x1 = *x0;
                    }
                    return;
                }
                let root = disc.sqrt();
                let ra = mid - root;
                let rb = mid + root;
                if keep_above_x {
                    // Top-left corner: points with x < cx and y < cy must lie inside circle
                    if c < cx + cy {
                        *x0 = (*x0).max(ra);
                        *x1 = (*x1).min(rb);
                    }
                } else if c > cx + cy {
                    *x0 = (*x0).max(ra);
                    *x1 = (*x1).min(rb);
                }
            };
            clip_corner(l + rad, t + rad, true, &mut x0, &mut x1);
            clip_corner(rt - rad, bt - rad, false, &mut x0, &mut x1);
        }

        if x1 - x0 > 0.5 {
            let y0 = c - x0;
            let y1 = c - x1;
            let mut pb = PathBuilder::stroke(px(stroke_w));
            pb.move_to(point(px(x0), px(y0)));
            pb.line_to(point(px(x1), px(y1)));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        }
        c += step;
    }
}

/// Paints a dashed inset rounded-rectangle outline around `bounds`.
pub(crate) fn paint_dashed_rounded_rect(
    bounds: Bounds<Pixels>,
    radius: f32,
    stroke_w: f32,
    dash_len: f32,
    gap_len: f32,
    color: Hsla,
    window: &mut Window,
) {
    let inset = stroke_w * 0.5 + 0.25;
    let l = bounds.left().as_f32() + inset;
    let t = bounds.top().as_f32() + inset;
    let rt = bounds.right().as_f32() - inset;
    let bt = bounds.bottom().as_f32() - inset;
    let w = rt - l;
    let h = bt - t;
    if w <= 2.0 || h <= 2.0 {
        return;
    }
    let r = (radius - inset).clamp(0.0, (w * 0.5).min(h * 0.5));

    // Sample rounded rectangle perimeter clockwise
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity(40);
    let arc_steps = 6usize;
    let mut add_arc = |cx: f32, cy: f32, start_a: f32, end_a: f32| {
        if r <= 0.25 {
            pts.push((cx, cy));
            return;
        }
        for i in 0..=arc_steps {
            let a = start_a + (end_a - start_a) * (i as f32 / arc_steps as f32);
            pts.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    };
    let half_pi = std::f32::consts::FRAC_PI_2;
    add_arc(rt - r, t + r, -half_pi, 0.0);
    add_arc(rt - r, bt - r, 0.0, half_pi);
    add_arc(l + r, bt - r, half_pi, std::f32::consts::PI);
    add_arc(l + r, t + r, std::f32::consts::PI, 3.0 * half_pi);
    if let Some(&first) = pts.first() {
        pts.push(first);
    }

    let mut cum = vec![0.0f32; pts.len()];
    for i in 1..pts.len() {
        let dx = pts[i].0 - pts[i - 1].0;
        let dy = pts[i].1 - pts[i - 1].1;
        cum[i] = cum[i - 1] + dx.hypot(dy);
    }
    let total = *cum.last().unwrap_or(&0.0);
    if total <= 1.0 {
        return;
    }

    let eval_at = |s: f32| -> (f32, f32) {
        let s = s.clamp(0.0, total);
        let idx = cum.partition_point(|&v| v < s).saturating_sub(1);
        let next = (idx + 1).min(pts.len() - 1);
        let span = (cum[next] - cum[idx]).max(1e-6);
        let frac = ((s - cum[idx]) / span).clamp(0.0, 1.0);
        (
            pts[idx].0 + (pts[next].0 - pts[idx].0) * frac,
            pts[idx].1 + (pts[next].1 - pts[idx].1) * frac,
        )
    };

    let period = dash_len + gap_len;
    let mut pos = 0.0f32;
    while pos < total {
        let end = (pos + dash_len).min(total);
        let sub = 5usize;
        let mut pb = PathBuilder::stroke(px(stroke_w));
        for k in 0..=sub {
            let s = pos + (end - pos) * (k as f32 / sub as f32);
            let (x, y) = eval_at(s);
            let pt = point(px(x), px(y));
            if k == 0 {
                pb.move_to(pt);
            } else {
                pb.line_to(pt);
            }
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
        pos += period;
    }
}

/// Paints the 8-spoke rotating compacting spinner inside `bounds` (`12×12`).
pub(crate) fn paint_spoke_spinner(
    bounds: Bounds<Pixels>,
    color: Hsla,
    phase: f32,
    window: &mut Window,
) {
    let cx = bounds.center().x.as_f32();
    let cy = bounds.center().y.as_f32();
    let s = bounds.size.width.as_f32() / 12.0;
    let r_in = 2.6 * s;
    let r_out = 5.1 * s;
    let sw = px(1.3 * s);
    let step_offset = (phase * 8.0).floor() as i32;

    for i in 0..8i32 {
        let angle = (i as f32 / 8.0) * TAU;
        let rel = ((i - step_offset).rem_euclid(8)) as f32 / 7.0;
        let alpha = color.a * (0.22 + 0.78 * rel);
        let c = Hsla { a: alpha, ..color };
        let (sin_a, cos_a) = angle.sin_cos();
        let p0 = point(px(cx + r_in * cos_a), px(cy + r_in * sin_a));
        let p1 = point(px(cx + r_out * cos_a), px(cy + r_out * sin_a));
        let mut pb = PathBuilder::stroke(sw);
        pb.move_to(p0);
        pb.line_to(p1);
        if let Ok(path) = pb.build() {
            window.paint_path(path, c);
        }
        let cap = sw * 0.5;
        paint_circle(p0, cap, c, window);
        paint_circle(p1, cap, c, window);
    }
}

/// Paints the squeeze-inward arrows glyph inside the 18×18 summarized badge.
pub(crate) fn paint_squeeze_arrows(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 12.0;
    let p = |x: f32, y: f32| bounds.origin + point(px(x * s), px(y * s));
    let sw = px(1.25 * s);

    // Top-right arrow pointing inward toward center
    let mut a1 = PathBuilder::stroke(sw);
    a1.move_to(p(9.8, 2.2));
    a1.line_to(p(6.8, 5.2));
    a1.move_to(p(6.8, 2.6));
    a1.line_to(p(6.8, 5.2));
    a1.line_to(p(9.4, 5.2));
    if let Ok(path) = a1.build() {
        window.paint_path(path, color);
    }

    // Bottom-left arrow pointing inward toward center
    let mut a2 = PathBuilder::stroke(sw);
    a2.move_to(p(2.2, 9.8));
    a2.line_to(p(5.2, 6.8));
    a2.move_to(p(5.2, 9.4));
    a2.line_to(p(5.2, 6.8));
    a2.line_to(p(2.6, 6.8));
    if let Ok(path) = a2.build() {
        window.paint_path(path, color);
    }
}

/// Paints a small downward/upward chevron inside `bounds`.
pub(crate) fn paint_chevron(bounds: Bounds<Pixels>, open: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 12.0;
    let p = |x: f32, y: f32| -> Point<Pixels> {
        let (rx, ry) = if open { (12.0 - x, 12.0 - y) } else { (x, y) };
        bounds.origin + point(px(rx * s), px(ry * s))
    };
    let mut pb = PathBuilder::stroke(px(1.4 * s));
    pb.move_to(p(3.0, 4.5));
    pb.line_to(p(6.0, 7.5));
    pb.line_to(p(9.0, 4.5));
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Paints a small checkmark inside `bounds` (`14×14`).
pub(crate) fn paint_check(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 14.0;
    let p = |x: f32, y: f32| bounds.origin + point(px(x * s), px(y * s));
    let mut pb = PathBuilder::stroke(px(1.6 * s));
    pb.move_to(p(3.2, 7.2));
    pb.line_to(p(5.7, 9.7));
    pb.line_to(p(10.8, 4.4));
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

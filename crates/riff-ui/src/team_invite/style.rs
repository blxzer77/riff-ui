//! Geometry, 4.4s choreography keyframes, dashed/solid SVG curve rasterizer,
//! and pre-rendered rotated pointer cursor for riff-uiux `TeamInvite`.

use std::fmt::Write as _;
use std::sync::{Arc, OnceLock};

use gpui_kit::base::Easing;
use gpui_kit::{BoxShadow, Hsla, RenderImage, point, px};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Command, Fill, Join, Mask, Origin, PathData, Stroke, Style, Transform};

use crate::map_render::gaussian_blur_alpha;
use crate::paint::{hex, rgba};
use crate::theme::{RiffTheme, css_shadow};

pub(crate) const VIEW_W: f32 = 600.0;
pub(crate) const VIEW_H: f32 = 400.0;
pub(crate) const CYCLE_MS: f32 = 4400.0;

pub(crate) const NODE_A_CENTER: (f32, f32) = (120.0, 159.0);
pub(crate) const NODE_B_CENTER: (f32, f32) = (300.0, 105.0);
pub(crate) const NODE_C_START: (f32, f32) = (456.0, 281.0);
pub(crate) const NODE_C_DELTA: (f32, f32) = (-166.0, -36.0);
pub(crate) const SLOT_CENTER: (f32, f32) = (290.0, 245.0);
pub(crate) const SLOT_RADIUS: f32 = 40.0;
pub(crate) const NODE_SIZE: f32 = 84.0;
pub(crate) const NODE_PAD: f32 = 5.0;

const PATH_CONNECTED: &str = "M162 159C214 159 222 105 258 105";
const PATH_INVITE: &str = "M162 159C214 165 214 245 248 245";

const CURSOR_PATH: &str = "M13.92 4.07c1.69.66 3.03 1.18 3.94 1.68.46.25.87.53 1.16.86.31.35.51.79.48 1.29-.03.51-.27.92-.62 1.23-.33.3-.77.53-1.25.74-.96.4-2.36.78-4.12 1.26-.56.15-.98.27-1.26.37-.26.1-.38.18-.47.27-.09.09-.17.21-.27.47-.1.28-.22.7-.37 1.26-.48 1.76-.86 3.16-1.26 4.12-.2.49-.44.93-.74 1.25-.32.35-.72.6-1.23.62-.51.03-.94-.17-1.29-.48-.33-.29-.61-.7-.86-1.16-.5-.91-1.02-2.25-1.68-3.94L1.66 7.76C.96 5.99.41 4.59.16 3.51-.09 2.44-.12 1.39.63.63 1.39-.12 2.44-.09 3.51.16c1.08.25 2.48.8 4.25 1.5l6.16 2.41Z";
const CURSOR_VB_X: f32 = -2.186;
const CURSOR_VB_Y: f32 = -0.256;
const CURSOR_VB_W: f32 = 18.514;
const CURSOR_VB_H: f32 = 22.277;
pub(crate) const CURSOR_W_U: f32 = 40.0;
pub(crate) const CURSOR_H_U: f32 = 48.13;
pub(crate) const CURSOR_OFFSET_X_U: f32 = 11.28;
pub(crate) const CURSOR_OFFSET_Y_U: f32 = 13.45;
pub(crate) const CURSOR_SHADOW_PAD_U: f32 = 12.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub line: Hsla,
    pub plus: Hsla,
    pub node_bg: Hsla,
    pub node_ring: Hsla,
    pub dot_border: Hsla,
    pub dot_fill: Hsla,
    pub dot_halo: Hsla,
    pub fallback_bg: Hsla,
    pub fallback_ink: Hsla,
    pub dark: bool,
}

impl Look {
    pub fn resolve(theme: &RiffTheme) -> Self {
        let dark = theme.mode.is_dark();
        if dark {
            Self {
                line: rgba(255, 255, 255, 0.14),
                plus: hex(0x5c5c61),
                node_bg: hex(0x232326),
                node_ring: rgba(255, 255, 255, 0.08),
                dot_border: hex(0x24392c),
                dot_fill: hex(0x3fd17a),
                dot_halo: rgba(63, 209, 122, 0.12),
                fallback_bg: hex(0x2e2e32),
                fallback_ink: hex(0xa1a1a6),
                dark,
            }
        } else {
            Self {
                line: hex(0xe4e7ec),
                plus: hex(0xc4c4c4),
                node_bg: hex(0xffffff),
                node_ring: rgba(10, 10, 10, 0.06),
                dot_border: hex(0xe2f6e9),
                dot_fill: hex(0x34c46a),
                dot_halo: rgba(52, 196, 106, 0.10),
                fallback_bg: hex(0xefeff2),
                fallback_ink: hex(0x525252),
                dark,
            }
        }
    }

    pub fn node_shadows(&self, u: f32, lift: f32) -> Vec<BoxShadow> {
        let lift = lift.clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * lift;
        let (a1, a2) = if self.dark {
            (lerp(0.40, 0.55), lerp(0.30, 0.42))
        } else {
            (lerp(0.07, 0.13), lerp(0.05, 0.08))
        };
        let y1 = lerp(10.0, 18.0) * u;
        let b1 = lerp(24.0, 34.0) * u;
        let y2 = lerp(2.0, 4.0) * u;
        let b2 = lerp(5.0, 10.0) * u;
        vec![
            css_shadow(y1, b1, 0.0, rgba(0, 0, 0, a1)),
            css_shadow(y2, b2, 0.0, rgba(0, 0, 0, a2)),
            BoxShadow {
                color: self.node_ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.0 * u),
                inset: true,
            },
        ]
    }
}

/// Instantaneous animated state of all 7 elements at a point in the 4.4s loop.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TimelineFrame {
    pub open_dash_opacity: f32,
    pub joined_draw: f32,
    pub joined_opacity: f32,
    pub slot_opacity: f32,
    pub slot_scale: f32,
    pub node_c_x: f32,
    pub node_c_y: f32,
    pub node_c_lift: f32,
    pub node_c_dot_scale: f32,
    pub cursor_opacity: f32,
}

fn drag_ease() -> Easing {
    Easing::cubic_bezier(0.7, 0.0, 0.25, 1.0).expect("valid drag bezier")
}

/// Evaluates the 4.4s choreography at `elapsed_ms` (or returns the settled
/// joined state when `reduce_motion` is true).
pub(crate) fn sample_timeline(elapsed_ms: f32, reduce_motion: bool) -> TimelineFrame {
    if reduce_motion {
        return TimelineFrame {
            open_dash_opacity: 0.0,
            joined_draw: 1.0,
            joined_opacity: 1.0,
            slot_opacity: 0.0,
            slot_scale: 1.12,
            node_c_x: NODE_C_START.0 + NODE_C_DELTA.0,
            node_c_y: NODE_C_START.1 + NODE_C_DELTA.1,
            node_c_lift: 0.0,
            node_c_dot_scale: 1.0,
            cursor_opacity: 0.0,
        };
    }

    let p = (elapsed_ms / CYCLE_MS).rem_euclid(1.0);

    // 1. Open invite dashed curve: opacity 1 during 0..46%, fades to 0 by 50%, back to 1 by 100%
    let open_dash_opacity = if p <= 0.46 {
        1.0
    } else if p <= 0.50 {
        1.0 - (p - 0.46) / 0.04
    } else if p <= 0.94 {
        0.0
    } else {
        (p - 0.94) / 0.06
    };

    // 2. Joined solid curve: draws dashoffset 1->0 during 44%..54%, stays until 88%, fades out by 94%
    let joined_draw = if p < 0.44 {
        0.0
    } else if p <= 0.54 {
        Easing::EaseInOut.sample((p - 0.44) / 0.10)
    } else {
        1.0
    };
    let joined_opacity = if p < 0.44 {
        0.0
    } else if p <= 0.88 {
        1.0
    } else if p <= 0.94 {
        1.0 - (p - 0.88) / 0.06
    } else {
        0.0
    };

    // 3. Empty slot: visible 0..30%, fades to 0 + scales 1.12 by 42%, returns at 100%
    let (slot_opacity, slot_scale) = if p <= 0.30 {
        (1.0, 1.0)
    } else if p <= 0.42 {
        let t = Easing::EaseInOut.sample((p - 0.30) / 0.12);
        (1.0 - t, 1.0 + 0.12 * t)
    } else if p <= 0.92 {
        (0.0, 1.12)
    } else {
        let t = Easing::EaseInOut.sample((p - 0.92) / 0.08);
        (t, 1.12 - 0.12 * t)
    };

    // 4. Dragged Node C translation: moves by (-166, -36) during 16%..42% with cubic-bezier(0.7,0,0.25,1)
    let drag_t = if p <= 0.16 {
        0.0
    } else if p <= 0.42 {
        drag_ease().sample((p - 0.16) / 0.26)
    } else if p <= 0.90 {
        1.0
    } else {
        1.0 - Easing::EaseInOut.sample((p - 0.90) / 0.10)
    };
    let node_c_x = NODE_C_START.0 + NODE_C_DELTA.0 * drag_t;
    let node_c_y = NODE_C_START.1 + NODE_C_DELTA.1 * drag_t;

    // 5. Dragged Node C lift (scale 1.07 + lift shadow) during 16%..40%
    let node_c_lift = if p <= 0.16 {
        0.0
    } else if p <= 0.22 {
        Easing::EaseInOut.sample((p - 0.16) / 0.06)
    } else if p <= 0.36 {
        1.0
    } else if p <= 0.40 {
        1.0 - Easing::EaseInOut.sample((p - 0.36) / 0.04)
    } else {
        0.0
    };

    // 6. Node C green online dot: scale 0 until 48%, 1.25 at 52%, 1.0 at 56%..88%, resets by 94%
    let node_c_dot_scale = if p <= 0.48 {
        0.0
    } else if p <= 0.52 {
        1.25 * Easing::EaseInOut.sample((p - 0.48) / 0.04)
    } else if p <= 0.56 {
        1.25 - 0.25 * Easing::EaseInOut.sample((p - 0.52) / 0.04)
    } else if p <= 0.88 {
        1.0
    } else if p <= 0.94 {
        1.0 - (p - 0.88) / 0.06
    } else {
        0.0
    };

    // 7. Pointer cursor: visible while grabbing/dragging (0..44%), fades out by 50%, returns by 100%
    let cursor_opacity = if p <= 0.44 {
        1.0
    } else if p <= 0.50 {
        1.0 - (p - 0.44) / 0.06
    } else if p <= 0.94 {
        0.0
    } else {
        (p - 0.94) / 0.06
    };

    TimelineFrame {
        open_dash_opacity,
        joined_draw,
        joined_opacity,
        slot_opacity,
        slot_scale,
        node_c_x,
        node_c_y,
        node_c_lift,
        node_c_dot_scale,
        cursor_opacity,
    }
}

/// Exact arc-length of `PATH_INVITE` (`M162 159C214 165 214 245 248 245`).
fn invite_curve_length() -> f32 {
    static LEN: OnceLock<f32> = OnceLock::new();
    *LEN.get_or_init(|| {
        let (x0, y0) = (162.0f32, 159.0f32);
        let (x1, y1) = (214.0f32, 165.0f32);
        let (x2, y2) = (214.0f32, 245.0f32);
        let (x3, y3) = (248.0f32, 245.0f32);
        let steps = 64usize;
        let mut total = 0.0f32;
        let mut px = x0;
        let mut py = y0;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let mt = 1.0 - t;
            let nx =
                mt * mt * mt * x0 + 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t * x3;
            let ny =
                mt * mt * mt * y0 + 3.0 * mt * mt * t * y1 + 3.0 * mt * t * t * y2 + t * t * t * y3;
            total += (nx - px).hypot(ny - py);
            px = nx;
            py = ny;
        }
        total
    })
}

fn hsla_to_rgba(c: Hsla) -> [f32; 4] {
    let r = c.to_rgb();
    [r.r, r.g, r.b, r.a]
}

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

fn pm_to_render_image(pm: &[[f32; 4]], w: u32, h: u32) -> Arc<RenderImage> {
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
    let img = RgbaImage::from_raw(w, h, bgra).expect("exact BGRA size");
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

fn circle_svg_path(cx: f32, cy: f32, r: f32) -> String {
    let k = r * 0.552_284_8;
    format!(
        "M {:.3} {:.3} C {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} \
         C {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} \
         C {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} \
         C {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} Z",
        cx + r,
        cy,
        cx + r,
        cy + k,
        cx + k,
        cy + r,
        cx,
        cy + r,
        cx - k,
        cy + r,
        cx - r,
        cy + k,
        cx - r,
        cy,
        cx - r,
        cy - k,
        cx - k,
        cy - r,
        cx,
        cy - r,
        cx + k,
        cy - r,
        cx + r,
        cy - k,
        cx + r,
        cy,
    )
}

/// Rasterizes the `600 × 400` SVG connections and dashed empty slot layer.
pub(crate) fn render_lines_image(
    w: u32,
    h: u32,
    look: &Look,
    frame: &TimelineFrame,
) -> Arc<RenderImage> {
    let n = (w as usize) * (h as usize);
    let sx = w as f32 / VIEW_W;
    let sy = h as f32 / VIEW_H;
    let xform = Transform::scale(sx, sy);

    let mut pm = vec![[0.0f32; 4]; n];
    let mut tmp = vec![0u8; n];
    let line_c = hsla_to_rgba(look.line);
    let line_rgb = [line_c[0], line_c[1], line_c[2]];
    let plus_c = hsla_to_rgba(look.plus);
    let plus_rgb = [plus_c[0], plus_c[1], plus_c[2]];

    let mut paint_stroke = |path: &str, style: Style<'_>, rgb: [f32; 3], alpha: f32| {
        if alpha <= 1e-4 {
            return;
        }
        tmp.fill(0);
        Mask::new(path)
            .size(w, h)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(style)
            .render_into(&mut tmp, None);
        for (dst, &a) in pm.iter_mut().zip(tmp.iter()) {
            if a > 0 {
                over_pm(dst, rgb, (a as f32 / 255.0) * alpha);
            }
        }
    };

    // 1. Connected solid curve A -> B
    let mut solid_st = Stroke::new(2.4);
    solid_st.cap(Cap::Round).join(Join::Round);
    paint_stroke(PATH_CONNECTED, Style::Stroke(solid_st), line_rgb, line_c[3]);

    // 2. Open invite dashed curve A -> Slot
    if frame.open_dash_opacity > 1e-3 {
        let dashes = [6.0f32, 7.23f32];
        let mut dash_st = Stroke::new(2.4);
        dash_st.cap(Cap::Round).join(Join::Round).dash(&dashes, 0.0);
        paint_stroke(
            PATH_INVITE,
            Style::Stroke(dash_st),
            line_rgb,
            line_c[3] * frame.open_dash_opacity,
        );
    }

    // 3. Joined solid curve A -> Slot
    if frame.joined_opacity > 1e-3 && frame.joined_draw > 1e-3 {
        let total_len = invite_curve_length();
        let drawn = total_len * frame.joined_draw.clamp(0.0, 1.0);
        let dashes = [drawn, total_len * 2.0];
        let mut join_st = Stroke::new(2.4);
        join_st.cap(Cap::Round).join(Join::Round);
        if frame.joined_draw < 0.999 {
            join_st.dash(&dashes, 0.0);
        }
        paint_stroke(
            PATH_INVITE,
            Style::Stroke(join_st),
            line_rgb,
            line_c[3] * frame.joined_opacity,
        );
    }

    // 4. Empty slot (dashed circle r=40 + center plus)
    if frame.slot_opacity > 1e-3 {
        let s = frame.slot_scale;
        let circle_path = circle_svg_path(SLOT_CENTER.0, SLOT_CENTER.1, SLOT_RADIUS * s);
        let dashes = [6.0 * s, 7.23 * s];
        let mut slot_st = Stroke::new(2.4 * s);
        slot_st.cap(Cap::Round).dash(&dashes, 0.0);
        paint_stroke(
            &circle_path,
            Style::Stroke(slot_st),
            line_rgb,
            line_c[3] * frame.slot_opacity,
        );

        let arm = 11.0 * s;
        let plus_path = format!(
            "M {:.3} {:.3} L {:.3} {:.3} M {:.3} {:.3} L {:.3} {:.3}",
            SLOT_CENTER.0,
            SLOT_CENTER.1 - arm,
            SLOT_CENTER.0,
            SLOT_CENTER.1 + arm,
            SLOT_CENTER.0 - arm,
            SLOT_CENTER.1,
            SLOT_CENTER.0 + arm,
            SLOT_CENTER.1,
        );
        let mut plus_st = Stroke::new(1.8 * s);
        plus_st.cap(Cap::Round);
        paint_stroke(
            &plus_path,
            Style::Stroke(plus_st),
            plus_rgb,
            plus_c[3] * frame.slot_opacity,
        );
    }

    pm_to_render_image(&pm, w, h)
}

/// Builds the rotated SVG path string for the pointer cursor (`rotate(21.37)`).
fn rotated_cursor_path() -> String {
    let rad = 21.37_f32.to_radians();
    let (sin_a, cos_a) = rad.sin_cos();
    let rot = |x: f32, y: f32| (x * cos_a - y * sin_a, x * sin_a + y * cos_a);
    let mut out = String::with_capacity(CURSOR_PATH.len() * 2);
    for cmd in CURSOR_PATH.commands() {
        match cmd {
            Command::MoveTo(p) => {
                let (x, y) = rot(p.x, p.y);
                let _ = write!(out, "M {x:.4} {y:.4} ");
            }
            Command::LineTo(p) => {
                let (x, y) = rot(p.x, p.y);
                let _ = write!(out, "L {x:.4} {y:.4} ");
            }
            Command::QuadTo(c, p) => {
                let (cx, cy) = rot(c.x, c.y);
                let (x, y) = rot(p.x, p.y);
                let _ = write!(out, "Q {cx:.4} {cy:.4} {x:.4} {y:.4} ");
            }
            Command::CurveTo(c1, c2, p) => {
                let (x1, y1) = rot(c1.x, c1.y);
                let (x2, y2) = rot(c2.x, c2.y);
                let (x, y) = rot(p.x, p.y);
                let _ = write!(out, "C {x1:.4} {y1:.4} {x2:.4} {y2:.4} {x:.4} {y:.4} ");
            }
            Command::Close => {
                out.push_str("Z ");
            }
        }
    }
    out
}

/// Pre-rendered rotated pointer cursor with white `paint-order: stroke` (`1.7`),
/// `#141b34` fill, and `0 3u 7u rgba(0,0,0,0.16)` drop shadow, cached once.
pub(crate) fn cursor_image() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    IMG.get_or_init(|| {
        let px_per_u = 3.0f32;
        let total_w_u = CURSOR_W_U + 2.0 * CURSOR_SHADOW_PAD_U;
        let total_h_u = CURSOR_H_U + 2.0 * CURSOR_SHADOW_PAD_U;
        let w = (total_w_u * px_per_u).round() as u32;
        let h = (total_h_u * px_per_u).round() as u32;
        let n = (w as usize) * (h as usize);

        let sx = (CURSOR_W_U * px_per_u) / CURSOR_VB_W;
        let sy = (CURSOR_H_U * px_per_u) / CURSOR_VB_H;
        let dx = CURSOR_SHADOW_PAD_U * px_per_u - CURSOR_VB_X * sx;
        let dy = CURSOR_SHADOW_PAD_U * px_per_u - CURSOR_VB_Y * sy;
        let xform = Transform::scale(sx, sy).then(&Transform::translation(dx, dy));

        let path = rotated_cursor_path();

        let mut stroke_a = vec![0u8; n];
        let mut st = Stroke::new(1.7);
        st.cap(Cap::Round).join(Join::Round);
        Mask::new(path.as_str())
            .size(w, h)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Stroke(st))
            .render_into(&mut stroke_a, None);

        let mut fill_a = vec![0u8; n];
        Mask::new(path.as_str())
            .size(w, h)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut fill_a, None);

        // Drop shadow `0 3u 7u rgba(0,0,0,0.16)` (Gaussian sigma = 3.5u)
        let shadow_xform =
            Transform::scale(sx, sy).then(&Transform::translation(dx, dy + 3.0 * px_per_u));
        let mut shadow_stroke = vec![0u8; n];
        let mut sh_st = Stroke::new(1.7);
        sh_st.cap(Cap::Round).join(Join::Round);
        Mask::new(path.as_str())
            .size(w, h)
            .origin(Origin::TopLeft)
            .transform(Some(shadow_xform))
            .style(Style::Stroke(sh_st))
            .render_into(&mut shadow_stroke, None);
        let mut shadow_fill = vec![0u8; n];
        Mask::new(path.as_str())
            .size(w, h)
            .origin(Origin::TopLeft)
            .transform(Some(shadow_xform))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut shadow_fill, None);
        let shadow_union: Vec<u8> = shadow_stroke
            .iter()
            .zip(shadow_fill.iter())
            .map(|(&a, &b)| a.max(b))
            .collect();
        let shadow_blur = gaussian_blur_alpha(&shadow_union, w, h, 3.5 * px_per_u);

        let mut pm = vec![[0.0f32; 4]; n];
        let fill_rgb = [20.0 / 255.0, 27.0 / 255.0, 52.0 / 255.0]; // #141b34
        for i in 0..n {
            if shadow_blur[i] > 0 {
                over_pm(
                    &mut pm[i],
                    [0.0, 0.0, 0.0],
                    (shadow_blur[i] as f32 / 255.0) * 0.16,
                );
            }
            if stroke_a[i] > 0 {
                over_pm(&mut pm[i], [1.0, 1.0, 1.0], stroke_a[i] as f32 / 255.0);
            }
            if fill_a[i] > 0 {
                over_pm(&mut pm[i], fill_rgb, fill_a[i] as f32 / 255.0);
            }
        }

        pm_to_render_image(&pm, w, h)
    })
    .clone()
}

//! riff-uiux `IntegrationFlow`: integration pills rotating along a dashed
//! elliptical arc over a warm multi-blob coral cloud backdrop, each charging
//! and beaming its data into a central Data Analysis hub.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, BoxShadow, Corners, Edges, ElementId, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, PathBuilder, Pixels,
    RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, TestSupportExt as _, Window, canvas, div, img, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder as _, px, quad, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::paint::{Fill as PaintFill, Scale, mix, paint_box, parse_svg_path, rgba};
use crate::theme::{RiffTheme, css_shadow};
use style::{
    ART_TO_STAGE, ART_TOP_STAGE, ART_W, ASPECT_H_OVER_W, BADGE_ICON_SIZE, BADGE_SIZE,
    BLOB_DRIFT_PERIOD_SECS, BLOB_RAST_H, BLOB_RAST_W, BLOBS, BLOBS_LEFT, BLOBS_TOP,
    CLICKUP_BOTTOM_PATH, CLICKUP_TOP_PATH, DEFAULT_ITEM_TITLE, DEFAULT_WIDTH, FADE_BOTTOM_STAGE,
    FADE_H_STAGE, GITHUB_PATH, HUB_GAP, HUB_LEFT, HUB_PAD_R, HUB_SUBTITLE, HUB_TITLE, HUB_TOP,
    HUB_W, HUBSPOT_ORANGE, HUBSPOT_PATH, LINEAR_PATH, LINEAR_PURPLE, LINK_BEAM_W, LINK_H,
    LINK_LEFT, LINK_STATIC_X, LINK_TOP, LINK_W, Look, NOTION_PATH, OKTA_PATH, ORBIT_DASH,
    ORBIT_FADE_RADIUS, ORBIT_GAP, ORBIT_H, ORBIT_LEFT, ORBIT_STROKE_W, ORBIT_TOP, ORBIT_W, PHASES,
    PILL_BASE_LEFT, PILL_BASE_TOP, PILL_GAP, PILL_H, PILL_PAD_L, PILL_W, SLACK_BLUE, SLACK_GREEN,
    SLACK_RED, SLACK_VB_H, SLACK_VB_W, SLACK_YELLOW, SNOWFLAKE_BLUE, STAGE_H, STAGE_W,
    STRIPE_INDIGO, STRIPE_PATH, SUB_FS, SUB_LH, TITLE_FS, TITLE_LH, ZENDESK_PATHS, blob_kinematics,
    ease_in_out_cubic, evaluate_cycle, item_index_for_slot, sample_blob_falloff,
};
pub use style::{DEFAULT_LABEL, IntegrationFlowIcon};

/// One integration entry rotating along the dashed arc in [`IntegrationFlow`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrationFlowItem {
    pub name: SharedString,
    pub icon: IntegrationFlowIcon,
    pub title: Option<SharedString>,
    pub mono: bool,
}

impl IntegrationFlowItem {
    pub fn new(name: impl Into<SharedString>, icon: IntegrationFlowIcon) -> Self {
        Self {
            name: name.into(),
            icon,
            title: None,
            mono: icon.default_mono(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }
}

/// Returns the 5 default integrations matching `integration-flow.tsx`:
/// Okta (mono), Snowflake, Slack, ClickUp, and Zendesk (mono).
pub fn default_items() -> Vec<IntegrationFlowItem> {
    vec![
        IntegrationFlowItem::new("Okta", IntegrationFlowIcon::Okta).mono(true),
        IntegrationFlowItem::new("Snowflake", IntegrationFlowIcon::Snowflake).mono(false),
        IntegrationFlowItem::new("Slack", IntegrationFlowIcon::Slack).mono(false),
        IntegrationFlowItem::new("ClickUp", IntegrationFlowIcon::ClickUp).mono(false),
        IntegrationFlowItem::new("Zendesk", IntegrationFlowIcon::Zendesk).mono(true),
    ]
}

/// Deterministic pin overrides for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntegrationFlowPin {
    pub freeze: Option<Duration>,
}

/// Animated product scene of integration pills rotating along a dashed arc and
/// beaming data into a central Data Analysis hub.
#[derive(IntoElement)]
pub struct IntegrationFlow {
    id: ElementId,
    items: Vec<IntegrationFlowItem>,
    label: SharedString,
    width: Option<Pixels>,
    reduced_motion: bool,
    pin: Option<IntegrationFlowPin>,
}

impl IntegrationFlow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: default_items(),
            label: DEFAULT_LABEL.into(),
            width: None,
            reduced_motion: false,
            pin: None,
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = IntegrationFlowItem>) -> Self {
        let collected: Vec<_> = items.into_iter().collect();
        if !collected.is_empty() {
            self.items = collected;
        }
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Sets an explicit stage width; height scales proportionally (`2400 × 1490`).
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: IntegrationFlowPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

/* ---------- Premultiplied compositing & blob cloud rasterization ---------- */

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

struct PreparedBlob {
    cx: f32,
    cy: f32,
    inv_rx: f32,
    inv_ry: f32,
    sin_r: f32,
    cos_r: f32,
    rgb: [f32; 3],
    eff_peak: f32,
}

/// Rasterizes the 14 coral/orange/red radial gradient blobs at `t_ms` onto a
/// smooth stage-proportioned `RenderImage` (`480 × 298`).
pub(crate) fn rasterize_blobs(dark: bool, t_ms: f32) -> Option<Arc<RenderImage>> {
    let w = BLOB_RAST_W as usize;
    let h = BLOB_RAST_H as usize;
    let t_secs = t_ms * 0.001;

    let mut active_blobs = Vec::with_capacity(BLOBS.len());
    for blob in &BLOBS {
        if dark && blob.hide_in_dark {
            continue;
        }
        let (dx, dy, rot_rad, op) = blob_kinematics(blob, t_secs);
        let (sin_r, cos_r) = rot_rad.sin_cos();
        active_blobs.push(PreparedBlob {
            cx: blob.left + blob.w * 0.5 + dx,
            cy: blob.top + blob.h * 0.5 + dy,
            inv_rx: 2.0 / blob.w,
            inv_ry: 2.0 / blob.h,
            sin_r,
            cos_r,
            rgb: [
                f32::from(blob.rgb[0]) / 255.0,
                f32::from(blob.rgb[1]) / 255.0,
                f32::from(blob.rgb[2]) / 255.0,
            ],
            eff_peak: blob.peak_a * op,
        });
    }

    let bg_rgb = if dark {
        [31.0 / 255.0, 31.0 / 255.0, 33.0 / 255.0]
    } else {
        [1.0, 1.0, 1.0]
    };
    let group_op = if dark { 0.80 } else { 1.0 };

    let stage_step_x = STAGE_W / BLOB_RAST_W as f32;
    let stage_step_y = STAGE_H / BLOB_RAST_H as f32;
    let inv_art = 1.0 / ART_TO_STAGE;

    let mut bgra = vec![0u8; w * h * 4];
    for py in 0..h {
        let sy = (py as f32 + 0.5) * stage_step_y;
        let ay = (sy - ART_TOP_STAGE) * inv_art;
        let by = ay - BLOBS_TOP;
        let row = py * w;
        for px_i in 0..w {
            let sx = (px_i as f32 + 0.5) * stage_step_x;
            let ax = sx * inv_art;
            let bx = ax - BLOBS_LEFT;

            let mut acc = [0.0f32; 4];
            for b in &active_blobs {
                let dx = bx - b.cx;
                let dy = by - b.cy;
                let rx = dx * b.cos_r + dy * b.sin_r;
                let ry = -dx * b.sin_r + dy * b.cos_r;
                let u = rx * b.inv_rx;
                let v = ry * b.inv_ry;
                let r2 = u * u + v * v;
                if r2 < 1.0 {
                    let a = b.eff_peak * sample_blob_falloff(r2.sqrt());
                    if a > 1e-4 {
                        over_pm(&mut acc, b.rgb, a);
                    }
                }
            }

            // Composite `.ui-if-blobs` (with dark-mode 0.8 group opacity) over `--ui-if-bg`
            let fg_a = (acc[3] * group_op).clamp(0.0, 1.0);
            let inv = 1.0 - fg_a;
            let r = (acc[0] * group_op + bg_rgb[0] * inv).clamp(0.0, 1.0);
            let g = (acc[1] * group_op + bg_rgb[1] * inv).clamp(0.0, 1.0);
            let b = (acc[2] * group_op + bg_rgb[2] * inv).clamp(0.0, 1.0);
            let idx = (row + px_i) * 4;
            bgra[idx] = (b * 255.0).round() as u8;
            bgra[idx + 1] = (g * 255.0).round() as u8;
            bgra[idx + 2] = (r * 255.0).round() as u8;
            bgra[idx + 3] = 255;
        }
    }

    let img = RgbaImage::from_raw(BLOB_RAST_W, BLOB_RAST_H, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

/* ---------- Vector icon rasterization via parse_svg_path + swash::zeno ---------- */

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BadgeGraphic {
    Hub,
    Brand {
        icon: IntegrationFlowIcon,
        mono: bool,
        ghost: bool,
    },
}

fn raster_path_alpha(
    d: &str,
    style: Style<'_>,
    scale: f32,
    offset: (f32, f32),
    sz: u32,
) -> Vec<u8> {
    let mut alpha = vec![0u8; (sz as usize) * (sz as usize)];
    let cmds = parse_svg_path(d);
    let xform = Transform::scale(scale, scale).then(&Transform::translation(offset.0, offset.1));
    Mask::new(cmds.as_slice())
        .size(sz, sz)
        .origin(Origin::TopLeft)
        .transform(Some(xform))
        .style(style)
        .render_into(&mut alpha, None);
    alpha
}

fn rounded_rect_corners_svg(x: f32, y: f32, w: f32, h: f32, radii: [f32; 4]) -> String {
    let max_r = (w * 0.5).min(h * 0.5);
    let [r_tl, r_tr, r_br, r_bl] = radii.map(|r| r.clamp(0.0, max_r));
    let k = 0.552_284_8;
    let x1 = x + w;
    let y1 = y + h;
    let mut s = format!("M{:.4} {:.4}H{:.4}", x + r_tl, y, x1 - r_tr);
    if r_tr > 0.0 {
        let kt = r_tr * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x1 - r_tr + kt,
            y,
            x1,
            y + r_tr - kt,
            x1,
            y + r_tr
        ));
    }
    s.push_str(&format!("V{:.4}", y1 - r_br));
    if r_br > 0.0 {
        let kb = r_br * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x1,
            y1 - r_br + kb,
            x1 - r_br + kb,
            y1,
            x1 - r_br,
            y1
        ));
    }
    s.push_str(&format!("H{:.4}", x + r_bl));
    if r_bl > 0.0 {
        let kl = r_bl * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x + r_bl - kl,
            y1,
            x,
            y1 - r_bl + kl,
            x,
            y1 - r_bl
        ));
    }
    s.push_str(&format!("V{:.4}", y + r_tl));
    if r_tl > 0.0 {
        let kt = r_tl * k;
        s.push_str(&format!(
            "C{:.4} {:.4} {:.4} {:.4} {:.4} {:.4}",
            x,
            y + r_tl - kt,
            x + r_tl - kt,
            y,
            x + r_tl,
            y
        ));
    }
    s.push('Z');
    s
}

fn hub_flower_path() -> String {
    let cx = 12.0f32;
    let cy = 12.0f32;
    let r_in = 3.0f32;
    let r_out = 10.4f32;
    let half = 23.0_f32.to_radians();
    let polar = |r: f32, a: f32| -> (f32, f32) { (cx + r * a.cos(), cy + r * a.sin()) };

    let mut path = String::new();
    for k in 0..5 {
        let a = -FRAC_PI_2 + (k as f32) * (TAU / 5.0);
        let p_in_l = polar(r_in + 1.2, a - half * 0.72);
        let p_in_c = polar(r_in, a);
        let p_in_r = polar(r_in + 1.2, a + half * 0.72);
        let p_out_l = polar(r_out - 1.3, a - half);
        let p_out_r = polar(r_out - 1.3, a + half);
        let q_l = polar(r_out, a - half);
        let p_arc_l = polar(r_out, a - half * 0.65);
        let p_arc_c = polar(r_out + 0.35, a);
        let p_arc_r = polar(r_out, a + half * 0.65);
        let q_r = polar(r_out, a + half);

        path.push_str(&format!(
            "M{:.3} {:.3}L{:.3} {:.3}Q{:.3} {:.3} {:.3} {:.3}Q{:.3} {:.3} {:.3} {:.3}Q{:.3} {:.3} {:.3} {:.3}L{:.3} {:.3}Q{:.3} {:.3} {:.3} {:.3}Z",
            p_in_l.0, p_in_l.1,
            p_out_l.0, p_out_l.1,
            q_l.0, q_l.1, p_arc_l.0, p_arc_l.1,
            p_arc_c.0, p_arc_c.1, p_arc_r.0, p_arc_r.1,
            q_r.0, q_r.1, p_out_r.0, p_out_r.1,
            p_in_r.0, p_in_r.1,
            p_in_c.0, p_in_c.1, p_in_l.0, p_in_l.1,
        ));
    }
    path
}

fn snowflake_path() -> String {
    let cx = 12.0f32;
    let cy = 12.0f32;
    let mut path = String::new();
    // Central hollow hexagon ring
    for i in 0..6 {
        let a = -FRAC_PI_2 + (i as f32) * (TAU / 6.0);
        let x = cx + 3.0 * a.cos();
        let y = cy + 3.0 * a.sin();
        if i == 0 {
            path.push_str(&format!("M{x:.3} {y:.3}"));
        } else {
            path.push_str(&format!("L{x:.3} {y:.3}"));
        }
    }
    path.push('Z');
    // Six symmetric crystal arms with open V-chevrons
    for i in 0..6 {
        let a = -FRAC_PI_2 + (i as f32) * (TAU / 6.0);
        let (sa, ca) = a.sin_cos();
        let x0 = cx + 3.0 * ca;
        let y0 = cy + 3.0 * sa;
        let x1 = cx + 10.3 * ca;
        let y1 = cy + 10.3 * sa;
        path.push_str(&format!("M{x0:.3} {y0:.3}L{x1:.3} {y1:.3}"));

        let mx = cx + 6.7 * ca;
        let my = cy + 6.7 * sa;
        let fork_len = 3.2;
        for sign in [-1.0f32, 1.0f32] {
            let fa = a + sign * 52.0_f32.to_radians();
            let fx = mx + fork_len * fa.cos();
            let fy = my + fork_len * fa.sin();
            path.push_str(&format!("M{mx:.3} {my:.3}L{fx:.3} {fy:.3}"));
        }
    }
    path
}

pub(crate) fn rasterize_badge_graphic(
    graphic: BadgeGraphic,
    dark: bool,
    size_px: u32,
) -> Option<Arc<RenderImage>> {
    let sz = size_px.max(24);
    let n = (sz as usize) * (sz as usize);
    let mut pm = vec![[0.0f32; 4]; n];

    let mono_rgb = if dark {
        [1.0, 1.0, 1.0]
    } else {
        [0.0, 0.0, 0.0]
    };
    let white = [1.0, 1.0, 1.0];

    match graphic {
        BadgeGraphic::Hub => {
            let path = hub_flower_path();
            let s = sz as f32 / 24.0;
            let a_buf = raster_path_alpha(&path, Style::Fill(Fill::NonZero), s, (0.0, 0.0), sz);
            let (rgb, op) = if dark {
                ([1.0, 1.0, 1.0], 0.92)
            } else {
                ([0.0, 0.0, 0.0], 1.0)
            };
            for (dst, &a) in pm.iter_mut().zip(a_buf.iter()) {
                if a > 0 {
                    over_pm(dst, rgb, (f32::from(a) / 255.0) * op);
                }
            }
        }
        BadgeGraphic::Brand { icon, mono, ghost } => {
            let force_rgb = if ghost {
                Some(white)
            } else if mono {
                Some(mono_rgb)
            } else {
                None
            };

            match icon {
                IntegrationFlowIcon::Okta => {
                    let s = sz as f32 / 24.0;
                    let col = force_rgb.unwrap_or(mono_rgb);
                    let a_buf =
                        raster_path_alpha(OKTA_PATH, Style::Fill(Fill::NonZero), s, (0.0, 0.0), sz);
                    for (dst, &a) in pm.iter_mut().zip(a_buf.iter()) {
                        if a > 0 {
                            over_pm(dst, col, f32::from(a) / 255.0);
                        }
                    }
                }
                IntegrationFlowIcon::Snowflake => {
                    let s = sz as f32 / 24.0;
                    let col = force_rgb.unwrap_or(SNOWFLAKE_BLUE);
                    let mut st = Stroke::new(1.9);
                    st.cap(Cap::Round).join(Join::Round);
                    let path = snowflake_path();
                    let a_buf = raster_path_alpha(&path, Style::Stroke(st), s, (0.0, 0.0), sz);
                    for (dst, &a) in pm.iter_mut().zip(a_buf.iter()) {
                        if a > 0 {
                            over_pm(dst, col, f32::from(a) / 255.0);
                        }
                    }
                }
                IntegrationFlowIcon::Slack => {
                    let s = (sz as f32 / SLACK_VB_W).min(sz as f32 / SLACK_VB_H);
                    let ox = (sz as f32 - SLACK_VB_W * s) * 0.5;
                    let oy = (sz as f32 - SLACK_VB_H * s) * 0.5;
                    let r = 5.24f32;
                    let shapes: [(String, [f32; 3]); 8] = [
                        (
                            rounded_rect_corners_svg(13.12, 0.0, 10.48, 10.48, [r, r, 0.0, r]),
                            SLACK_BLUE,
                        ),
                        (
                            rounded_rect_corners_svg(0.0, 13.12, 23.60, 10.48, [r, r, r, r]),
                            SLACK_BLUE,
                        ),
                        (
                            rounded_rect_corners_svg(26.28, 0.0, 10.48, 23.60, [r, r, r, r]),
                            SLACK_GREEN,
                        ),
                        (
                            rounded_rect_corners_svg(39.40, 13.12, 10.48, 10.48, [r, r, r, 0.0]),
                            SLACK_GREEN,
                        ),
                        (
                            rounded_rect_corners_svg(0.0, 26.28, 10.48, 10.48, [r, 0.0, r, r]),
                            SLACK_RED,
                        ),
                        (
                            rounded_rect_corners_svg(13.12, 26.28, 10.48, 23.60, [r, r, r, r]),
                            SLACK_RED,
                        ),
                        (
                            rounded_rect_corners_svg(26.28, 26.28, 23.60, 10.48, [r, r, r, r]),
                            SLACK_YELLOW,
                        ),
                        (
                            rounded_rect_corners_svg(26.28, 39.40, 10.48, 10.48, [0.0, r, r, r]),
                            SLACK_YELLOW,
                        ),
                    ];
                    for (path, brand_col) in shapes {
                        let col = force_rgb.unwrap_or(brand_col);
                        let a_buf =
                            raster_path_alpha(&path, Style::Fill(Fill::NonZero), s, (ox, oy), sz);
                        for (dst, &a) in pm.iter_mut().zip(a_buf.iter()) {
                            if a > 0 {
                                over_pm(dst, col, f32::from(a) / 255.0);
                            }
                        }
                    }
                }
                IntegrationFlowIcon::ClickUp => {
                    let s = sz as f32 / 24.0;
                    let w = sz as usize;
                    let layers: [(&str, [f32; 3], [f32; 3]); 2] = [
                        (
                            CLICKUP_BOTTOM_PATH,
                            [137.0 / 255.0, 48.0 / 255.0, 253.0 / 255.0],
                            [73.0 / 255.0, 204.0 / 255.0, 249.0 / 255.0],
                        ),
                        (
                            CLICKUP_TOP_PATH,
                            [1.0, 2.0 / 255.0, 240.0 / 255.0],
                            [1.0, 200.0 / 255.0, 0.0],
                        ),
                    ];
                    for (path, c0, c1) in layers {
                        let a_buf =
                            raster_path_alpha(path, Style::Fill(Fill::NonZero), s, (0.0, 0.0), sz);
                        for (i, &a) in a_buf.iter().enumerate() {
                            if a == 0 {
                                continue;
                            }
                            let rgb = if let Some(col) = force_rgb {
                                col
                            } else {
                                let t = ((i % w) as f32 + 0.5) / sz as f32;
                                [
                                    c0[0] + (c1[0] - c0[0]) * t,
                                    c0[1] + (c1[1] - c0[1]) * t,
                                    c0[2] + (c1[2] - c0[2]) * t,
                                ]
                            };
                            over_pm(&mut pm[i], rgb, f32::from(a) / 255.0);
                        }
                    }
                }
                IntegrationFlowIcon::Zendesk => {
                    let s = sz as f32 / 24.0;
                    let col = force_rgb.unwrap_or(mono_rgb);
                    for path in ZENDESK_PATHS {
                        let a_buf =
                            raster_path_alpha(path, Style::Fill(Fill::NonZero), s, (0.0, 0.0), sz);
                        for (dst, &a) in pm.iter_mut().zip(a_buf.iter()) {
                            if a > 0 {
                                over_pm(dst, col, f32::from(a) / 255.0);
                            }
                        }
                    }
                }
                IntegrationFlowIcon::GitHub
                | IntegrationFlowIcon::Notion
                | IntegrationFlowIcon::HubSpot
                | IntegrationFlowIcon::Stripe
                | IntegrationFlowIcon::Linear => {
                    let (path, brand_col) = match icon {
                        IntegrationFlowIcon::GitHub => (GITHUB_PATH, mono_rgb),
                        IntegrationFlowIcon::Notion => (NOTION_PATH, mono_rgb),
                        IntegrationFlowIcon::HubSpot => (HUBSPOT_PATH, HUBSPOT_ORANGE),
                        IntegrationFlowIcon::Stripe => (STRIPE_PATH, STRIPE_INDIGO),
                        IntegrationFlowIcon::Linear => (LINEAR_PATH, LINEAR_PURPLE),
                        _ => unreachable!(),
                    };
                    let s = sz as f32 / 24.0;
                    let col = force_rgb.unwrap_or(brand_col);
                    let a_buf =
                        raster_path_alpha(path, Style::Fill(Fill::NonZero), s, (0.0, 0.0), sz);
                    for (dst, &a) in pm.iter_mut().zip(a_buf.iter()) {
                        if a > 0 {
                            over_pm(dst, col, f32::from(a) / 255.0);
                        }
                    }
                }
            }
        }
    }

    pm_to_render_image(&pm, sz, sz)
}

/* ---------- Dashed orbit arc & sweeping beam painting ---------- */

fn paint_orbit_arc(
    bounds: Bounds<Pixels>,
    art_scale: f32,
    art_origin_y: f32,
    color: Hsla,
    window: &mut Window,
) {
    let rx = ORBIT_W * 0.5;
    let ry = ORBIT_H * 0.5;
    let cx = ORBIT_LEFT + rx;
    let cy = ORBIT_TOP + ry;
    let stroke_w = px((ORBIT_STROKE_W * art_scale).max(0.75));

    // Pre-sample cumulative arc length for one elliptical quarter-arc.
    const SAMPLES: usize = 256;
    let mut thetas = [0.0f32; SAMPLES + 1];
    let mut arc_s = [0.0f32; SAMPLES + 1];
    let mut prev_x = cx - rx;
    let mut prev_y = cy;
    for i in 1..=SAMPLES {
        let th = (i as f32 / SAMPLES as f32) * FRAC_PI_2;
        thetas[i] = th;
        let x = cx - rx * th.cos();
        let y = cy + ry * th.sin();
        arc_s[i] = arc_s[i - 1] + (x - prev_x).hypot(y - prev_y);
        prev_x = x;
        prev_y = y;
    }
    let total_len = arc_s[SAMPLES];

    let theta_at_s = |target: f32| -> f32 {
        if target <= 0.0 {
            return 0.0;
        }
        if target >= total_len {
            return FRAC_PI_2;
        }
        let idx = arc_s.partition_point(|&v| v < target).clamp(1, SAMPLES);
        let s0 = arc_s[idx - 1];
        let s1 = arc_s[idx];
        let f = ((target - s0) / (s1 - s0).max(1e-5)).clamp(0.0, 1.0);
        thetas[idx - 1] + (thetas[idx] - thetas[idx - 1]) * f
    };

    let period = ORBIT_DASH + ORBIT_GAP;
    for sign in [-1.0f32, 1.0f32] {
        let mut s_start = 0.0f32;
        while s_start < total_len {
            let s_end = (s_start + ORBIT_DASH).min(total_len);
            let s_mid = (s_start + s_end) * 0.5;
            let th_mid = theta_at_s(s_mid);
            let mx = cx - rx * th_mid.cos();
            let my = cy + sign * ry * th_mid.sin();
            let dist = (mx - ORBIT_LEFT).hypot(my - cy);
            if dist >= ORBIT_FADE_RADIUS {
                break;
            }
            let fade = (1.0 - dist / ORBIT_FADE_RADIUS).clamp(0.0, 1.0);
            let dash_color = Hsla {
                a: color.a * fade,
                ..color
            };

            let mut pb = PathBuilder::stroke(stroke_w);
            const SUB: usize = 6;
            for k in 0..=SUB {
                let s_k = s_start + (s_end - s_start) * (k as f32 / SUB as f32);
                let th = theta_at_s(s_k);
                let ax = cx - rx * th.cos();
                let ay = cy + sign * ry * th.sin();
                let p = point(
                    bounds.origin.x + px(ax * art_scale),
                    bounds.origin.y + px(art_origin_y + ay * art_scale),
                );
                if k == 0 {
                    pb.move_to(p);
                } else {
                    pb.line_to(p);
                }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, dash_color);
            }
            s_start += period;
        }
    }
}

fn paint_beam_band(
    bounds: Bounds<Pixels>,
    x0: Pixels,
    w: Pixels,
    cy: Pixels,
    h: Pixels,
    peak: Hsla,
    window: &mut Window,
) {
    let half_w = w * 0.5;
    let top = cy - h * 0.5;
    let clear = Hsla { a: 0.0, ..peak };
    let r = h * 0.5;
    let left_box = Bounds::new(point(bounds.origin.x + x0, top), size(half_w, h));
    let right_box = Bounds::new(point(bounds.origin.x + x0 + half_w, top), size(half_w, h));
    window.paint_quad(quad(
        left_box,
        Corners {
            top_left: r,
            top_right: px(0.),
            bottom_right: px(0.),
            bottom_left: r,
        },
        linear_gradient(
            90.,
            linear_color_stop(clear, 0.0),
            linear_color_stop(peak, 1.0),
        ),
        Edges::all(px(0.)),
        Hsla::transparent_black(),
        BorderStyle::Solid,
    ));
    window.paint_quad(quad(
        right_box,
        Corners {
            top_left: px(0.),
            top_right: r,
            bottom_right: r,
            bottom_left: px(0.),
        },
        linear_gradient(
            90.,
            linear_color_stop(peak, 0.0),
            linear_color_stop(clear, 1.0),
        ),
        Edges::all(px(0.)),
        Hsla::transparent_black(),
        BorderStyle::Solid,
    ));
}

/* ---------- Pill & badge visual helper ---------- */

struct PillVisual {
    card_top: Hsla,
    card_bot: Hsla,
    card_border: Hsla,
    card_shadows: Vec<BoxShadow>,
    badge_top: Hsla,
    badge_bot: Hsla,
    badge_border: Hsla,
    badge_shadows: Vec<BoxShadow>,
    title_col: Hsla,
    sub_col: Hsla,
    art_scale: f32,
}

impl PillVisual {
    fn resolve(look: &Look, active_t: f32, charge: f32, art_scale: f32) -> Self {
        let t = active_t.clamp(0.0, 1.0);
        let c = charge.clamp(0.0, 1.0);
        let card_top = mix(look.ghost_card_top, look.active_card_top, t);
        let card_bot = mix(look.ghost_card_bot, look.active_card_bot, t);
        let base_border = mix(look.ghost_card_border, look.active_card_border, t);
        let card_border = if c > 1e-3 {
            mix(base_border, rgba(255, 255, 255, 0.68), c)
        } else {
            base_border
        };

        let mut card_shadows = Vec::new();
        if t > 0.01 {
            let shadow_col = Hsla {
                a: look.active_card_shadow.a * t,
                ..look.active_card_shadow
            };
            card_shadows.push(css_shadow(
                16.0 * art_scale,
                36.0 * art_scale,
                0.0,
                shadow_col,
            ));
        }
        if c > 1e-3 {
            let glow_col = if look.dark {
                rgba(255, 206, 186, 0.36 * c)
            } else {
                rgba(255, 255, 255, 0.55 * c)
            };
            card_shadows.push(css_shadow(0.0, 34.0 * art_scale, 4.0 * art_scale, glow_col));
        }

        let badge_top = mix(look.ghost_badge_top, look.active_badge_top, t);
        let badge_bot = mix(look.ghost_badge_bot, look.active_badge_bot, t);
        let badge_border = mix(look.ghost_badge_border, look.active_badge_border, t);
        let mut badge_shadows = Vec::new();
        if t > 0.01 {
            let bcol = Hsla {
                a: look.active_badge_shadow.a * t,
                ..look.active_badge_shadow
            };
            badge_shadows.push(css_shadow(4.0 * art_scale, 12.0 * art_scale, 0.0, bcol));
        }

        Self {
            card_top,
            card_bot,
            card_border,
            card_shadows,
            badge_top,
            badge_bot,
            badge_border,
            badge_shadows,
            title_col: mix(look.ghost_title, look.active_title, t),
            sub_col: mix(look.ghost_sub, look.active_sub, t),
            art_scale,
        }
    }
}

fn glass_surface_canvas(
    top: Hsla,
    bot: Hsla,
    border: Hsla,
    shadows: Vec<BoxShadow>,
    border_w: Pixels,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
            let r = bounds.size.height * 0.5;
            if shadows.is_empty() {
                window.paint_quad(quad(
                    bounds,
                    Corners::all(r),
                    linear_gradient(
                        180.,
                        linear_color_stop(top, 0.0),
                        linear_color_stop(bot, 1.0),
                    ),
                    Edges::all(border_w),
                    border,
                    BorderStyle::Solid,
                ));
            } else {
                paint_box(
                    bounds,
                    r,
                    border_w,
                    PaintFill::Gradient {
                        top,
                        bottom: bot,
                        edge: [border, border, border],
                    },
                    border,
                    &shadows,
                    Scale {
                        center: bounds.center(),
                        factor: 1.0,
                    },
                    true,
                    window,
                );
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

/* ---------- Component state & RenderOnce ---------- */

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BlobCacheKey {
    dark: bool,
    t_bucket_ms: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct IconCacheKey {
    graphic: BadgeGraphic,
    dark: bool,
    size_px: u32,
}

struct IntegrationFlowState {
    started: Instant,
    root_width: Cell<Pixels>,
    last_blobs: Option<(BlobCacheKey, Arc<RenderImage>)>,
    icons: HashMap<IconCacheKey, Arc<RenderImage>>,
}

impl RenderOnce for IntegrationFlow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let look = Look::resolve(&theme);
        let reduce_motion = self.reduced_motion || cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                IntegrationFlowState {
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                    last_blobs: None,
                    icons: HashMap::new(),
                }
            });

        let (root_w, started) = {
            let s = state.read(cx);
            (s.root_width.get().as_f32(), s.started)
        };

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if root_w > 1.0 {
            root_w
        } else {
            DEFAULT_WIDTH
        };
        let disp_h = disp_w * ASPECT_H_OVER_W;
        let stage_scale = disp_w / STAGE_W;
        let art_scale = disp_w / ART_W;
        let art_origin_y = ART_TOP_STAGE * stage_scale;

        let elapsed_ms = if let Some(at) = frozen {
            at.as_secs_f32() * 1000.0
        } else if reduce_motion {
            0.0
        } else {
            started.elapsed().as_secs_f32() * 1000.0
        };

        if frozen.is_none() && !reduce_motion {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        // 1. Rasterize / cache 14-blob warm coral cloud backdrop
        let blob_period_ms = BLOB_DRIFT_PERIOD_SECS * 1000.0;
        let blob_t_ms = elapsed_ms.rem_euclid(blob_period_ms);
        let t_bucket_ms = if frozen.is_some() || reduce_motion {
            blob_t_ms.round() as u32
        } else {
            ((blob_t_ms / 50.0).floor() as u32) * 50
        };
        let blob_key = BlobCacheKey { dark, t_bucket_ms };
        let (blobs_img, stale_blobs) = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.last_blobs
                && k == blob_key
            {
                return (Some(im.clone()), None);
            }
            let built = rasterize_blobs(dark, t_bucket_ms as f32);
            let old = if let Some(ref im) = built {
                s.last_blobs
                    .replace((blob_key, im.clone()))
                    .map(|(_, prev)| prev)
            } else {
                None
            };
            (built, old)
        });
        if let Some(old) = stale_blobs {
            let _ = window.drop_image(old);
        }

        // 2. Evaluate integration cycle state machine
        let cycle = evaluate_cycle(elapsed_ms, reduce_motion, frozen.is_some());
        let dpi = window.scale_factor().clamp(1.0, 2.0);
        let icon_rast_px = ((BADGE_ICON_SIZE * art_scale * dpi).round() as u32).clamp(48, 160);
        let border_w = px(1.0);

        let mut get_icon = |graphic: BadgeGraphic| -> Option<Arc<RenderImage>> {
            let key = IconCacheKey {
                graphic,
                dark,
                size_px: icon_rast_px,
            };
            state.update(cx, |s, _| {
                if let Some(im) = s.icons.get(&key) {
                    return Some(im.clone());
                }
                if s.icons.len() > 64 {
                    s.icons.clear();
                }
                let built = rasterize_badge_graphic(graphic, dark, icon_rast_px)?;
                s.icons.insert(key, built.clone());
                Some(built)
            })
        };

        // 3. Dashed elliptical orbit arc
        let orbit_color = look.orbit;
        let orbit_canvas = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                paint_orbit_arc(bounds, art_scale, art_origin_y, orbit_color, window);
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        // 4. Optional beam link (active sweep or static reduced-motion beam)
        let beam_el: Option<AnyElement> = if cycle.beam_u.is_some() || cycle.static_beam {
            let beam_u = cycle.beam_u;
            let static_beam = cycle.static_beam;
            let pad_y = 20.0;
            let link_left = LINK_LEFT * art_scale;
            let link_top = art_origin_y + (LINK_TOP - pad_y) * art_scale;
            let link_w = LINK_W * art_scale;
            let link_h = (LINK_H + pad_y * 2.0) * art_scale;

            Some(
                div()
                    .absolute()
                    .left(px(link_left))
                    .top(px(link_top))
                    .w(px(link_w))
                    .h(px(link_h))
                    .overflow_hidden()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                                let beam_x_art = if static_beam {
                                    LINK_STATIC_X
                                } else if let Some(u) = beam_u {
                                    let eu = ease_in_out_cubic(u);
                                    LINK_W - eu * (LINK_W + LINK_BEAM_W)
                                } else {
                                    return;
                                };
                                let x0 = px(beam_x_art * art_scale);
                                let bw = px(LINK_BEAM_W * art_scale);
                                let cy = bounds.origin.y + px((pad_y + LINK_H * 0.5) * art_scale);

                                paint_beam_band(
                                    bounds,
                                    x0,
                                    bw,
                                    cy,
                                    px(26.0 * art_scale),
                                    rgba(255, 255, 255, 0.22),
                                    window,
                                );
                                paint_beam_band(
                                    bounds,
                                    x0,
                                    bw,
                                    cy,
                                    px(11.0 * art_scale),
                                    rgba(255, 255, 255, 0.48),
                                    window,
                                );
                                paint_beam_band(
                                    bounds,
                                    x0,
                                    bw,
                                    cy,
                                    px((LINK_H * art_scale).max(1.2)),
                                    rgba(255, 255, 255, 0.96),
                                    window,
                                );
                            },
                        )
                        .size_full(),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        // 5. Six rotating integration pills (ghost pills first, active center pill last)
        let items = &self.items;
        let item_count = items.len();
        let mut pill_draws: Vec<(f32, AnyElement)> = Vec::with_capacity(6);
        let ru = cycle.rotate_u;

        for phase in 0..6 {
            let p0 = PHASES[phase];
            let p1 = PHASES[phase + 1];
            let dx = p0.0 + (p1.0 - p0.0) * ru;
            let dy = p0.1 + (p1.1 - p0.1) * ru;
            let op = p0.2 + (p1.2 - p0.2) * ru;
            if op <= 0.005 {
                continue;
            }

            let a0 = if phase == 3 { 1.0 } else { 0.0 };
            let a1 = if phase + 1 == 3 { 1.0 } else { 0.0 };
            let active_t = a0 + (a1 - a0) * ru;
            let charge = if phase == 3 { cycle.pill_charge } else { 0.0 };

            let item = &items[item_index_for_slot(phase, cycle.step, item_count)];
            let visual = PillVisual::resolve(&look, active_t, charge, art_scale);

            let badge_sz = px(BADGE_SIZE * art_scale);
            let icon_sz = px(BADGE_ICON_SIZE * art_scale);
            let mut badge = div()
                .flex_none()
                .relative()
                .w(badge_sz)
                .h(badge_sz)
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .child(glass_surface_canvas(
                    visual.badge_top,
                    visual.badge_bot,
                    visual.badge_border,
                    visual.badge_shadows,
                    border_w,
                ));

            if active_t <= 0.01 {
                if let Some(im) = get_icon(BadgeGraphic::Brand {
                    icon: item.icon,
                    mono: item.mono,
                    ghost: true,
                }) {
                    badge =
                        badge.child(img(im).w(icon_sz).h(icon_sz).object_fit(ObjectFit::Contain));
                }
            } else if active_t >= 0.99 {
                if let Some(im) = get_icon(BadgeGraphic::Brand {
                    icon: item.icon,
                    mono: item.mono,
                    ghost: false,
                }) {
                    badge =
                        badge.child(img(im).w(icon_sz).h(icon_sz).object_fit(ObjectFit::Contain));
                }
            } else {
                let ghost_im = get_icon(BadgeGraphic::Brand {
                    icon: item.icon,
                    mono: item.mono,
                    ghost: true,
                });
                let active_im = get_icon(BadgeGraphic::Brand {
                    icon: item.icon,
                    mono: item.mono,
                    ghost: false,
                });
                let mut stack = div().relative().w(icon_sz).h(icon_sz);
                if let Some(im) = ghost_im {
                    stack = stack.child(
                        img(im)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .opacity(1.0 - active_t)
                            .object_fit(ObjectFit::Contain),
                    );
                }
                if let Some(im) = active_im {
                    stack = stack.child(
                        img(im)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .opacity(active_t)
                            .object_fit(ObjectFit::Contain),
                    );
                }
                badge = badge.child(stack);
            }

            let title_text = item
                .title
                .clone()
                .unwrap_or_else(|| SharedString::from(DEFAULT_ITEM_TITLE));

            let pill_left = (PILL_BASE_LEFT + dx) * art_scale;
            let pill_top = art_origin_y + (PILL_BASE_TOP + dy) * art_scale;
            let pill_el = div()
                .absolute()
                .left(px(pill_left))
                .top(px(pill_top))
                .w(px(PILL_W * art_scale))
                .h(px(PILL_H * art_scale))
                .pl(px(PILL_PAD_L * art_scale))
                .pr(px(24.0 * art_scale))
                .flex()
                .items_center()
                .gap(px(PILL_GAP * art_scale))
                .when(op < 0.999, |d| d.opacity(op))
                .child(glass_surface_canvas(
                    visual.card_top,
                    visual.card_bot,
                    visual.card_border,
                    visual.card_shadows,
                    border_w,
                ))
                .child(badge)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(TITLE_FS * visual.art_scale))
                                .line_height(px(TITLE_LH * visual.art_scale))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(visual.title_col)
                                .child(title_text),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(SUB_FS * visual.art_scale))
                                .line_height(px(SUB_LH * visual.art_scale))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(visual.sub_col)
                                .child(item.name.clone()),
                        ),
                )
                .into_any_element();

            pill_draws.push((active_t, pill_el));
        }

        // Paint ghost pills underneath active pills during transitions
        pill_draws.sort_by(|a, b| a.0.total_cmp(&b.0));

        // 6. Left Data Analysis hub pill
        let hub_visual = PillVisual::resolve(&look, 1.0, cycle.hub_charge, art_scale);
        let hub_icon = get_icon(BadgeGraphic::Hub);
        let badge_sz = px(BADGE_SIZE * art_scale);
        let icon_sz = px(BADGE_ICON_SIZE * art_scale);

        let hub_badge = div()
            .flex_none()
            .relative()
            .w(badge_sz)
            .h(badge_sz)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(glass_surface_canvas(
                hub_visual.badge_top,
                hub_visual.badge_bot,
                hub_visual.badge_border,
                hub_visual.badge_shadows,
                border_w,
            ))
            .when_some(hub_icon, |d, im| {
                d.child(img(im).w(icon_sz).h(icon_sz).object_fit(ObjectFit::Contain))
            });

        let hub_el = div()
            .absolute()
            .left(px(HUB_LEFT * art_scale))
            .top(px(art_origin_y + HUB_TOP * art_scale))
            .w(px(HUB_W * art_scale))
            .h(px(PILL_H * art_scale))
            .pl(px(24.0 * art_scale))
            .pr(px(HUB_PAD_R * art_scale))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(HUB_GAP * art_scale))
            .child(glass_surface_canvas(
                hub_visual.card_top,
                hub_visual.card_bot,
                hub_visual.card_border,
                hub_visual.card_shadows,
                border_w,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_end()
                    .justify_center()
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(px(TITLE_FS * art_scale))
                            .line_height(px(TITLE_LH * art_scale))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(hub_visual.title_col)
                            .child(HUB_TITLE),
                    )
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(px(SUB_FS * art_scale))
                            .line_height(px(SUB_LH * art_scale))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(hub_visual.sub_col)
                            .child(HUB_SUBTITLE),
                    ),
            )
            .child(hub_badge);

        // 7. Bottom linear fade into stage background
        let fade_clear = Hsla {
            a: 0.0,
            ..look.fade
        };
        let fade_overlay = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(FADE_BOTTOM_STAGE * stage_scale))
            .h(px(FADE_H_STAGE * stage_scale))
            .bg(linear_gradient(
                180.,
                linear_color_stop(fade_clear, 0.0),
                linear_color_stop(look.fade, 0.94),
            ));

        let st_measure = state.clone();
        let st_notify = state.clone();
        let explicit_w = self.width;

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(self.label)
            .test_support()
            .relative()
            .when_some(explicit_w, |d, w| d.w(w))
            .when(explicit_w.is_none(), |d| d.w_full())
            .h(px(disp_h))
            .overflow_hidden()
            .bg(look.bg)
            .font_family(theme.font_family)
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

        if let Some(im) = blobs_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        root = root.child(orbit_canvas);
        if let Some(beam) = beam_el {
            root = root.child(beam);
        }
        for (_, pill) in pill_draws {
            root = root.child(pill);
        }
        root.child(hub_el).child(fade_overlay)
    }
}

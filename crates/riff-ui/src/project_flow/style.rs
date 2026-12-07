//! Tokens, 2312×1644 artboard geometry, animation timeline, connector paths,
//! and cached background/vignette rasterizers for [`ProjectFlow`](super::ProjectFlow).

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use gpui_kit::{Hsla, RenderImage};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;

use crate::paint::{hex, rgba};
use crate::theme::RiffTheme;

pub const ARTBOARD_W: f32 = 2312.0;
pub const ARTBOARD_H: f32 = 1644.0;
pub const DEFAULT_LABEL: &str = "A client task branching into subtasks and assigned roles";
pub const TIMELINE_TOTAL_MS: u64 = 6000;

pub(crate) const CARD_RADIUS: f32 = 37.618;
pub(crate) const ROLES_RADIUS: f32 = 24.0;
pub(crate) const TITLE_SIZE: f32 = 37.6;
pub(crate) const SUB_SIZE: f32 = 26.3;
pub(crate) const PILL_TEXT_SIZE: f32 = 20.7;
pub(crate) const TILE_SIZE: f32 = 53.8;
pub(crate) const TILE_RADIUS: f32 = 12.7;
pub(crate) const AVATAR_SM: f32 = 50.3;
pub(crate) const AVATAR_LG: f32 = 106.2;
pub(crate) const DOT_GRID_PITCH: f32 = 38.0;
pub(crate) const DOT_GRID_RADIUS: f32 = 4.0;

pub(crate) const CONNECTOR_STROKE: f32 = 5.0;
pub(crate) const JUNCTION_RADIUS: f32 = 9.0;
pub(crate) const JUNCTION_STROKE: f32 = 6.0;

/// Optional theme override matching upstream `theme?: "light" | "dark"`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ProjectFlowTheme {
    Light,
    Dark,
}

impl ProjectFlowTheme {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Brand icon tile kinds shown in card headers and Tech-Stack rows.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum AppIcon {
    Unify,
    Slack,
    Gmail,
    Figma,
    Framer,
    ClickUp,
}

/// Minimalist pastel character avatars.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum AvatarKind {
    Yellow,
    Purple,
    Pink,
}

/// Resolved palette tokens for one theme mode of [`ProjectFlow`](super::ProjectFlow).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub dark: bool,
    pub canvas_bg: Hsla,
    pub fade: Hsla,
    pub grid_dot: Hsla,
    pub card_bg: Hsla,
    pub card_border: Hsla,
    pub card_border_w: f32,
    pub card_shadow: Hsla,
    pub title: Hsla,
    pub sub: Hsla,
    pub divider: Hsla,
    pub pill_bg: Hsla,
    pub pill_border: Hsla,
    pub pill_text: Hsla,
    pub connector: Hsla,
    pub junction_fill: Hsla,
    pub tile_ring: Hsla,
    pub tile_light_bg: Hsla,
    pub unify_bg: Hsla,
    pub unify_ink: Hsla,
    pub avatar_yellow: Hsla,
    pub avatar_purple: Hsla,
    pub avatar_pink: Hsla,
}

impl Look {
    pub fn resolve(
        theme: &RiffTheme,
        override_theme: Option<ProjectFlowTheme>,
        fade_override: Option<Hsla>,
    ) -> Self {
        let dark = override_theme.map_or(theme.mode.is_dark(), ProjectFlowTheme::is_dark);
        if dark {
            let fade = fade_override.unwrap_or_else(|| hex(0x141414));
            Self {
                dark: true,
                canvas_bg: fade,
                fade,
                grid_dot: hex(0x272727),
                card_bg: hex(0x1a1a1a),
                card_border: hex(0x202020),
                card_border_w: 3.76,
                card_shadow: rgba(0, 0, 0, 0.36),
                title: hex(0xffffff),
                sub: rgba(255, 255, 255, 0.60),
                divider: rgba(255, 255, 255, 0.80),
                pill_bg: hex(0x352d19),
                pill_border: rgba(238, 182, 41, 0.24),
                pill_text: hex(0xeeb629),
                connector: hex(0x82bcff),
                junction_fill: hex(0xffffff),
                tile_ring: rgba(255, 255, 255, 0.08),
                tile_light_bg: hex(0x292929),
                unify_bg: hex(0x252525),
                unify_ink: hex(0xffffff),
                avatar_yellow: hex(0x352d19),
                avatar_purple: hex(0x2e2653),
                avatar_pink: hex(0x59274b),
            }
        } else {
            let fade = fade_override.unwrap_or_else(|| hex(0xffffff));
            Self {
                dark: false,
                canvas_bg: fade,
                fade,
                grid_dot: hex(0xf2f2f2),
                card_bg: hex(0xffffff),
                card_border: hex(0xefeeee),
                card_border_w: 2.0,
                card_shadow: rgba(0, 0, 0, 0.045),
                title: hex(0x1b1b1b),
                sub: hex(0x989898),
                divider: hex(0xe8e8e8),
                pill_bg: hex(0xfdf7e8),
                pill_border: hex(0xffebb9),
                pill_text: hex(0xbf9221),
                connector: hex(0x82bcff),
                junction_fill: hex(0xffffff),
                tile_ring: rgba(0, 0, 0, 0.06),
                tile_light_bg: hex(0xffffff),
                unify_bg: hex(0xffffff),
                unify_ink: hex(0x1b1b1b),
                avatar_yellow: hex(0xfdf7e8),
                avatar_purple: hex(0xf0e8fd),
                avatar_pink: hex(0xfde8e8),
            }
        }
    }

    pub fn avatar_bg(self, kind: AvatarKind) -> Hsla {
        match kind {
            AvatarKind::Yellow => self.avatar_yellow,
            AvatarKind::Purple => self.avatar_purple,
            AvatarKind::Pink => self.avatar_pink,
        }
    }
}

/* ---------- Animation timeline (0.0s .. 6.0s) ---------- */

#[inline]
fn progress(t: f32, start: f32, end: f32) -> f32 {
    if t <= start {
        0.0
    } else if t >= end {
        1.0
    } else {
        (t - start) / (end - start)
    }
}

#[inline]
fn ease_out(u: f32) -> f32 {
    let inv = 1.0 - u.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

#[inline]
fn ease_in_out(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Complete deterministic animation pose at elapsed time `t_secs`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TimelineSample {
    pub client_alpha: f32,
    pub client_dy: f32,

    pub task_alpha: f32,
    pub task_dy: f32,

    pub notes_alpha: f32,
    pub notes_dy: f32,

    pub roles_alpha: f32,

    pub pm_alpha: f32,
    pub pm_dy: f32,

    pub ux_alpha: f32,
    pub ux_dy: f32,

    pub addon_alpha: f32,
    pub addon_dx: f32,
    pub addon_dy: f32,
    pub addon_angle_rad: f32,

    pub conn_client_task: f32,
    pub conn_task_notes: f32,
    pub conn_task_pm: f32,
    pub conn_pm_ux: f32,
    pub conn_task_subtasks: f32,

    pub dot_client: f32,
    pub dot_task_right: f32,
    pub dot_task_bottom: f32,
    pub dot_pm_bottom: f32,

    pub drag_curve_start: f32,
    pub drag_curve_end: f32,
    pub drag_arrow_alpha: f32,

    pub hand_alpha: f32,
    pub hand_gripping: bool,
}

/// Evaluates all card poses, connectors, junction dots, dashed drag curve, and
/// grabbing hand at `t_secs`. At `t_secs >= 6.0`, every card and connector is
/// in its final straightened resting position and temporary drag helpers have
/// exited.
pub(crate) fn sample_timeline(t_secs: f32) -> TimelineSample {
    let t = t_secs.max(0.0);

    let p_client = ease_out(progress(t, 0.0, 0.55));
    let p_task = ease_out(progress(t, 0.85, 1.30));
    let p_notes = ease_out(progress(t, 1.75, 2.20));
    let p_roles = ease_out(progress(t, 1.80, 2.20));
    let p_pm = ease_out(progress(t, 2.10, 2.55));
    let p_ux = ease_out(progress(t, 2.90, 3.35));

    let p_drag = ease_out(progress(t, 3.40, 4.15));
    let p_straight = ease_in_out(progress(t, 4.18, 4.63));
    let addon_alpha = ease_out(progress(t, 3.40, 3.60));
    let addon_dx = -180.0 * (1.0 - p_drag);
    let addon_dy = 120.0 * (1.0 - p_drag);
    let addon_angle_rad = if t < 3.40 {
        6.86_f32.to_radians()
    } else {
        6.86_f32.to_radians() * (1.0 - p_straight)
    };

    let conn_client_task = ease_out(progress(t, 0.60, 0.90));
    let conn_task_notes = ease_out(progress(t, 1.50, 1.80));
    let conn_task_pm = ease_out(progress(t, 1.50, 2.10));
    let conn_pm_ux = ease_out(progress(t, 2.65, 2.90));
    let conn_task_subtasks = ease_out(progress(t, 5.05, 5.50));

    let dot_client = ease_out(progress(t, 0.52, 0.64));
    let dot_task_right = ease_out(progress(t, 1.42, 1.54));
    let dot_task_bottom = ease_out(progress(t, 1.42, 1.54));
    let dot_pm_bottom = ease_out(progress(t, 2.57, 2.69));

    let drag_curve_end = ease_out(progress(t, 3.40, 4.15));
    let drag_curve_start = ease_in_out(progress(t, 4.80, 5.30));

    let arrow_in = ease_out(progress(t, 4.05, 4.18));
    let arrow_out = 1.0 - ease_out(progress(t, 5.15, 5.40));
    let drag_arrow_alpha = if (4.05..5.40).contains(&t) {
        arrow_in.min(arrow_out)
    } else {
        0.0
    };

    let hand_in = ease_out(progress(t, 3.40, 3.52));
    let hand_out = 1.0 - ease_out(progress(t, 4.88, 5.08));
    let hand_alpha = if (3.40..5.08).contains(&t) {
        hand_in.min(hand_out)
    } else {
        0.0
    };

    TimelineSample {
        client_alpha: p_client,
        client_dy: -36.0 * (1.0 - p_client),
        task_alpha: p_task,
        task_dy: 28.0 * (1.0 - p_task),
        notes_alpha: p_notes,
        notes_dy: 28.0 * (1.0 - p_notes),
        roles_alpha: p_roles,
        pm_alpha: p_pm,
        pm_dy: 28.0 * (1.0 - p_pm),
        ux_alpha: p_ux,
        ux_dy: 28.0 * (1.0 - p_ux),
        addon_alpha,
        addon_dx,
        addon_dy,
        addon_angle_rad,
        conn_client_task,
        conn_task_notes,
        conn_task_pm,
        conn_pm_ux,
        conn_task_subtasks,
        dot_client,
        dot_task_right,
        dot_task_bottom,
        dot_pm_bottom,
        drag_curve_start,
        drag_curve_end,
        drag_arrow_alpha,
        hand_alpha,
        hand_gripping: t < 4.22,
    }
}

/* ---------- Connector polylines (in 2312×1644 artboard coords) ---------- */

fn push_arc(pts: &mut Vec<(f32, f32)>, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, steps: usize) {
    for i in 1..=steps {
        let u = i as f32 / steps as f32;
        let a = a0 + (a1 - a0) * u;
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
}

/// Connector 1: Client -> Task vertical (`x = 1133.5, y = 290..359`).
pub(crate) fn path_client_to_task() -> Vec<(f32, f32)> {
    vec![(1133.5, 290.0), (1133.5, 359.0)]
}

/// Connector 2: Task -> Client Notes horizontal (`x = 1424..1493, y = 499`).
pub(crate) fn path_task_to_notes() -> Vec<(f32, f32)> {
    vec![(1424.0, 499.0), (1493.0, 499.0)]
}

/// Connector 3: Task -> Assigned Roles -> PM right branch (`r = 40` bends).
pub(crate) fn path_task_to_pm() -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(32);
    pts.push((1133.0, 638.0));
    pts.push((1133.0, 673.0));
    push_arc(&mut pts, 1173.0, 673.0, 40.0, PI, FRAC_PI_2, 12);
    pts.push((1587.5, 713.0));
    push_arc(&mut pts, 1587.5, 753.0, 40.0, -FRAC_PI_2, 0.0, 12);
    pts.push((1627.5, 911.0));
    pts
}

/// Connector 4: PM -> UX Designer vertical (`x = 1627.5, y = 1189..1235`).
pub(crate) fn path_pm_to_ux() -> Vec<(f32, f32)> {
    vec![(1627.5, 1189.0), (1627.5, 1235.0)]
}

/// Connector 5: Task -> Subtasks left branch (`r = 40` bends).
pub(crate) fn path_task_to_subtasks() -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(32);
    pts.push((1133.0, 647.0));
    pts.push((1133.0, 673.0));
    push_arc(&mut pts, 1093.0, 673.0, 40.0, 0.0, FRAC_PI_2, 12);
    pts.push((655.75, 713.0));
    push_arc(&mut pts, 655.75, 753.0, 40.0, -FRAC_PI_2, -PI, 12);
    pts.push((615.75, 816.85));
    pts
}

/// Connector 6: Temporary dashed curved drag guide arrow (`origin ~662, 686`).
pub(crate) fn path_drag_guide() -> Vec<(f32, f32)> {
    let p0 = (1076.0_f32, 686.0_f32);
    let p1 = (944.0_f32, 668.0_f32);
    let p2 = (804.0_f32, 694.0_f32);
    let p3 = (728.0_f32, 758.0_f32);
    let steps = 28usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let x = mt * mt * mt * p0.0
            + 3.0 * mt * mt * t * p1.0
            + 3.0 * mt * t * t * p2.0
            + t * t * t * p3.0;
        let y = mt * mt * mt * p0.1
            + 3.0 * mt * mt * t * p1.1
            + 3.0 * mt * t * t * p2.1
            + t * t * t * p3.1;
        pts.push((x, y));
    }
    pts
}

/// Total Euclidean length of a polyline.
pub(crate) fn polyline_length(pts: &[(f32, f32)]) -> f32 {
    pts.windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum()
}

/// Extracts the sub-polyline spanning normalized arc-length fraction `[start_u, end_u]`.
pub(crate) fn slice_polyline(pts: &[(f32, f32)], start_u: f32, end_u: f32) -> Vec<(f32, f32)> {
    let total = polyline_length(pts);
    if pts.len() < 2 || total <= 1e-4 {
        return Vec::new();
    }
    let d_start = start_u.clamp(0.0, 1.0) * total;
    let d_end = end_u.clamp(0.0, 1.0) * total;
    if d_end <= d_start + 1e-3 {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut acc = 0.0_f32;
    for seg in pts.windows(2) {
        let (ax, ay) = seg[0];
        let (bx, by) = seg[1];
        let len = (bx - ax).hypot(by - ay);
        if len <= 1e-5 {
            continue;
        }
        let next = acc + len;
        if next >= d_start && acc <= d_end {
            let t0 = ((d_start - acc) / len).clamp(0.0, 1.0);
            let t1 = ((d_end - acc) / len).clamp(0.0, 1.0);
            let p0 = (ax + (bx - ax) * t0, ay + (by - ay) * t0);
            let p1 = (ax + (bx - ax) * t1, ay + (by - ay) * t1);
            if out.is_empty() {
                out.push(p0);
            }
            out.push(p1);
        }
        acc = next;
    }
    out
}

/* ---------- Cached background dot matrix & soft radial edge fade ---------- */

fn bgra_to_render_image(w: u32, h: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let img = RgbaImage::from_raw(w, h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

/// Rasterizes the `38×38` artboard dot grid (`4px` radius dots) masked radially
/// from center (`10.5%` full to `100%` transparent) into straight BGRA bytes.
pub(crate) fn build_dot_matrix_bgra(w: u32, h: u32, dot_color: Hsla) -> Vec<u8> {
    let wi = w as usize;
    let hi = h as usize;
    let mut bgra = vec![0u8; wi * hi * 4];
    let rgb = dot_color.to_rgb();
    let cr = (rgb.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let cg = (rgb.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let cb = (rgb.b * 255.0).round().clamp(0.0, 255.0) as u8;

    let sx = wi as f32 / ARTBOARD_W;
    let sy = hi as f32 / ARTBOARD_H;
    let cx_art = ARTBOARD_W * 0.5;
    let cy_art = ARTBOARD_H * 0.5;
    let r_px = DOT_GRID_RADIUS * sx;

    for py in 0..hi {
        let ay = (py as f32 + 0.5) / sy;
        let gy = ((ay / DOT_GRID_PITCH).round() * DOT_GRID_PITCH) - ay;
        let dy_px = gy * sy;
        if dy_px.abs() > r_px + 1.0 {
            continue;
        }
        let ny = (ay - cy_art) / cy_art;
        let row = py * wi;
        for px_i in 0..wi {
            let ax = (px_i as f32 + 0.5) / sx;
            let gx = ((ax / DOT_GRID_PITCH).round() * DOT_GRID_PITCH) - ax;
            let dx_px = gx * sx;
            if dx_px.abs() > r_px + 1.0 {
                continue;
            }
            let dist_px = dx_px.hypot(dy_px);
            let cov = (r_px + 0.5 - dist_px).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let nx = (ax - cx_art) / cx_art;
            let rad = nx.hypot(ny);
            if rad >= 1.0 {
                continue;
            }
            let mask = if rad <= 0.105 {
                1.0
            } else {
                (1.0 - (rad - 0.105) / (1.0 - 0.105)).clamp(0.0, 1.0)
            };
            let alpha = (cov * mask * rgb.a * 255.0).round().clamp(0.0, 255.0) as u8;
            if alpha == 0 {
                continue;
            }
            let idx = (row + px_i) * 4;
            bgra[idx] = cb;
            bgra[idx + 1] = cg;
            bgra[idx + 2] = cr;
            bgra[idx + 3] = alpha;
        }
    }

    bgra
}

pub(crate) fn build_dot_matrix_image(w: u32, h: u32, dot_color: Hsla) -> Option<Arc<RenderImage>> {
    bgra_to_render_image(w, h, build_dot_matrix_bgra(w, h, dot_color))
}

/// Rasterizes the soft radial edge fade overlay (`50.5%` ellipse transparent to
/// `fade_color` at perimeter) into straight BGRA bytes.
pub(crate) fn build_edge_fade_bgra(w: u32, h: u32, fade_color: Hsla) -> Vec<u8> {
    let wi = w as usize;
    let hi = h as usize;
    let mut bgra = vec![0u8; wi * hi * 4];
    let rgb = fade_color.to_rgb();
    let cr = (rgb.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let cg = (rgb.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let cb = (rgb.b * 255.0).round().clamp(0.0, 255.0) as u8;

    let half_w = (wi as f32 * 0.5).max(1.0);
    let half_h = (hi as f32 * 0.5).max(1.0);

    for py in 0..hi {
        let ny = (py as f32 + 0.5 - half_h) / half_h;
        let row = py * wi;
        for px_i in 0..wi {
            let nx = (px_i as f32 + 0.5 - half_w) / half_w;
            let rad = nx.hypot(ny);
            if rad <= 0.505 {
                continue;
            }
            let u = ((rad - 0.505) / (1.0 - 0.505)).clamp(0.0, 1.0);
            // Smoothstep edge vignette
            let a = u * u * (3.0 - 2.0 * u);
            let alpha = (a * rgb.a * 255.0).round().clamp(0.0, 255.0) as u8;
            if alpha == 0 {
                continue;
            }
            let idx = (row + px_i) * 4;
            bgra[idx] = cb;
            bgra[idx + 1] = cg;
            bgra[idx + 2] = cr;
            bgra[idx + 3] = alpha;
        }
    }

    bgra
}

pub(crate) fn build_edge_fade_image(w: u32, h: u32, fade_color: Hsla) -> Option<Arc<RenderImage>> {
    bgra_to_render_image(w, h, build_edge_fade_bgra(w, h, fade_color))
}

//! riff-uiux `ProjectFlow`: animated product scene of a client task branching
//! into subtasks, notes, and assigned roles on a 2312×1644 artboard scaled
//! proportionally to container width.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, Corners, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels, Point,
    RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, TextRun, Window, canvas, div, font, linear_color_stop, linear_gradient,
    point, px, size,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source, image::Image as SwashImage};
use swash::zeno::{Format, Vector};

use crate::paint::{self, hex, rgba};
use crate::theme::RiffTheme;
pub use style::{ARTBOARD_H, ARTBOARD_W, DEFAULT_LABEL, ProjectFlowTheme, TIMELINE_TOTAL_MS};
use style::{
    AVATAR_LG, AVATAR_SM, AppIcon, AvatarKind, CARD_RADIUS, CONNECTOR_STROKE, JUNCTION_RADIUS,
    JUNCTION_STROKE, Look, PILL_TEXT_SIZE, ROLES_RADIUS, SUB_SIZE, TILE_RADIUS, TILE_SIZE,
    TITLE_SIZE, TimelineSample, build_dot_matrix_image, build_edge_fade_image, path_client_to_task,
    path_drag_guide, path_pm_to_ux, path_task_to_notes, path_task_to_pm, path_task_to_subtasks,
    polyline_length, sample_timeline, slice_polyline,
};

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProjectFlowPin {
    /// Seek and hold the animation timeline at this elapsed duration.
    pub freeze: Option<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BackdropKey {
    dark: bool,
    fade_bits: [u32; 4],
    w: u32,
    h: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct AddonBaseKey {
    dark: bool,
    scale_q: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct AddonRotKey {
    base: AddonBaseKey,
    angle_mrad: i32,
}

struct CachedAddonBase {
    w: usize,
    h: usize,
    scale: f32,
    pm: Vec<[f32; 4]>,
}

struct FlowState {
    started: Instant,
    replay_token: u64,
    root_width: Cell<Pixels>,
    backdrop: Option<(BackdropKey, Arc<RenderImage>, Arc<RenderImage>)>,
    addon_base: Option<(AddonBaseKey, CachedAddonBase)>,
    addon_rot: Option<(AddonRotKey, Arc<RenderImage>)>,
}

fn color_bits(c: Hsla) -> [u32; 4] {
    let r = c.to_rgb();
    [r.r.to_bits(), r.g.to_bits(), r.b.to_bits(), r.a.to_bits()]
}

fn hsla_arr(c: Hsla) -> [f32; 4] {
    let r = c.to_rgb();
    [r.r, r.g, r.b, r.a]
}

/// Animated product scene illustrating a client task branching into subtasks,
/// notes, and assigned roles on a 2312×1644 artboard.
#[derive(IntoElement)]
pub struct ProjectFlow {
    id: ElementId,
    theme: Option<ProjectFlowTheme>,
    label: SharedString,
    width: Option<Pixels>,
    fade_color: Option<Hsla>,
    replay_token: u64,
    pin: Option<ProjectFlowPin>,
}

impl ProjectFlow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            theme: None,
            label: DEFAULT_LABEL.into(),
            width: None,
            fade_color: None,
            replay_token: 0,
            pin: None,
        }
    }

    /// Explicitly overrides light or dark theme (`None` follows [`RiffTheme`]).
    pub fn theme(mut self, theme: ProjectFlowTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Explicit display width; height scales by `1644 / 2312`.
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Overrides the edge vignette fade color (`--ui-pf-fade`).
    pub fn fade_color(mut self, color: Option<Hsla>) -> Self {
        self.fade_color = color;
        self
    }

    /// Changing this token restarts the live playback timer from `0s`.
    pub fn replay_token(mut self, token: u64) -> Self {
        self.replay_token = token;
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ProjectFlowPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

/* ---------- Vector painting helpers for GPUI canvas ---------- */

fn paint_polyline(
    pts: &[(f32, f32)],
    origin: Point<Pixels>,
    s: f32,
    stroke_w: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 2 || color.a <= 0.004 {
        return;
    }
    let mut pb = PathBuilder::stroke(px((stroke_w * s).max(1.0)));
    pb.move_to(origin + point(px(pts[0].0 * s), px(pts[0].1 * s)));
    for &(x, y) in &pts[1..] {
        pb.line_to(origin + point(px(x * s), px(y * s)));
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_dashed_polyline(
    pts: &[(f32, f32)],
    start_u: f32,
    end_u: f32,
    dash_art: f32,
    gap_art: f32,
    origin: Point<Pixels>,
    s: f32,
    stroke_w: f32,
    color: Hsla,
    window: &mut Window,
) {
    let total = polyline_length(pts);
    if total <= 1e-4 || end_u <= start_u + 1e-4 {
        return;
    }
    let step = (dash_art + gap_art).max(1.0);
    let d_start = start_u * total;
    let d_end = end_u * total;
    let mut cur = (d_start / step).floor() * step;
    while cur < d_end {
        let seg_a = cur.max(d_start);
        let seg_b = (cur + dash_art).min(d_end);
        if seg_b > seg_a + 0.5 {
            let sub = slice_polyline(pts, seg_a / total, seg_b / total);
            paint_polyline(&sub, origin, s, stroke_w, color, window);
        }
        cur += step;
    }
}

fn paint_junction_dot(
    center_art: (f32, f32),
    alpha: f32,
    origin: Point<Pixels>,
    s: f32,
    look: Look,
    window: &mut Window,
) {
    if alpha <= 0.01 {
        return;
    }
    let c = origin + point(px(center_art.0 * s), px(center_art.1 * s));
    let outer_r = px((JUNCTION_RADIUS + JUNCTION_STROKE * 0.5) * s);
    let inner_r = px((JUNCTION_RADIUS - JUNCTION_STROKE * 0.5).max(2.0) * s);
    paint::paint_circle(c, outer_r, look.connector.opacity(alpha), window);
    paint::paint_circle(c, inner_r, look.junction_fill.opacity(alpha), window);
}

fn paint_polygon(
    pts: &[(f32, f32)],
    origin: Point<Pixels>,
    scale: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 3 || color.a <= 0.004 {
        return;
    }
    let mut pb = PathBuilder::fill();
    pb.move_to(origin + point(px(pts[0].0 * scale), px(pts[0].1 * scale)));
    for &(x, y) in &pts[1..] {
        pb.line_to(origin + point(px(x * scale), px(y * scale)));
    }
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn paint_drag_hand(
    pos_art: (f32, f32),
    alpha: f32,
    gripping: bool,
    origin: Point<Pixels>,
    s: f32,
    window: &mut Window,
) {
    if alpha <= 0.01 {
        return;
    }
    // Hand vector in 0..100 local coords, scaled to ~78 artboard units
    let sz = 78.0 * s;
    let base = origin + point(px((pos_art.0 - 36.0) * s), px((pos_art.1 - 18.0) * s));
    let pt = |x: f32, y: f32| base + point(px(x * sz / 100.0), px(y * sz / 100.0));

    let silhouette: &[(f32, f32)] = if gripping {
        &[
            (30.0, 26.0),
            (40.0, 20.0),
            (52.0, 20.0),
            (64.0, 22.0),
            (76.0, 27.0),
            (84.0, 38.0),
            (83.0, 62.0),
            (74.0, 82.0),
            (58.0, 90.0),
            (36.0, 88.0),
            (22.0, 74.0),
            (15.0, 56.0),
            (18.0, 44.0),
            (26.0, 45.0),
            (25.0, 34.0),
        ]
    } else {
        &[
            (32.0, 12.0),
            (42.0, 8.0),
            (54.0, 10.0),
            (66.0, 14.0),
            (78.0, 24.0),
            (85.0, 46.0),
            (78.0, 76.0),
            (62.0, 90.0),
            (36.0, 88.0),
            (20.0, 72.0),
            (12.0, 52.0),
            (18.0, 40.0),
            (28.0, 44.0),
            (27.0, 22.0),
        ]
    };

    // Soft drop shadow
    let mut shadow_pb = PathBuilder::fill();
    shadow_pb.move_to(pt(silhouette[0].0, silhouette[0].1 + 5.0));
    for &(x, y) in &silhouette[1..] {
        shadow_pb.line_to(pt(x, y + 5.0));
    }
    shadow_pb.close();
    if let Ok(path) = shadow_pb.build() {
        window.paint_path(path, rgba(0, 0, 0, 0.22 * alpha));
    }

    // White hand body
    let mut fill_pb = PathBuilder::fill();
    fill_pb.move_to(pt(silhouette[0].0, silhouette[0].1));
    for &(x, y) in &silhouette[1..] {
        fill_pb.line_to(pt(x, y));
    }
    fill_pb.close();
    if let Ok(path) = fill_pb.build() {
        window.paint_path(path, rgba(255, 255, 255, alpha));
    }

    // Dark outline + subtle finger grooves
    let stroke_w = px((3.2 * s).max(1.1));
    let mut outline_pb = PathBuilder::stroke(stroke_w);
    outline_pb.move_to(pt(silhouette[0].0, silhouette[0].1));
    for &(x, y) in &silhouette[1..] {
        outline_pb.line_to(pt(x, y));
    }
    outline_pb.line_to(pt(silhouette[0].0, silhouette[0].1));
    if let Ok(path) = outline_pb.build() {
        window.paint_path(path, hex(0x1b1b1b).opacity(alpha));
    }

    let finger_top = if gripping { 26.0 } else { 18.0 };
    for fx in [42.0_f32, 55.0, 68.0] {
        let mut line_pb = PathBuilder::stroke(px((2.2 * s).max(0.8)));
        line_pb.move_to(pt(fx, finger_top));
        line_pb.line_to(pt(fx, 48.0));
        if let Ok(path) = line_pb.build() {
            window.paint_path(path, rgba(27, 27, 27, 0.55 * alpha));
        }
    }
}

/* ---------- Brand app icon tiles (53.8 × 53.8 artboard units) ---------- */

fn app_icon_tile(icon: AppIcon, s: f32, look: Look) -> AnyElement {
    let sz = TILE_SIZE * s;
    div()
        .flex_none()
        .w(px(sz))
        .h(px(sz))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    paint_app_icon_canvas(icon, bounds, look, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint_app_icon_canvas(icon: AppIcon, bounds: Bounds<Pixels>, look: Look, window: &mut Window) {
    let w = bounds.size.width.as_f32();
    let r = px(w * (TILE_RADIUS / TILE_SIZE));
    let glow_color = match icon {
        AppIcon::Unify => rgba(0, 0, 0, if look.dark { 0.25 } else { 0.06 }),
        AppIcon::Slack => rgba(75, 20, 75, 0.22),
        AppIcon::Gmail => rgba(234, 67, 53, 0.16),
        AppIcon::Figma => rgba(162, 89, 255, 0.18),
        AppIcon::Framer => rgba(32, 78, 215, 0.24),
        AppIcon::ClickUp => rgba(123, 104, 238, 0.18),
    };

    // Soft colored under-glow + subtle outer translucent ring
    let glow_box = Bounds::new(
        bounds.origin + point(px(w * 0.12), px(w * 0.22)),
        size(px(w * 0.76), px(w * 0.84)),
    );
    paint::drop_shadows(
        glow_box,
        r,
        &[BoxShadow {
            color: glow_color,
            offset: point(px(0.), px(w * 0.06)),
            blur_radius: px(w * 0.18),
            spread_radius: px(0.),
            inset: false,
        }],
        window,
    );
    let ring = bounds.dilate(px((w * 0.045).max(0.75)));
    paint::paint_rounded(ring, r + px(w * 0.045), look.tile_ring, window);

    // Tile background
    match icon {
        AppIcon::Unify => paint::paint_rounded(bounds, r, look.unify_bg, window),
        AppIcon::Slack => paint::paint_rounded(bounds, r, hex(0x4b144b), window),
        AppIcon::Gmail | AppIcon::ClickUp => {
            paint::paint_rounded(bounds, r, look.tile_light_bg, window);
        }
        AppIcon::Figma => {
            paint::paint_rounded(
                bounds,
                r,
                linear_gradient(
                    180.0,
                    linear_color_stop(hex(0x292c2e), 0.0),
                    linear_color_stop(hex(0x000000), 1.0),
                ),
                window,
            );
        }
        AppIcon::Framer => {
            paint::paint_rounded(
                bounds,
                r,
                linear_gradient(
                    180.0,
                    linear_color_stop(hex(0x23cffd), 0.0),
                    linear_color_stop(hex(0x204ed7), 1.0),
                ),
                window,
            );
        }
    }

    let ox = bounds.origin.x.as_f32();
    let oy = bounds.origin.y.as_f32();
    let u = w;

    match icon {
        AppIcon::Unify => {
            // 5-petal radial Unify emblem
            let cx = ox + 0.5 * u;
            let cy = oy + 0.5 * u;
            for k in 0..5 {
                let a = (k as f32 / 5.0) * TAU - std::f32::consts::FRAC_PI_2;
                let (sa, ca) = a.sin_cos();
                let p0 = point(px(cx + ca * 0.12 * u), px(cy + sa * 0.12 * u));
                let p1 = point(px(cx + ca * 0.28 * u), px(cy + sa * 0.28 * u));
                let mut pb = PathBuilder::stroke(px((0.105 * u).max(1.2)));
                pb.move_to(p0);
                pb.line_to(p1);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, look.unify_ink);
                }
                paint::paint_circle(p1, px(0.052 * u), look.unify_ink, window);
            }
            paint::paint_circle(point(px(cx), px(cy)), px(0.075 * u), look.unify_bg, window);
        }
        AppIcon::Slack => {
            let bar = |x0: f32, y0: f32, bw: f32, bh: f32, col: Hsla, win: &mut Window| {
                let b = Bounds::new(
                    point(px(ox + x0 * u), px(oy + y0 * u)),
                    size(px(bw * u), px(bh * u)),
                );
                paint::paint_rounded(b, px(bw.min(bh) * 0.5 * u), col, win);
            };
            // Cyan (top-left)
            bar(0.22, 0.36, 0.24, 0.105, hex(0x36c5f0), window);
            paint::paint_circle(
                point(px(ox + 0.405 * u), px(oy + 0.275 * u)),
                px(0.052 * u),
                hex(0x36c5f0),
                window,
            );
            // Green (top-right)
            bar(0.535, 0.22, 0.105, 0.24, hex(0x2eb67d), window);
            paint::paint_circle(
                point(px(ox + 0.725 * u), px(oy + 0.405 * u)),
                px(0.052 * u),
                hex(0x2eb67d),
                window,
            );
            // Yellow (bottom-right)
            bar(0.54, 0.535, 0.24, 0.105, hex(0xecb22e), window);
            paint::paint_circle(
                point(px(ox + 0.595 * u), px(oy + 0.725 * u)),
                px(0.052 * u),
                hex(0xecb22e),
                window,
            );
            // Pink-red (bottom-left)
            bar(0.36, 0.54, 0.105, 0.24, hex(0xe01e5a), window);
            paint::paint_circle(
                point(px(ox + 0.275 * u), px(oy + 0.595 * u)),
                px(0.052 * u),
                hex(0xe01e5a),
                window,
            );
        }
        AppIcon::Gmail => {
            // Left blue leg
            paint_polygon(
                &[(0.20, 0.34), (0.31, 0.43), (0.31, 0.74), (0.20, 0.74)],
                bounds.origin,
                u,
                hex(0x4285f4),
                window,
            );
            // Right green leg
            paint_polygon(
                &[(0.69, 0.43), (0.80, 0.34), (0.80, 0.74), (0.69, 0.74)],
                bounds.origin,
                u,
                hex(0x34a853),
                window,
            );
            // Left red corner
            paint_polygon(
                &[(0.20, 0.27), (0.31, 0.27), (0.31, 0.43), (0.20, 0.34)],
                bounds.origin,
                u,
                hex(0xc5221f),
                window,
            );
            // Right yellow corner
            paint_polygon(
                &[(0.69, 0.27), (0.80, 0.27), (0.80, 0.34), (0.69, 0.43)],
                bounds.origin,
                u,
                hex(0xfbbc04),
                window,
            );
            // Center red M chevron
            paint_polygon(
                &[
                    (0.31, 0.29),
                    (0.50, 0.45),
                    (0.69, 0.29),
                    (0.69, 0.43),
                    (0.50, 0.59),
                    (0.31, 0.43),
                ],
                bounds.origin,
                u,
                hex(0xea4335),
                window,
            );
        }
        AppIcon::Figma => {
            let cell_r = 0.098 * u;
            let d = cell_r * 2.0;
            let x_l = ox + 0.5 * u - d;
            let x_r = ox + 0.5 * u;
            let y0 = oy + 0.5 * u - 1.5 * d;
            let y1 = y0 + d;
            let y2 = y1 + d;

            let draw_pill = |x: f32, y: f32, col: Hsla, win: &mut Window| {
                paint::paint_rounded(
                    Bounds::new(point(px(x), px(y)), size(px(d), px(d))),
                    px(cell_r),
                    col,
                    win,
                );
            };
            draw_pill(x_l, y0, hex(0xf24e1e), window);
            draw_pill(x_r, y0, hex(0xff7262), window);
            draw_pill(x_l, y1, hex(0xa259ff), window);
            paint::paint_circle(
                point(px(x_r + cell_r), px(y1 + cell_r)),
                px(cell_r),
                hex(0x1abcfe),
                window,
            );
            draw_pill(x_l, y2, hex(0x0acf83), window);
        }
        AppIcon::Framer => {
            paint_polygon(
                &[(0.27, 0.20), (0.73, 0.20), (0.73, 0.41), (0.50, 0.41)],
                bounds.origin,
                u,
                hex(0xffffff),
                window,
            );
            paint_polygon(
                &[(0.27, 0.41), (0.50, 0.41), (0.73, 0.62), (0.27, 0.62)],
                bounds.origin,
                u,
                hex(0xffffff),
                window,
            );
            paint_polygon(
                &[(0.27, 0.62), (0.50, 0.62), (0.50, 0.83)],
                bounds.origin,
                u,
                hex(0xffffff),
                window,
            );
        }
        AppIcon::ClickUp => {
            // Upper pink-to-gold chevron
            paint_polygon(
                &[
                    (0.24, 0.46),
                    (0.50, 0.23),
                    (0.76, 0.46),
                    (0.68, 0.54),
                    (0.50, 0.37),
                    (0.32, 0.54),
                ],
                bounds.origin,
                u,
                hex(0xff3898),
                window,
            );
            paint_polygon(
                &[(0.50, 0.23), (0.76, 0.46), (0.68, 0.54), (0.50, 0.37)],
                bounds.origin,
                u,
                hex(0xffb800),
                window,
            );
            // Lower violet-to-cyan smile curve
            let mut pb = PathBuilder::stroke(px((0.105 * u).max(1.5)));
            pb.move_to(point(px(ox + 0.27 * u), px(oy + 0.63 * u)));
            pb.line_to(point(px(ox + 0.38 * u), px(oy + 0.72 * u)));
            pb.line_to(point(px(ox + 0.50 * u), px(oy + 0.75 * u)));
            pb.line_to(point(px(ox + 0.62 * u), px(oy + 0.72 * u)));
            pb.line_to(point(px(ox + 0.73 * u), px(oy + 0.63 * u)));
            if let Ok(path) = pb.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        90.0,
                        linear_color_stop(hex(0x8930fd), 0.0),
                        linear_color_stop(hex(0x49ccf9), 1.0),
                    ),
                );
            }
        }
    }
}

/* ---------- Minimalist illustrated character avatars ---------- */

fn avatar_el(kind: AvatarKind, diameter_art: f32, s: f32, look: Look) -> AnyElement {
    let d = diameter_art * s;
    div()
        .flex_none()
        .w(px(d))
        .h(px(d))
        .rounded_full()
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    paint_avatar_canvas(kind, bounds, look, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint_avatar_canvas(kind: AvatarKind, bounds: Bounds<Pixels>, look: Look, window: &mut Window) {
    let d = bounds.size.width.as_f32();
    let r = d * 0.5;
    let cx = bounds.center().x.as_f32();
    let cy = bounds.center().y.as_f32();

    // Pastel circle backdrop
    paint::paint_circle(bounds.center(), px(r), look.avatar_bg(kind), window);

    let (shirt, skin, hair, glasses) = match kind {
        AvatarKind::Yellow => (hex(0xf59e0b), hex(0xf6c5a2), hex(0x3e2723), true),
        AvatarKind::Purple => (hex(0x7c3aed), hex(0xf2bca0), hex(0x26203a), false),
        AvatarKind::Pink => (hex(0xec4899), hex(0xd89b74), hex(0x1f1b24), false),
    };

    // Shoulders
    let sh_b = Bounds::new(
        point(px(cx - 0.34 * d), px(cy + 0.18 * d)),
        size(px(0.68 * d), px(0.46 * d)),
    );
    paint::paint_rounded(sh_b, px(0.24 * d), shirt, window);

    // Hair back volume
    let hair_r = match kind {
        AvatarKind::Yellow => 0.23 * d,
        AvatarKind::Purple => 0.25 * d,
        AvatarKind::Pink => 0.26 * d,
    };
    paint::paint_circle(point(px(cx), px(cy - 0.08 * d)), px(hair_r), hair, window);

    // Head
    paint::paint_circle(point(px(cx), px(cy - 0.04 * d)), px(0.20 * d), skin, window);

    // Hair bangs / top cap
    let cap_b = Bounds::new(
        point(px(cx - 0.20 * d), px(cy - 0.26 * d)),
        size(px(0.40 * d), px(0.14 * d)),
    );
    paint::paint_rounded(cap_b, px(0.08 * d), hair, window);

    // Eyes
    let eye_col = hex(0x1f1b24);
    let eye_r = px((0.022 * d).max(0.8));
    let lx = cx - 0.072 * d;
    let rx = cx + 0.072 * d;
    let ey = cy - 0.04 * d;
    paint::paint_circle(point(px(lx), px(ey)), eye_r, eye_col, window);
    paint::paint_circle(point(px(rx), px(ey)), eye_r, eye_col, window);

    // Glasses on Yellow PM character
    if glasses {
        let rim_w = px((0.018 * d).max(0.7));
        for gx in [lx, rx] {
            let gr = 0.056 * d;
            let mut pb = PathBuilder::stroke(rim_w);
            let segs = 12usize;
            for i in 0..=segs {
                let a = (i as f32 / segs as f32) * TAU;
                let p = point(px(gx + gr * a.cos()), px(ey + gr * a.sin()));
                if i == 0 {
                    pb.move_to(p);
                } else {
                    pb.line_to(p);
                }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, hex(0x27272a));
            }
        }
        let mut bridge = PathBuilder::stroke(rim_w);
        bridge.move_to(point(px(lx + 0.052 * d), px(ey)));
        bridge.line_to(point(px(rx - 0.052 * d), px(ey)));
        if let Ok(path) = bridge.build() {
            window.paint_path(path, hex(0x27272a));
        }
    }

    // Gentle smile
    let mut smile = PathBuilder::stroke(px((0.020 * d).max(0.75)));
    smile.move_to(point(px(cx - 0.055 * d), px(cy + 0.045 * d)));
    smile.line_to(point(px(cx), px(cy + 0.072 * d)));
    smile.line_to(point(px(cx + 0.055 * d), px(cy + 0.045 * d)));
    if let Ok(path) = smile.build() {
        window.paint_path(path, rgba(31, 27, 36, 0.7));
    }
}

/* ---------- Card layout helpers (settled native GPUI cards) ---------- */

#[allow(clippy::too_many_arguments)]
fn card_shell(
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    radius: f32,
    alpha: f32,
    s: f32,
    look: Look,
) -> gpui_kit::Div {
    let border_w = (look.card_border_w * s).max(0.75);
    div()
        .absolute()
        .left(px(left * s))
        .top(px(top * s))
        .w(px(w * s))
        .h(px(h * s))
        .rounded(px(radius * s))
        .bg(look.card_bg)
        .border(px(border_w))
        .border_color(look.card_border)
        .shadow(vec![BoxShadow {
            color: look.card_shadow,
            offset: point(px(0.), px(6.0 * s)),
            blur_radius: px(14.0 * s),
            spread_radius: px(0.),
            inset: false,
        }])
        .opacity(alpha)
}

fn tech_stack_row(icons: &[AppIcon], s: f32, look: Look) -> AnyElement {
    let pill_border = (1.72 * s).max(0.75);
    let pill = div()
        .flex_none()
        .h(px(TILE_SIZE * s))
        .px(px(18.0 * s))
        .rounded(px(TILE_RADIUS * s))
        .bg(look.pill_bg)
        .border(px(pill_border))
        .border_color(look.pill_border)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(PILL_TEXT_SIZE * s))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(PILL_TEXT_SIZE * 1.2 * s))
        .text_color(look.pill_text)
        .whitespace_nowrap()
        .child("Tech-Stack");

    let mut row = div().flex().items_center().gap(px(14.0 * s)).child(pill);
    for &ic in icons {
        row = row.child(app_icon_tile(ic, s, look));
    }
    row.into_any_element()
}

fn vertical_divider(local_x: f32, local_y: f32, s: f32, look: Look) -> AnyElement {
    div()
        .absolute()
        .left(px(local_x * s))
        .top(px(local_y * s))
        .w(px((2.0 * s).max(1.0)))
        .h(px(60.0 * s))
        .bg(look.divider)
        .into_any_element()
}

fn render_client_card(sample: &TimelineSample, s: f32, look: Look) -> Option<AnyElement> {
    if sample.client_alpha <= 0.005 {
        return None;
    }
    let card = card_shell(
        807.0,
        152.0 + sample.client_dy,
        652.0,
        138.0,
        CARD_RADIUS,
        sample.client_alpha,
        s,
        look,
    )
    .child(
        div()
            .absolute()
            .left(px(44.0 * s))
            .top(px(37.0 * s))
            .h(px(TILE_SIZE * s))
            .flex()
            .items_center()
            .gap(px(14.0 * s))
            .child(
                div()
                    .text_size(px(TITLE_SIZE * s))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(TITLE_SIZE * 1.15 * s))
                    .text_color(look.title)
                    .whitespace_nowrap()
                    .child("Client:"),
            )
            .child(app_icon_tile(AppIcon::Unify, s, look))
            .child(
                div()
                    .text_size(px(TITLE_SIZE * s))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(TITLE_SIZE * 1.15 * s))
                    .text_color(look.title)
                    .whitespace_nowrap()
                    .child("Unify"),
            ),
    )
    .child(vertical_divider(351.0, 39.0, s, look))
    .child(
        div()
            .absolute()
            .left(px(374.0 * s))
            .top(px(54.0 * s))
            .text_size(px(SUB_SIZE * s))
            .font_weight(FontWeight::NORMAL)
            .line_height(px(SUB_SIZE * 1.2 * s))
            .text_color(look.sub)
            .whitespace_nowrap()
            .child("Onboarded: 25 Jun"),
    );

    Some(card.into_any_element())
}

fn render_task_card(sample: &TimelineSample, s: f32, look: Look) -> Option<AnyElement> {
    if sample.task_alpha <= 0.005 {
        return None;
    }
    let card = card_shell(
        841.0,
        359.0 + sample.task_dy,
        584.0,
        281.0,
        CARD_RADIUS,
        sample.task_alpha,
        s,
        look,
    )
    .child(
        div()
            .absolute()
            .left(px(44.0 * s))
            .top(px(44.0 * s))
            .text_size(px(TITLE_SIZE * s))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(TITLE_SIZE * 1.15 * s))
            .text_color(look.title)
            .whitespace_nowrap()
            .child("Task: Web Design"),
    )
    .child(
        div()
            .absolute()
            .left(px(44.0 * s))
            .top(px(102.0 * s))
            .text_size(px(SUB_SIZE * s))
            .font_weight(FontWeight::NORMAL)
            .line_height(px(SUB_SIZE * 1.2 * s))
            .text_color(look.sub)
            .whitespace_nowrap()
            .child("Assigned to "),
    )
    .child(
        div()
            .absolute()
            .left(px(195.0 * s))
            .top(px(92.0 * s))
            .child(avatar_el(AvatarKind::Yellow, AVATAR_SM, s, look)),
    )
    .child(
        div()
            .absolute()
            .left(px(251.0 * s))
            .top(px(92.0 * s))
            .child(avatar_el(AvatarKind::Purple, AVATAR_SM, s, look)),
    )
    .child(
        div()
            .absolute()
            .left(px(42.0 * s))
            .top(px(167.0 * s))
            .child(tech_stack_row(
                &[
                    AppIcon::Slack,
                    AppIcon::Gmail,
                    AppIcon::Figma,
                    AppIcon::Framer,
                    AppIcon::ClickUp,
                ],
                s,
                look,
            )),
    );

    Some(card.into_any_element())
}

fn render_notes_card(sample: &TimelineSample, s: f32, look: Look) -> Option<AnyElement> {
    if sample.notes_alpha <= 0.005 {
        return None;
    }
    let card = card_shell(
        1493.0,
        428.0 + sample.notes_dy,
        615.0,
        138.0,
        CARD_RADIUS,
        sample.notes_alpha,
        s,
        look,
    )
    .child(
        div()
            .absolute()
            .left(px(38.0 * s))
            .top(px(37.0 * s))
            .child(app_icon_tile(AppIcon::Unify, s, look)),
    )
    .child(
        div()
            .absolute()
            .left(px(110.0 * s))
            .top(px(44.0 * s))
            .text_size(px(TITLE_SIZE * s))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(TITLE_SIZE * 1.15 * s))
            .text_color(look.title)
            .whitespace_nowrap()
            .child("Client Notes"),
    )
    .child(vertical_divider(343.0, 39.0, s, look))
    .child(
        div()
            .absolute()
            .left(px(364.0 * s))
            .top(px(55.0 * s))
            .text_size(px(SUB_SIZE * s))
            .font_weight(FontWeight::NORMAL)
            .line_height(px(SUB_SIZE * 1.2 * s))
            .text_color(look.sub)
            .whitespace_nowrap()
            .child("Updated: Today"),
    );

    Some(card.into_any_element())
}

fn render_roles_pill(sample: &TimelineSample, s: f32, look: Look) -> Option<AnyElement> {
    if sample.roles_alpha <= 0.005 {
        return None;
    }
    let pill = card_shell(
        1497.0,
        783.0,
        272.0,
        89.0,
        ROLES_RADIUS,
        sample.roles_alpha,
        s,
        look,
    )
    .flex()
    .items_center()
    .justify_center()
    .text_size(px(SUB_SIZE * s))
    .font_weight(FontWeight::MEDIUM)
    .line_height(px(SUB_SIZE * 1.2 * s))
    .text_color(look.sub)
    .whitespace_nowrap()
    .child("Assigned Roles");

    Some(pill.into_any_element())
}

#[allow(clippy::too_many_arguments)]
fn render_role_card(
    top: f32,
    alpha: f32,
    avatar: AvatarKind,
    title: &'static str,
    subtitle: &'static str,
    icons: &[AppIcon],
    s: f32,
    look: Look,
) -> Option<AnyElement> {
    if alpha <= 0.005 {
        return None;
    }
    let card = card_shell(1335.0, top, 584.0, 281.0, CARD_RADIUS, alpha, s, look)
        .child(
            div()
                .absolute()
                .left(px(42.0 * s))
                .top(px(49.0 * s))
                .child(avatar_el(avatar, AVATAR_LG, s, look)),
        )
        .child(
            div()
                .absolute()
                .left(px(167.0 * s))
                .top(px(56.0 * s))
                .text_size(px(TITLE_SIZE * s))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(TITLE_SIZE * 1.15 * s))
                .text_color(look.title)
                .whitespace_nowrap()
                .child(title),
        )
        .child(
            div()
                .absolute()
                .left(px(166.0 * s))
                .top(px(108.0 * s))
                .text_size(px(SUB_SIZE * s))
                .font_weight(FontWeight::NORMAL)
                .line_height(px(SUB_SIZE * 1.2 * s))
                .text_color(look.sub)
                .whitespace_nowrap()
                .child(subtitle),
        )
        .child(
            div()
                .absolute()
                .left(px(42.0 * s))
                .top(px(170.0 * s))
                .child(tech_stack_row(icons, s, look)),
        );

    Some(card.into_any_element())
}

fn render_subtasks_settled(sample: &TimelineSample, s: f32, look: Look) -> Vec<AnyElement> {
    if sample.addon_alpha <= 0.005 {
        return Vec::new();
    }
    let dx = sample.addon_dx;
    let dy = sample.addon_dy;

    let back = card_shell(
        264.75 + dx,
        816.85 + dy,
        702.0,
        340.0,
        CARD_RADIUS,
        sample.addon_alpha,
        s,
        look,
    )
    .child(
        div()
            .absolute()
            .left(px(44.0 * s))
            .top(px(36.0 * s))
            .text_size(px(TITLE_SIZE * s))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(TITLE_SIZE * 1.15 * s))
            .text_color(look.title)
            .whitespace_nowrap()
            .child("Subtasks: List Below"),
    )
    .child(
        div()
            .absolute()
            .left(px(44.0 * s))
            .top(px(94.0 * s))
            .text_size(px(SUB_SIZE * s))
            .font_weight(FontWeight::NORMAL)
            .line_height(px(SUB_SIZE * 1.2 * s))
            .text_color(look.sub)
            .whitespace_nowrap()
            .child("Assigned to "),
    )
    .child(
        div()
            .absolute()
            .left(px(195.0 * s))
            .top(px(84.0 * s))
            .child(avatar_el(AvatarKind::Yellow, AVATAR_SM, s, look)),
    )
    .child(
        div()
            .absolute()
            .left(px(251.0 * s))
            .top(px(84.0 * s))
            .child(avatar_el(AvatarKind::Purple, AVATAR_SM, s, look)),
    )
    .child(
        div()
            .absolute()
            .left(px(307.0 * s))
            .top(px(84.0 * s))
            .child(avatar_el(AvatarKind::Pink, AVATAR_SM, s, look)),
    );

    let front = card_shell(
        293.34 + dx,
        973.67 + dy,
        644.82,
        281.0,
        CARD_RADIUS,
        sample.addon_alpha,
        s,
        look,
    )
    .child(
        div()
            .absolute()
            .left(px(42.0 * s))
            .top(px(44.0 * s))
            .text_size(px(TITLE_SIZE * s))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(TITLE_SIZE * 1.15 * s))
            .text_color(look.title)
            .whitespace_nowrap()
            .child("Subtask 1: Create Wireframe"),
    )
    .child(
        div()
            .absolute()
            .left(px(42.0 * s))
            .top(px(102.0 * s))
            .text_size(px(SUB_SIZE * s))
            .font_weight(FontWeight::NORMAL)
            .line_height(px(SUB_SIZE * 1.2 * s))
            .text_color(look.sub)
            .whitespace_nowrap()
            .child("Assigned to "),
    )
    .child(
        div()
            .absolute()
            .left(px(193.0 * s))
            .top(px(92.0 * s))
            .child(avatar_el(AvatarKind::Purple, AVATAR_SM, s, look)),
    )
    .child(
        div()
            .absolute()
            .left(px(42.0 * s))
            .top(px(167.0 * s))
            .child(tech_stack_row(
                &[
                    AppIcon::Slack,
                    AppIcon::Gmail,
                    AppIcon::Figma,
                    AppIcon::Framer,
                ],
                s,
                look,
            )),
    );

    vec![back.into_any_element(), front.into_any_element()]
}

/* ---------- Tilted Subtasks sprite (for mid-drag 6.86deg -> 0deg) ---------- */

const ADDON_PAD_ART: f32 = 72.0;
const ADDON_BOX_X0: f32 = 264.75 - ADDON_PAD_ART;
const ADDON_BOX_Y0: f32 = 816.85 - ADDON_PAD_ART;
const ADDON_BOX_W: f32 = 702.0 + ADDON_PAD_ART * 2.0;
const ADDON_BOX_H: f32 = (973.67 + 281.0 - 816.85) + ADDON_PAD_ART * 2.0;
const ADDON_PIVOT_X: f32 = 264.75 + 351.0;
const ADDON_PIVOT_Y: f32 = 816.85 + (973.67 + 281.0 - 816.85) * 0.5;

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
fn rounded_rect_sdf(x: f32, y: f32, rect: [f32; 4], r: f32) -> f32 {
    let cx = rect[0] + rect[2] * 0.5;
    let cy = rect[1] + rect[3] * 0.5;
    let hx = rect[2] * 0.5 - r;
    let hy = rect[3] * 0.5 - r;
    let qx = (x - cx).abs() - hx;
    let qy = (y - cy).abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn stamp_rounded_card(
    buf: &mut CachedAddonBase,
    rect_art: [f32; 4],
    radius_art: f32,
    fill: [f32; 4],
    border: [f32; 4],
    border_w_art: f32,
) {
    let s = buf.scale;
    let x0 = (((rect_art[0] - ADDON_BOX_X0 - 4.0) * s).floor().max(0.0) as usize).min(buf.w);
    let x1 = (((rect_art[0] + rect_art[2] - ADDON_BOX_X0 + 4.0) * s)
        .ceil()
        .max(0.0) as usize)
        .min(buf.w);
    let y0 = (((rect_art[1] - ADDON_BOX_Y0 - 4.0) * s).floor().max(0.0) as usize).min(buf.h);
    let y1 = (((rect_art[1] + rect_art[3] - ADDON_BOX_Y0 + 4.0) * s)
        .ceil()
        .max(0.0) as usize)
        .min(buf.h);

    let fill_rgb = [fill[0], fill[1], fill[2]];
    let border_rgb = [border[0], border[1], border[2]];
    let half_bw = (border_w_art * s * 0.5).max(0.5);

    for py in y0..y1 {
        let ay = ADDON_BOX_Y0 + (py as f32 + 0.5) / s;
        let row = py * buf.w;
        for px_i in x0..x1 {
            let ax = ADDON_BOX_X0 + (px_i as f32 + 0.5) / s;
            let d = rounded_rect_sdf(ax, ay, rect_art, radius_art);
            let cov = (0.5 - d * s).clamp(0.0, 1.0);
            if cov > 0.0 {
                over_pm(&mut buf.pm[row + px_i], fill_rgb, cov * fill[3]);
            }
            let d_px = d.abs() * s;
            let b_cov = ((half_bw + 0.5 - d_px).min(1.0)).clamp(0.0, 1.0);
            if b_cov > 0.0 {
                over_pm(&mut buf.pm[row + px_i], border_rgb, b_cov * border[3]);
            }
        }
    }
}

fn stamp_circle(buf: &mut CachedAddonBase, cx_art: f32, cy_art: f32, r_art: f32, col: [f32; 4]) {
    let s = buf.scale;
    let cx = (cx_art - ADDON_BOX_X0) * s;
    let cy = (cy_art - ADDON_BOX_Y0) * s;
    let r = r_art * s;
    let x0 = (cx - r - 1.5).floor().max(0.0) as usize;
    let x1 = ((cx + r + 1.5).ceil() as usize).min(buf.w);
    let y0 = (cy - r - 1.5).floor().max(0.0) as usize;
    let y1 = ((cy + r + 1.5).ceil() as usize).min(buf.h);
    let rgb = [col[0], col[1], col[2]];
    for py in y0..y1 {
        let dy = py as f32 + 0.5 - cy;
        let row = py * buf.w;
        for px_i in x0..x1 {
            let dist = (px_i as f32 + 0.5 - cx).hypot(dy);
            let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                over_pm(&mut buf.pm[row + px_i], rgb, cov * col[3]);
            }
        }
    }
}

fn stamp_avatar_pm(
    buf: &mut CachedAddonBase,
    kind: AvatarKind,
    left_art: f32,
    top_art: f32,
    look: Look,
) {
    let r = AVATAR_SM * 0.5;
    let cx = left_art + r;
    let cy = top_art + r;
    stamp_circle(buf, cx, cy, r, hsla_arr(look.avatar_bg(kind)));
    let (shirt, skin, hair) = match kind {
        AvatarKind::Yellow => (hex(0xf59e0b), hex(0xf6c5a2), hex(0x3e2723)),
        AvatarKind::Purple => (hex(0x7c3aed), hex(0xf2bca0), hex(0x26203a)),
        AvatarKind::Pink => (hex(0xec4899), hex(0xd89b74), hex(0x1f1b24)),
    };
    stamp_circle(buf, cx, cy + r * 0.55, r * 0.54, hsla_arr(shirt));
    stamp_circle(buf, cx, cy - r * 0.16, r * 0.48, hsla_arr(hair));
    stamp_circle(buf, cx, cy - r * 0.06, r * 0.39, hsla_arr(skin));
    stamp_circle(
        buf,
        cx - r * 0.14,
        cy - r * 0.08,
        r * 0.055,
        hsla_arr(hex(0x1f1b24)),
    );
    stamp_circle(
        buf,
        cx + r * 0.14,
        cy - r * 0.08,
        r * 0.055,
        hsla_arr(hex(0x1f1b24)),
    );
}

fn stamp_app_tile_pm(
    buf: &mut CachedAddonBase,
    icon: AppIcon,
    left_art: f32,
    top_art: f32,
    look: Look,
) {
    let bg = match icon {
        AppIcon::Slack => hex(0x4b144b),
        AppIcon::Gmail | AppIcon::ClickUp => look.tile_light_bg,
        AppIcon::Figma => hex(0x181a1c),
        AppIcon::Framer => hex(0x217ef0),
        AppIcon::Unify => look.unify_bg,
    };
    stamp_rounded_card(
        buf,
        [left_art, top_art, TILE_SIZE, TILE_SIZE],
        TILE_RADIUS,
        hsla_arr(bg),
        hsla_arr(look.tile_ring),
        2.0,
    );
    let cx = left_art + TILE_SIZE * 0.5;
    let cy = top_art + TILE_SIZE * 0.5;
    match icon {
        AppIcon::Slack => {
            stamp_circle(buf, cx - 7.0, cy - 7.0, 5.2, hsla_arr(hex(0x36c5f0)));
            stamp_circle(buf, cx + 7.0, cy - 7.0, 5.2, hsla_arr(hex(0x2eb67d)));
            stamp_circle(buf, cx + 7.0, cy + 7.0, 5.2, hsla_arr(hex(0xecb22e)));
            stamp_circle(buf, cx - 7.0, cy + 7.0, 5.2, hsla_arr(hex(0xe01e5a)));
        }
        AppIcon::Gmail => {
            stamp_rounded_card(
                buf,
                [left_art + 11.0, top_art + 15.0, 7.0, 24.0],
                2.0,
                hsla_arr(hex(0x4285f4)),
                [0.0; 4],
                0.0,
            );
            stamp_rounded_card(
                buf,
                [left_art + 35.8, top_art + 15.0, 7.0, 24.0],
                2.0,
                hsla_arr(hex(0x34a853)),
                [0.0; 4],
                0.0,
            );
            stamp_rounded_card(
                buf,
                [left_art + 16.0, top_art + 16.0, 21.8, 12.0],
                3.0,
                hsla_arr(hex(0xea4335)),
                [0.0; 4],
                0.0,
            );
        }
        AppIcon::Figma => {
            let r = 5.2;
            stamp_circle(buf, cx - r, cy - 2.0 * r, r, hsla_arr(hex(0xf24e1e)));
            stamp_circle(buf, cx + r, cy - 2.0 * r, r, hsla_arr(hex(0xff7262)));
            stamp_circle(buf, cx - r, cy, r, hsla_arr(hex(0xa259ff)));
            stamp_circle(buf, cx + r, cy, r, hsla_arr(hex(0x1abcfe)));
            stamp_circle(buf, cx - r, cy + 2.0 * r, r, hsla_arr(hex(0x0acf83)));
        }
        AppIcon::Framer => {
            stamp_rounded_card(
                buf,
                [left_art + 14.5, top_art + 12.0, 24.8, 10.0],
                1.5,
                hsla_arr(hex(0xffffff)),
                [0.0; 4],
                0.0,
            );
            stamp_rounded_card(
                buf,
                [left_art + 14.5, top_art + 22.0, 24.8, 10.0],
                1.5,
                hsla_arr(hex(0xffffff)),
                [0.0; 4],
                0.0,
            );
            stamp_rounded_card(
                buf,
                [left_art + 14.5, top_art + 32.0, 12.4, 10.0],
                1.5,
                hsla_arr(hex(0xffffff)),
                [0.0; 4],
                0.0,
            );
        }
        AppIcon::ClickUp | AppIcon::Unify => {
            stamp_circle(buf, cx, cy, 10.0, hsla_arr(look.unify_ink));
        }
    }
}

struct StampText<'a> {
    text: &'a str,
    x_art: f32,
    y_art: f32,
    size_art: f32,
    weight: FontWeight,
    color: Hsla,
}

fn stamp_text_pm(
    buf: &mut CachedAddonBase,
    spec: &StampText<'_>,
    font_family: &SharedString,
    window: &mut Window,
) {
    let s = buf.scale;
    let font_px = spec.size_art * s;
    let mut f = font(font_family.clone());
    f.weight = spec.weight;
    let text = SharedString::from(spec.text.to_owned());
    let run = TextRun {
        len: text.len(),
        font: f,
        color: Hsla::black(),
        ..Default::default()
    };
    let line = window
        .text_system()
        .shape_line(text, px(font_px), &[run], None);
    let font_bytes = crate::inter_font_bytes(spec.weight);
    let Some(font_ref) = FontRef::from_index(font_bytes, 0) else {
        return;
    };
    let mut ctx = ScaleContext::new();
    let mut scaler = ctx.builder(font_ref).size(font_px).hint(false).build();
    let mut glyph_img = SwashImage::new();
    let sources = [Source::Outline];
    let col = hsla_arr(spec.color);
    let rgb = [col[0], col[1], col[2]];
    let ox = (spec.x_art - ADDON_BOX_X0) * s;
    let oy = (spec.y_art - ADDON_BOX_Y0) * s + line.ascent.as_f32();

    for run in &line.runs {
        for glyph in &run.glyphs {
            let gid = u16::try_from(glyph.id.0).unwrap_or(0);
            let gx = ox + glyph.position.x.as_f32();
            let gy = oy + glyph.position.y.as_f32();
            let fx = gx - gx.floor();
            let fy = -(gy - gy.floor());

            glyph_img.clear();
            let ok = Render::new(&sources)
                .format(Format::Alpha)
                .offset(Vector::new(fx, fy))
                .render_into(&mut scaler, gid, &mut glyph_img);
            if !ok || glyph_img.placement.width == 0 || glyph_img.placement.height == 0 {
                continue;
            }
            let left = gx.floor() as i32 + glyph_img.placement.left;
            let top = gy.floor() as i32 - glyph_img.placement.top;
            let gw = glyph_img.placement.width as i32;
            let gh = glyph_img.placement.height as i32;
            for row in 0..gh {
                let dy = top + row;
                if dy < 0 || dy >= buf.h as i32 {
                    continue;
                }
                let dst_row = (dy as usize) * buf.w;
                for col_i in 0..gw {
                    let dx = left + col_i;
                    if dx < 0 || dx >= buf.w as i32 {
                        continue;
                    }
                    let a8 = glyph_img.data[(row * gw + col_i) as usize];
                    if a8 > 0 {
                        over_pm(
                            &mut buf.pm[dst_row + dx as usize],
                            rgb,
                            (a8 as f32 / 255.0) * col[3],
                        );
                    }
                }
            }
        }
    }
}

fn build_addon_base(
    scale: f32,
    look: Look,
    font_family: &SharedString,
    window: &mut Window,
) -> CachedAddonBase {
    let w = (ADDON_BOX_W * scale).round().max(32.0) as usize;
    let h = (ADDON_BOX_H * scale).round().max(32.0) as usize;
    let mut buf = CachedAddonBase {
        w,
        h,
        scale,
        pm: vec![[0.0_f32; 4]; w * h],
    };

    // Back card pf-sq9: (264.75, 816.85, 702, 340)
    stamp_rounded_card(
        &mut buf,
        [264.75, 816.85, 702.0, 340.0],
        CARD_RADIUS,
        hsla_arr(look.card_bg),
        hsla_arr(look.card_border),
        look.card_border_w,
    );
    stamp_text_pm(
        &mut buf,
        &StampText {
            text: "Subtasks: List Below",
            x_art: 264.75 + 44.0,
            y_art: 816.85 + 36.0,
            size_art: TITLE_SIZE,
            weight: FontWeight::MEDIUM,
            color: look.title,
        },
        font_family,
        window,
    );
    stamp_text_pm(
        &mut buf,
        &StampText {
            text: "Assigned to ",
            x_art: 264.75 + 44.0,
            y_art: 816.85 + 94.0,
            size_art: SUB_SIZE,
            weight: FontWeight::NORMAL,
            color: look.sub,
        },
        font_family,
        window,
    );
    stamp_avatar_pm(
        &mut buf,
        AvatarKind::Yellow,
        264.75 + 195.0,
        816.85 + 84.0,
        look,
    );
    stamp_avatar_pm(
        &mut buf,
        AvatarKind::Purple,
        264.75 + 251.0,
        816.85 + 84.0,
        look,
    );
    stamp_avatar_pm(
        &mut buf,
        AvatarKind::Pink,
        264.75 + 307.0,
        816.85 + 84.0,
        look,
    );

    // Front card pf-sq10: (293.34, 973.67, 644.82, 281)
    stamp_rounded_card(
        &mut buf,
        [293.34, 973.67, 644.82, 281.0],
        CARD_RADIUS,
        hsla_arr(look.card_bg),
        hsla_arr(look.card_border),
        look.card_border_w,
    );
    stamp_text_pm(
        &mut buf,
        &StampText {
            text: "Subtask 1: Create Wireframe",
            x_art: 293.34 + 42.0,
            y_art: 973.67 + 44.0,
            size_art: TITLE_SIZE,
            weight: FontWeight::MEDIUM,
            color: look.title,
        },
        font_family,
        window,
    );
    stamp_text_pm(
        &mut buf,
        &StampText {
            text: "Assigned to ",
            x_art: 293.34 + 42.0,
            y_art: 973.67 + 102.0,
            size_art: SUB_SIZE,
            weight: FontWeight::NORMAL,
            color: look.sub,
        },
        font_family,
        window,
    );
    stamp_avatar_pm(
        &mut buf,
        AvatarKind::Purple,
        293.34 + 193.0,
        973.67 + 92.0,
        look,
    );

    // Tech-Stack pill + 4 tiles
    let row_x = 293.34 + 42.0;
    let row_y = 973.67 + 167.0;
    let pill_w = 148.0;
    stamp_rounded_card(
        &mut buf,
        [row_x, row_y, pill_w, TILE_SIZE],
        TILE_RADIUS,
        hsla_arr(look.pill_bg),
        hsla_arr(look.pill_border),
        1.72,
    );
    stamp_text_pm(
        &mut buf,
        &StampText {
            text: "Tech-Stack",
            x_art: row_x + 18.0,
            y_art: row_y + 15.0,
            size_art: PILL_TEXT_SIZE,
            weight: FontWeight::MEDIUM,
            color: look.pill_text,
        },
        font_family,
        window,
    );
    let mut tx = row_x + pill_w + 14.0;
    for icon in [
        AppIcon::Slack,
        AppIcon::Gmail,
        AppIcon::Figma,
        AppIcon::Framer,
    ] {
        stamp_app_tile_pm(&mut buf, icon, tx, row_y, look);
        tx += TILE_SIZE + 14.0;
    }

    buf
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

fn rotate_addon_image(base: &CachedAddonBase, angle_rad: f32) -> Option<Arc<RenderImage>> {
    let wi = base.w;
    let hi = base.h;
    let s = base.scale;
    let (sin_a, cos_a) = angle_rad.sin_cos();
    let mut bgra = vec![0u8; wi * hi * 4];

    for py in 0..hi {
        let ay = ADDON_BOX_Y0 + (py as f32 + 0.5) / s;
        let dy = ay - ADDON_PIVOT_Y;
        let row = py * wi;
        for px_i in 0..wi {
            let ax = ADDON_BOX_X0 + (px_i as f32 + 0.5) / s;
            let dx = ax - ADDON_PIVOT_X;
            let ux = ADDON_PIVOT_X + dx * cos_a + dy * sin_a;
            let uy = ADDON_PIVOT_Y - dx * sin_a + dy * cos_a;
            let fx = (ux - ADDON_BOX_X0) * s;
            let fy = (uy - ADDON_BOX_Y0) * s;
            let [r, g, b, a] = sample_pm_bilinear(&base.pm, wi, hi, fx, fy);
            if a <= 1e-4 {
                continue;
            }
            let inv = 1.0 / a;
            let idx = (row + px_i) * 4;
            bgra[idx] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    let img = RgbaImage::from_raw(wi as u32, hi as u32, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

/* ---------- RenderOnce ---------- */

impl RenderOnce for ProjectFlow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme, self.theme, self.fade_color);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze);
        let replay_token = self.replay_token;

        let state: Entity<FlowState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "pf-state")),
            cx,
            |_, cx| FlowState {
                started: cx.background_executor().now(),
                replay_token,
                root_width: Cell::new(px(0.)),
                backdrop: None,
                addon_base: None,
                addon_rot: None,
            },
        );

        let now = cx.background_executor().now();
        let (measured_w, started) = state.update(cx, |s, _| {
            if s.replay_token != replay_token {
                s.replay_token = replay_token;
                s.started = now;
            }
            (s.root_width.get().as_f32(), s.started)
        });

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if measured_w > 1.0 {
            measured_w
        } else {
            720.0
        };
        let disp_h = disp_w * (ARTBOARD_H / ARTBOARD_W);
        let s = disp_w / ARTBOARD_W;

        let t_secs = if let Some(at) = frozen {
            at.as_secs_f32()
        } else if reduce_motion {
            TIMELINE_TOTAL_MS as f32 / 1000.0
        } else {
            now.saturating_duration_since(started).as_secs_f32()
        };

        if frozen.is_none() && !reduce_motion && t_secs < TIMELINE_TOTAL_MS as f32 / 1000.0 {
            window.request_animation_frame();
        }

        let sample = sample_timeline(t_secs);

        // Build/fetch cached dot matrix & soft radial edge fade images
        let rast_scale = window.scale_factor().clamp(1.0, 2.0);
        let rast_w = ((disp_w * rast_scale).round() as u32).clamp(240, 1156);
        let rast_h = ((rast_w as f32 * (ARTBOARD_H / ARTBOARD_W)).round() as u32).max(160);
        let bd_key = BackdropKey {
            dark: look.dark,
            fade_bits: color_bits(look.fade),
            w: rast_w,
            h: rast_h,
        };
        let (dots_img, fade_img, old_bd) = state.update(cx, |st, _| {
            if let Some((k, ref d, ref f)) = st.backdrop
                && k == bd_key
            {
                return (Some(d.clone()), Some(f.clone()), None);
            }
            let d = build_dot_matrix_image(rast_w, rast_h, look.grid_dot);
            let f = build_edge_fade_image(rast_w, rast_h, look.fade);
            let prev = if let (Some(di), Some(fi)) = (&d, &f) {
                st.backdrop
                    .replace((bd_key, di.clone(), fi.clone()))
                    .map(|(_, od, of)| (od, of))
            } else {
                None
            };
            (d, f, prev)
        });
        if let Some((od, of)) = old_bd {
            let _ = window.drop_image(od);
            let _ = window.drop_image(of);
        }

        // Layer 1: background dot matrix canvas + responsive width observer
        let st_measure = state.clone();
        let explicit_w = self.width;
        let bg_dots_canvas = canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                let st = st_measure.read(cx);
                let prev = st.root_width.get();
                if explicit_w.is_none() && (prev - bounds.size.width).abs() > px(1.) {
                    st.root_width.set(bounds.size.width);
                    let st_r = st_measure.clone();
                    window.on_next_frame(move |_, cx| {
                        st_r.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                if let Some(ref im) = dots_img {
                    let _ = window.paint_image(
                        bounds,
                        bounds,
                        Corners::all(px(0.)),
                        im.clone(),
                        0,
                        false,
                    );
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        // Layer 2: blue connectors painted beneath cards
        let conn_canvas = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                let sc = bounds.size.width.as_f32() / ARTBOARD_W;
                let o = bounds.origin;

                if sample.conn_client_task > 0.005 {
                    let p = slice_polyline(&path_client_to_task(), 0.0, sample.conn_client_task);
                    paint_polyline(&p, o, sc, CONNECTOR_STROKE, look.connector, window);
                }
                if sample.conn_task_notes > 0.005 {
                    let p = slice_polyline(&path_task_to_notes(), 0.0, sample.conn_task_notes);
                    paint_polyline(&p, o, sc, CONNECTOR_STROKE, look.connector, window);
                }
                if sample.conn_task_pm > 0.005 {
                    let p = slice_polyline(&path_task_to_pm(), 0.0, sample.conn_task_pm);
                    paint_polyline(&p, o, sc, CONNECTOR_STROKE, look.connector, window);
                }
                if sample.conn_pm_ux > 0.005 {
                    let p = slice_polyline(&path_pm_to_ux(), 0.0, sample.conn_pm_ux);
                    paint_polyline(&p, o, sc, CONNECTOR_STROKE, look.connector, window);
                }
                if sample.conn_task_subtasks > 0.005 {
                    let p =
                        slice_polyline(&path_task_to_subtasks(), 0.0, sample.conn_task_subtasks);
                    paint_polyline(&p, o, sc, CONNECTOR_STROKE, look.connector, window);
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        // Layer 3: Cards 1..6 + Card 7 (native when settled, rotated RenderImage when tilted)
        let mut cards: Vec<AnyElement> = Vec::with_capacity(9);
        if let Some(c) = render_client_card(&sample, s, look) {
            cards.push(c);
        }
        if let Some(c) = render_task_card(&sample, s, look) {
            cards.push(c);
        }
        if let Some(c) = render_notes_card(&sample, s, look) {
            cards.push(c);
        }
        if let Some(c) = render_roles_pill(&sample, s, look) {
            cards.push(c);
        }
        if let Some(c) = render_role_card(
            910.0 + sample.pm_dy,
            sample.pm_alpha,
            AvatarKind::Yellow,
            "Project Manager",
            "Managing Project Progress",
            &[AppIcon::Slack, AppIcon::Gmail, AppIcon::ClickUp],
            s,
            look,
        ) {
            cards.push(c);
        }
        if let Some(c) = render_role_card(
            1235.0 + sample.ux_dy,
            sample.ux_alpha,
            AvatarKind::Purple,
            "UX Designer",
            "Designing UX Elements",
            &[AppIcon::Slack, AppIcon::Figma, AppIcon::Framer],
            s,
            look,
        ) {
            cards.push(c);
        }

        if sample.addon_alpha > 0.005 {
            if sample.addon_angle_rad.abs() < 1e-4 {
                cards.extend(render_subtasks_settled(&sample, s, look));
            } else {
                let sprite_s = (s * rast_scale).clamp(0.35, 0.90);
                let base_key = AddonBaseKey {
                    dark: look.dark,
                    scale_q: (sprite_s * 1000.0).round() as u32,
                };
                let rot_key = AddonRotKey {
                    base: base_key,
                    angle_mrad: (sample.addon_angle_rad * 1000.0).round() as i32,
                };
                let font_family = theme.font_family.clone();
                let (rot_img, old_rot) = state.update(cx, |st, _| {
                    if let Some((k, ref im)) = st.addon_rot
                        && k == rot_key
                    {
                        return (Some(im.clone()), None);
                    }
                    let need_base = !matches!(st.addon_base, Some((k, _)) if k == base_key);
                    if need_base {
                        let b = build_addon_base(sprite_s, look, &font_family, window);
                        st.addon_base = Some((base_key, b));
                    }
                    let built = st
                        .addon_base
                        .as_ref()
                        .and_then(|(_, b)| rotate_addon_image(b, sample.addon_angle_rad));
                    let old = if let Some(ref im) = built {
                        st.addon_rot
                            .replace((rot_key, im.clone()))
                            .map(|(_, old_im)| old_im)
                    } else {
                        None
                    };
                    (built, old)
                });
                if let Some(old_im) = old_rot {
                    let _ = window.drop_image(old_im);
                }
                if let Some(im) = rot_img {
                    let tilted = div()
                        .absolute()
                        .left(px((ADDON_BOX_X0 + sample.addon_dx) * s))
                        .top(px((ADDON_BOX_Y0 + sample.addon_dy) * s))
                        .w(px(ADDON_BOX_W * s))
                        .h(px(ADDON_BOX_H * s))
                        .opacity(sample.addon_alpha)
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |b: Bounds<Pixels>, (), window: &mut Window, _| {
                                    let _ = window.paint_image(
                                        b,
                                        b,
                                        Corners::all(px(0.)),
                                        im.clone(),
                                        0,
                                        false,
                                    );
                                },
                            )
                            .size_full(),
                        )
                        .into_any_element();
                    cards.push(tilted);
                }
            }
        }

        // Layer 4: junction dots + temporary dashed drag arrow + dragging hand
        let overlay_canvas = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                let sc = bounds.size.width.as_f32() / ARTBOARD_W;
                let o = bounds.origin;

                paint_junction_dot((1133.0, 289.0), sample.dot_client, o, sc, look, window);
                paint_junction_dot((1423.0, 499.0), sample.dot_task_right, o, sc, look, window);
                paint_junction_dot((1133.0, 638.0), sample.dot_task_bottom, o, sc, look, window);
                paint_junction_dot((1627.0, 1188.0), sample.dot_pm_bottom, o, sc, look, window);

                // Temporary dashed curved drag guide (`10 10`)
                if sample.drag_curve_end > sample.drag_curve_start + 0.005 {
                    let guide = path_drag_guide();
                    paint_dashed_polyline(
                        &guide,
                        sample.drag_curve_start,
                        sample.drag_curve_end,
                        10.0,
                        10.0,
                        o,
                        sc,
                        CONNECTOR_STROKE,
                        look.connector,
                        window,
                    );
                }

                // Arrowhead at target end of drag guide
                if sample.drag_arrow_alpha > 0.01 {
                    let guide = path_drag_guide();
                    if guide.len() >= 2 {
                        let tip = guide[guide.len() - 1];
                        let prev = guide[guide.len() - 2];
                        let dx = tip.0 - prev.0;
                        let dy = tip.1 - prev.1;
                        let len = dx.hypot(dy).max(1e-4);
                        let ux = dx / len;
                        let uy = dy / len;
                        let px_n = -uy;
                        let py_n = ux;
                        let a_len = 20.0;
                        let a_w = 13.0;
                        let p_left = (
                            tip.0 - ux * a_len + px_n * a_w,
                            tip.1 - uy * a_len + py_n * a_w,
                        );
                        let p_right = (
                            tip.0 - ux * a_len - px_n * a_w,
                            tip.1 - uy * a_len - py_n * a_w,
                        );
                        paint_polyline(
                            &[p_left, tip, p_right],
                            o,
                            sc,
                            CONNECTOR_STROKE,
                            look.connector.opacity(sample.drag_arrow_alpha),
                            window,
                        );
                    }
                }

                // Dragging hand cursor at (759, 762.73) following addon drag offset
                paint_drag_hand(
                    (759.0 + sample.addon_dx, 762.73 + sample.addon_dy),
                    sample.hand_alpha,
                    sample.hand_gripping,
                    o,
                    sc,
                    window,
                );
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        // Layer 5: soft radial edge fade vignette
        let edge_fade_canvas = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                if let Some(ref im) = fade_img {
                    let _ = window.paint_image(
                        bounds,
                        bounds,
                        Corners::all(px(0.)),
                        im.clone(),
                        0,
                        false,
                    );
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let mut root = div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.label)
            .relative()
            .overflow_hidden()
            .bg(look.canvas_bg)
            .font_family(theme.font_family)
            .h(px(disp_h));

        root = if let Some(w) = self.width {
            root.w(w)
        } else {
            root.w_full()
        };

        root.child(bg_dots_canvas)
            .child(conn_canvas)
            .children(cards)
            .child(overlay_canvas)
            .child(edge_fade_canvas)
            .test_support()
    }
}

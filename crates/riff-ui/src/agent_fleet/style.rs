//! Geometry, color tokens, shadows, formatting helpers, glyphs, and connector
//! curve painting for riff-uiux `AgentFleet`.

use std::f32::consts::{PI, TAU};

use gpui_kit::{App, Bounds, BoxShadow, Hsla, PathBuilder, Pixels, Point, Window, point, px, size};

use crate::paint::{self, Scale, Tap, format_grouped, hex, paint_circle, paint_rounded, rgba};
use crate::theme::{RiffTheme, css_shadow};

use super::FleetStatus;

pub(crate) const MAIN_W: f32 = 300.0;
pub(crate) const CARD_W: f32 = 252.0;
pub(crate) const GAP: f32 = 56.0;
pub(crate) const INDENT: f32 = 32.0;
pub(crate) const MAIN_GAP: f32 = 10.0;
pub(crate) const SUB_GAP: f32 = 10.0;
pub(crate) const CONNECTOR_STROKE: f32 = 1.75;
pub(crate) const JOINT_RADIUS: f32 = 3.25;
pub(crate) const CORNER_RADIUS: f32 = 8.0;
pub(crate) const ANCHOR_Y: f32 = 26.0;
pub(crate) const SPINNER_PERIOD_MS: f32 = 750.0;
pub(crate) const SHIMMER_PERIOD_MS: f32 = 1600.0;

const SPINNER_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"><circle cx="8" cy="8" r="6" opacity="0.25"/><path d="M8 2a6 6 0 0 1 6 6"/></svg>"#;
const SPINNER_SVG_KEY: &str = "riff-agent-fleet-spinner";

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub tray: Hsla,
    pub card: Hsla,
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub chip: Hsla,
    pub accent: Hsla,
    pub link: Hsla,
    pub link_muted: Hsla,
    pub dot: Hsla,
    pub brand_bg: Hsla,
    pub brand_fg: Hsla,
    pub ok_bg: Hsla,
    pub ok_fg: Hsla,
    pub warn_bg: Hsla,
    pub warn_fg: Hsla,
    pub danger_bg: Hsla,
    pub danger_fg: Hsla,
    pub well: Hsla,
    pub dim: f32,
    pub shine: Hsla,
    pub edge_shadow: Vec<BoxShadow>,
    pub avatar_shadow: Vec<BoxShadow>,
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
            let line = hex(0x2a2a2e);
            Self {
                tray: hex(0x19191c),
                card: hex(0x232326),
                ink: hex(0xededed),
                text: hex(0xa1a1a6),
                muted: hex(0x7c7c82),
                faint: hex(0x4a4a50),
                line,
                chip: hex(0x26262a),
                accent: hex(0x4fb0fe),
                link: hex(0x4fb0fe),
                link_muted: hex(0x3a3a40),
                dot: hex(0x111113),
                brand_bg: hex(0x16243f),
                brand_fg: hex(0x8ab4ff),
                ok_bg: hex(0x123020),
                ok_fg: hex(0x5fc88a),
                warn_bg: hex(0x3a2610),
                warn_fg: hex(0xffb35c),
                danger_bg: hex(0x3b1c14),
                danger_fg: hex(0xff8a7a),
                well: hex(0x1c1c1f),
                dim: 0.45,
                shine: hex(0x6a6a70),
                edge_shadow: vec![
                    ring(rgba(255, 255, 255, 0.07)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.35)),
                ],
                avatar_shadow: vec![ring(line), css_shadow(1., 2., 0., rgba(0, 0, 0, 0.3))],
                pop_shadow: vec![
                    ring(rgba(255, 255, 255, 0.10)),
                    css_shadow(12., 32., -8., rgba(0, 0, 0, 0.6)),
                ],
            }
        } else {
            let line = hex(0xececec);
            Self {
                tray: hex(0xf0f0f0),
                card: hex(0xffffff),
                ink: hex(0x171717),
                text: hex(0x6b6b6b),
                muted: hex(0x8a8a8a),
                faint: hex(0xb8b8b8),
                line,
                chip: hex(0xf5f5f5),
                accent: hex(0x4fb0fe),
                link: hex(0x83c7fe),
                link_muted: hex(0xd6d6d6),
                dot: hex(0xffffff),
                brand_bg: hex(0xeaf1ff),
                brand_fg: hex(0x2456d6),
                ok_bg: hex(0xe6f6ed),
                ok_fg: hex(0x1e8a4f),
                warn_bg: hex(0xfff1e0),
                warn_fg: hex(0xb25e00),
                danger_bg: hex(0xfdecea),
                danger_fg: hex(0xc4320a),
                well: hex(0xf5f5f5),
                dim: 0.5,
                shine: hex(0xc4c4c4),
                edge_shadow: vec![
                    ring(rgba(0, 0, 0, 0.06)),
                    css_shadow(1., 2., 0., rgba(0, 0, 0, 0.05)),
                ],
                avatar_shadow: vec![ring(line), css_shadow(1., 2., 0., rgba(0, 0, 0, 0.06))],
                pop_shadow: vec![
                    ring(rgba(0, 0, 0, 0.08)),
                    css_shadow(12., 32., -8., rgba(0, 0, 0, 0.16)),
                ],
            }
        }
    }

    pub fn status_colors(&self, status: FleetStatus) -> (Hsla, Hsla) {
        match status {
            FleetStatus::Running => (self.brand_bg, self.brand_fg),
            FleetStatus::Done => (self.ok_bg, self.ok_fg),
            FleetStatus::Waiting => (self.warn_bg, self.warn_fg),
            FleetStatus::Failed => (self.danger_bg, self.danger_fg),
            FleetStatus::Queued | FleetStatus::Stopped => (self.chip, self.muted),
        }
    }
}

/// Minimum container width required for the 2-column wide layout.
pub(crate) fn wide_threshold(max_depth: usize) -> f32 {
    let extra_levels = max_depth.saturating_sub(1) as f32;
    MAIN_W + GAP + CARD_W + INDENT * extra_levels
}

/// Formats USD spend matching `agent-fleet.tsx`:
/// `< 0` => `-${fmt(-e)}`, `0 < e < 0.005` => `"<$0.01"`, `e < 10` => `"$0.42"`, else `"$1,234"`.
pub fn format_cost(amount: f64) -> String {
    if !amount.is_finite() {
        return "$0.00".to_owned();
    }
    if amount < 0.0 {
        return format!("-{}", format_cost(-amount));
    }
    if amount > 0.0 && amount < 0.005 {
        return "<$0.01".to_owned();
    }
    if amount < 10.0 {
        format!("${amount:.2}")
    } else {
        format!("${}", format_grouped(amount.round() as u64))
    }
}

/// Formats elapsed milliseconds matching `agent-fleet.tsx`:
/// `<60s` => `"{s}s"`, `<60m` => `"{m}m {ss}s"`, `<24h` => `"{h}h {mm}m"`, else `"{d}d {h}h"`.
pub fn format_elapsed(ms: i64) -> String {
    let total_s = (ms.max(0) / 1000) as u64;
    if total_s < 60 {
        return format!("{total_s}s");
    }
    let total_m = total_s / 60;
    let s = total_s % 60;
    if total_m < 60 {
        return format!("{total_m}m {s:02}s");
    }
    let total_h = total_m / 60;
    let m = total_m % 60;
    if total_h < 24 {
        return format!("{total_h}h {m:02}m");
    }
    let d = total_h / 24;
    let h = total_h % 24;
    format!("{d}d {h}h")
}

/// Formats a single step's `took` duration in milliseconds.
pub(crate) fn format_step_took(ms: u64) -> String {
    if ms < 1000 {
        return format!("{ms}ms");
    }
    if ms < 60_000 {
        if ms.is_multiple_of(1000) {
            return format!("{}s", ms / 1000);
        }
        let secs = ms as f64 / 1000.0;
        let s = format!("{secs:.1}");
        return format!("{}s", s.strip_suffix(".0").unwrap_or(&s));
    }
    format_elapsed(ms as i64)
}

/// Extracts up to two uppercase initials from an agent name.
pub(crate) fn initials(name: &str) -> String {
    let mut parts = name.split_whitespace();
    let first = parts
        .next()
        .and_then(|w| w.chars().find(|c| c.is_alphanumeric()));
    let second = parts
        .next()
        .and_then(|w| w.chars().find(|c| c.is_alphanumeric()));
    match (first, second) {
        (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b.to_uppercase()),
        (Some(a), None) => a.to_uppercase().to_string(),
        _ => "A".to_owned(),
    }
}

/// Paints the 4-point header sparkle glyph inside `bounds` (14×14).
pub(crate) fn paint_sparkle(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 14.0;
    let p = |x: f32, y: f32| bounds.origin + point(px(x * s), px(y * s));
    let mut pb = PathBuilder::fill();
    pb.move_to(p(7.0, 1.0));
    pb.cubic_bezier_to(p(13.0, 7.0), p(7.6, 5.2), p(8.8, 6.4));
    pb.cubic_bezier_to(p(7.0, 13.0), p(8.8, 7.6), p(7.6, 8.8));
    pb.cubic_bezier_to(p(1.0, 7.0), p(6.4, 8.8), p(5.2, 7.6));
    pb.cubic_bezier_to(p(7.0, 1.0), p(5.2, 6.4), p(6.4, 5.2));
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Paints the 12×12 status glyph for [`FleetStatus`].
pub(crate) fn paint_status_glyph(
    status: FleetStatus,
    bounds: Bounds<Pixels>,
    color: Hsla,
    spin_angle: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let s = bounds.size.width.as_f32() / 12.0;
    let p = |x: f32, y: f32| bounds.origin + point(px(x * s), px(y * s));

    match status {
        FleetStatus::Running => {
            let scale = Scale {
                center: bounds.center(),
                factor: 1.0,
            };
            let taps = [Tap {
                offset: Point::default(),
                weight: 1.0,
            }];
            paint::paint_icon(
                &SPINNER_SVG_KEY.into(),
                Some(SPINNER_SVG),
                bounds,
                color,
                scale,
                1.0,
                spin_angle,
                &taps,
                window,
                cx,
            );
        }
        FleetStatus::Done => {
            let sw = px(1.5 * s);
            let cap = sw * 0.5;
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(2.6, 6.2));
            pb.line_to(p(5.0, 8.6));
            pb.line_to(p(9.5, 3.7));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(2.6, 6.2), cap, color, window);
            paint_circle(p(9.5, 3.7), cap, color, window);
        }
        FleetStatus::Failed => {
            let sw = px(1.25 * s);
            let mut tri = PathBuilder::stroke(sw);
            tri.move_to(p(6.0, 2.0));
            tri.line_to(p(10.3, 9.6));
            tri.line_to(p(1.7, 9.6));
            tri.close();
            if let Ok(path) = tri.build() {
                window.paint_path(path, color);
            }
            let mut stem = PathBuilder::stroke(px(1.2 * s));
            stem.move_to(p(6.0, 4.7));
            stem.line_to(p(6.0, 6.9));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(6.0, 8.3), px(0.65 * s), color, window);
        }
        FleetStatus::Waiting => {
            let sw = px(1.25 * s);
            let r = point(px(4.2 * s), px(4.2 * s));
            let mut ring = PathBuilder::stroke(sw);
            ring.move_to(p(10.2, 6.0));
            ring.arc_to(r, px(0.), false, true, p(6.0, 10.2));
            ring.arc_to(r, px(0.), false, true, p(1.8, 6.0));
            ring.arc_to(r, px(0.), false, true, p(6.0, 1.8));
            ring.arc_to(r, px(0.), false, true, p(10.2, 6.0));
            ring.close();
            if let Ok(path) = ring.build() {
                window.paint_path(path, color);
            }
            let mut hands = PathBuilder::stroke(sw);
            hands.move_to(p(6.0, 3.6));
            hands.line_to(p(6.0, 6.1));
            hands.line_to(p(7.8, 7.1));
            if let Ok(path) = hands.build() {
                window.paint_path(path, color);
            }
        }
        FleetStatus::Stopped => {
            paint_rounded(
                Bounds::new(p(3.0, 3.0), size(px(6.0 * s), px(6.0 * s))),
                px(1.5 * s),
                color,
                window,
            );
        }
        FleetStatus::Queued => {
            paint_circle(p(6.0, 6.0), px(2.3 * s), color, window);
        }
    }
}

/// Paints the 10×10 progress ring-pie (`viewBox 12×12`, `r=5.25` stroke `1.5` +
/// inner pie sector of `fraction` in `0.0..=1.0`).
pub(crate) fn paint_progress_ring(
    fraction: f32,
    bounds: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    let s = bounds.size.width.as_f32() / 12.0;
    let cx = bounds.origin.x.as_f32() + 6.0 * s;
    let cy = bounds.origin.y.as_f32() + 6.0 * s;
    let ring_r = 5.25 * s;
    let sw = 1.5 * s;
    let ring_color = Hsla {
        a: color.a * 0.45,
        ..color
    };

    let mut ring = PathBuilder::stroke(px(sw));
    let r = point(px(ring_r), px(ring_r));
    ring.move_to(point(px(cx + ring_r), px(cy)));
    ring.arc_to(r, px(0.), false, true, point(px(cx), px(cy + ring_r)));
    ring.arc_to(r, px(0.), false, true, point(px(cx - ring_r), px(cy)));
    ring.arc_to(r, px(0.), false, true, point(px(cx), px(cy - ring_r)));
    ring.arc_to(r, px(0.), false, true, point(px(cx + ring_r), px(cy)));
    ring.close();
    if let Ok(path) = ring.build() {
        window.paint_path(path, ring_color);
    }

    let frac = fraction.clamp(0.0, 1.0);
    let inner_r = 3.25 * s;
    if frac >= 0.999 {
        paint_circle(point(px(cx), px(cy)), px(inner_r), color, window);
    } else if frac > 0.001 {
        let steps = ((frac * 24.0).ceil() as usize).max(3);
        let mut pb = PathBuilder::fill();
        pb.move_to(point(px(cx), px(cy)));
        for i in 0..=steps {
            let a = -PI * 0.5 + (frac * TAU) * (i as f32 / steps as f32);
            pb.line_to(point(
                px(cx + inner_r * a.cos()),
                px(cy + inner_r * a.sin()),
            ));
        }
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ConnectorKind {
    /// Wide root card -> direct sub-agent card (horizontal S-curve via midpoint).
    WideRoot,
    /// Nested parent -> child, or narrow stacked layout (vertical L-curve from left+26).
    TreeElbow,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ConnectorEdge {
    pub kind: ConnectorKind,
    pub from: Point<Pixels>,
    pub to: Point<Pixels>,
    pub muted: bool,
    pub faded: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ConnectorJoint {
    pub at: Point<Pixels>,
    pub muted: bool,
    pub faded: bool,
}

/// Exact quadratic bezier conversion into GPUI's `cubic_bezier_to(end, c1, c2)`.
fn quad_bezier_to(
    pb: &mut PathBuilder,
    from: Point<Pixels>,
    ctrl: Point<Pixels>,
    to: Point<Pixels>,
) {
    let c1 = point(
        from.x + (ctrl.x - from.x) * (2.0 / 3.0),
        from.y + (ctrl.y - from.y) * (2.0 / 3.0),
    );
    let c2 = point(
        to.x + (ctrl.x - to.x) * (2.0 / 3.0),
        to.y + (ctrl.y - to.y) * (2.0 / 3.0),
    );
    pb.cubic_bezier_to(to, c1, c2);
}

fn edge_color(muted: bool, faded: bool, look: &Look) -> Hsla {
    let mut c = if muted { look.link_muted } else { look.link };
    if faded {
        c.a *= look.dim;
    }
    c
}

/// Paints all connector paths (muted/faded first, active on top).
pub(crate) fn paint_connector_edges(edges: &[ConnectorEdge], look: &Look, window: &mut Window) {
    let mut paint_one = |edge: &ConnectorEdge| {
        let color = edge_color(edge.muted, edge.faded, look);
        let x0 = edge.from.x.as_f32();
        let y0 = edge.from.y.as_f32();
        let x1 = edge.to.x.as_f32();
        let y1 = edge.to.y.as_f32();

        let mut pb = PathBuilder::stroke(px(CONNECTOR_STROKE));
        match edge.kind {
            ConnectorKind::WideRoot => {
                let mx = (x0 + x1) * 0.5;
                let dy = y1 - y0;
                if dy.abs() < 0.5 {
                    pb.move_to(point(px(x0), px(y0)));
                    pb.line_to(point(px(x1), px(y1)));
                } else {
                    let s = dy.signum();
                    let r = CORNER_RADIUS
                        .min(dy.abs() * 0.5)
                        .min((mx - x0).abs())
                        .min((x1 - mx).abs())
                        .max(0.0);
                    let p0 = point(px(x0), px(y0));
                    let p1 = point(px(mx - r), px(y0));
                    let c1 = point(px(mx), px(y0));
                    let p2 = point(px(mx), px(y0 + s * r));
                    let p3 = point(px(mx), px(y1 - s * r));
                    let c2 = point(px(mx), px(y1));
                    let p4 = point(px(mx + r), px(y1));
                    let p5 = point(px(x1), px(y1));
                    pb.move_to(p0);
                    pb.line_to(p1);
                    quad_bezier_to(&mut pb, p1, c1, p2);
                    pb.line_to(p3);
                    quad_bezier_to(&mut pb, p3, c2, p4);
                    pb.line_to(p5);
                }
            }
            ConnectorKind::TreeElbow => {
                let dy = (y1 - y0).max(0.0);
                let dx = (x1 - x0).max(0.0);
                let r = CORNER_RADIUS.min(dy).min(dx).max(0.0);
                let p0 = point(px(x0), px(y0));
                let p1 = point(px(x0), px(y1 - r));
                let c = point(px(x0), px(y1));
                let p2 = point(px(x0 + r), px(y1));
                let p3 = point(px(x1), px(y1));
                pb.move_to(p0);
                pb.line_to(p1);
                quad_bezier_to(&mut pb, p1, c, p2);
                pb.line_to(p3);
            }
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
        let cap_r = px(CONNECTOR_STROKE * 0.5);
        paint_circle(edge.from, cap_r, color, window);
        paint_circle(edge.to, cap_r, color, window);
    };

    for edge in edges.iter().filter(|e| e.muted || e.faded) {
        paint_one(edge);
    }
    for edge in edges.iter().filter(|e| !e.muted && !e.faded) {
        paint_one(edge);
    }
}

/// Paints joint dots (`r = 3.25`, `stroke = 1.75`) on top of card edges.
pub(crate) fn paint_connector_joints(joints: &[ConnectorJoint], look: &Look, window: &mut Window) {
    let outer_r = px(JOINT_RADIUS + CONNECTOR_STROKE * 0.5);
    let inner_r = px((JOINT_RADIUS - CONNECTOR_STROKE * 0.5).max(0.5));
    for joint in joints {
        let stroke = edge_color(joint.muted, joint.faded, look);
        paint_circle(joint.at, outer_r, stroke, window);
        paint_circle(joint.at, inner_r, look.dot, window);
    }
}

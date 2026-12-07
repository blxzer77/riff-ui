//! riff-uiux `MemoryGraph`: radial agent memory & tool graph with deterministic
//! pixel-grid agent mark, live recalling/using states, rounded orthogonal wires
//! with junction rings, overflow `"+N more"` cards, narrow stacked mode,
//! related/replaces dashed outer arcs, and interactive details & add popovers.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, CursorStyle, Element, ElementId, Entity, FocusHandle,
    FontWeight, GlobalElementId, Hsla, ImageSource, InspectorElementId, InteractiveElement as _,
    IntoElement, KeyDownEvent, LayoutId, MouseButton, ObjectFit, ParentElement as _, PathBuilder,
    Pixels, Point, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, TestSupportExt as _, Window, canvas, deferred, div, font, img,
    point, px, size,
};

use crate::civil::CivilDate;
use crate::paint::{hex, mix, paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AGENT_H_NO_TOOLS, AGENT_H_WITH_TOOLS, AGENT_W, ANGLES_DEG, CARD_H, CORNER_R, FILL_ORDER, Look,
    NARROW_AGENT_MAX_W, NARROW_HEADER_H, NARROW_INDENT, NARROW_RAIL_X, NARROW_STEP, POPOVER_W,
    RING_R, SLOTS, WIDE_BREAKPOINT, WIRE_W, brand_icon_spec, detect_artifact_visual,
    paint_artifact_visual, rasterize_svg_icon,
};

/// Custom logo rendered inside a tool card, agent card, or artifact slot.
#[derive(Clone)]
pub enum MemoryLogo {
    Brand(SharedString),
    SvgPath {
        path: SharedString,
        color: Option<Hsla>,
    },
    Image(ImageSource),
}

impl MemoryLogo {
    pub fn brand(slug: impl Into<SharedString>) -> Self {
        Self::Brand(slug.into())
    }

    pub fn svg_path(path: impl Into<SharedString>, color: Option<Hsla>) -> Self {
        Self::SvgPath {
            path: path.into(),
            color,
        }
    }

    pub fn image(src: impl Into<ImageSource>) -> Self {
        Self::Image(src.into())
    }
}

/// Artifact linked to a [`MemoryItem`].
#[derive(Clone)]
pub struct MemoryArtifact {
    pub name: SharedString,
    pub kind: Option<SharedString>,
    pub logo: Option<MemoryLogo>,
}

impl MemoryArtifact {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            kind: None,
            logo: None,
        }
    }

    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        let k = kind.into();
        self.kind = (!k.is_empty()).then_some(k);
        self
    }

    pub fn logo(mut self, logo: MemoryLogo) -> Self {
        self.logo = Some(logo);
        self
    }
}

/// One memory card on the left side of [`MemoryGraph`].
#[derive(Clone)]
pub struct MemoryItem {
    pub id: SharedString,
    pub text: SharedString,
    pub source: Option<SharedString>,
    pub tag: Option<SharedString>,
    pub via: Option<SharedString>,
    pub artifact: Option<MemoryArtifact>,
    pub learned: Option<i64>,
    pub used: Option<i64>,
    pub disabled: bool,
    pub outdated: bool,
    pub replaces: Option<SharedString>,
    pub related: Vec<SharedString>,
}

impl MemoryItem {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            source: None,
            tag: None,
            via: None,
            artifact: None,
            learned: None,
            used: None,
            disabled: false,
            outdated: false,
            replaces: None,
            related: Vec::new(),
        }
    }

    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        let s = source.into();
        self.source = (!s.is_empty()).then_some(s);
        self
    }

    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        let t = tag.into();
        self.tag = (!t.is_empty()).then_some(t);
        self
    }

    pub fn via(mut self, tool_id: impl Into<SharedString>) -> Self {
        let v = tool_id.into();
        self.via = (!v.is_empty()).then_some(v);
        self
    }

    pub fn artifact(mut self, artifact: MemoryArtifact) -> Self {
        self.artifact = Some(artifact);
        self
    }

    pub fn learned(mut self, epoch_ms: i64) -> Self {
        self.learned = Some(epoch_ms);
        self
    }

    pub fn used(mut self, epoch_ms: i64) -> Self {
        self.used = Some(epoch_ms);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn outdated(mut self, outdated: bool) -> Self {
        self.outdated = outdated;
        self
    }

    pub fn replaces(mut self, old_memory_id: impl Into<SharedString>) -> Self {
        let r = old_memory_id.into();
        self.replaces = (!r.is_empty()).then_some(r);
        self
    }

    pub fn related(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.related = ids.into_iter().map(Into::into).collect();
        self
    }
}

/// One connected tool card on the right side of [`MemoryGraph`].
#[derive(Clone)]
pub struct MemoryTool {
    pub id: SharedString,
    pub name: SharedString,
    pub logo: Option<MemoryLogo>,
    pub access: Option<SharedString>,
    pub scope: Option<SharedString>,
    pub note: Option<SharedString>,
    pub calls: Option<u64>,
    pub used: Option<i64>,
    pub disabled: bool,
}

impl MemoryTool {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            logo: None,
            access: None,
            scope: None,
            note: None,
            calls: None,
            used: None,
            disabled: false,
        }
    }

    pub fn logo(mut self, logo: MemoryLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn brand(id: impl Into<SharedString>, name: impl Into<SharedString>, slug: &str) -> Self {
        Self::new(id, name).logo(MemoryLogo::brand(slug.to_owned()))
    }

    pub fn access(mut self, access: impl Into<SharedString>) -> Self {
        let a = access.into();
        self.access = (!a.is_empty()).then_some(a);
        self
    }

    pub fn scope(mut self, scope: impl Into<SharedString>) -> Self {
        let s = scope.into();
        self.scope = (!s.is_empty()).then_some(s);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let n = note.into();
        self.note = (!n.is_empty()).then_some(n);
        self
    }

    pub fn calls(mut self, calls: u64) -> Self {
        self.calls = Some(calls);
        self
    }

    pub fn used(mut self, epoch_ms: i64) -> Self {
        self.used = Some(epoch_ms);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Center agent identity card in [`MemoryGraph`].
#[derive(Clone)]
pub struct MemoryAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub subtitle: Option<SharedString>,
    pub logo: Option<MemoryLogo>,
}

impl MemoryAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            subtitle: None,
            logo: None,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        let s = subtitle.into();
        self.subtitle = (!s.is_empty()).then_some(s);
        self
    }

    pub fn logo(mut self, logo: MemoryLogo) -> Self {
        self.logo = Some(logo);
        self
    }
}

/// One available tool shown in the `"Add to {name}"` catalog popover.
#[derive(Clone)]
pub struct MemoryCatalogTool {
    pub id: SharedString,
    pub name: SharedString,
    pub logo: Option<MemoryLogo>,
    pub access: Option<SharedString>,
    pub scope: Option<SharedString>,
    pub note: Option<SharedString>,
}

impl MemoryCatalogTool {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            logo: None,
            access: None,
            scope: None,
            note: None,
        }
    }

    pub fn brand(id: impl Into<SharedString>, name: impl Into<SharedString>, slug: &str) -> Self {
        Self::new(id, name).logo(MemoryLogo::brand(slug.to_owned()))
    }

    pub fn logo(mut self, logo: MemoryLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn access(mut self, access: impl Into<SharedString>) -> Self {
        let a = access.into();
        self.access = (!a.is_empty()).then_some(a);
        self
    }

    pub fn scope(mut self, scope: impl Into<SharedString>) -> Self {
        let s = scope.into();
        self.scope = (!s.is_empty()).then_some(s);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let n = note.into();
        self.note = (!n.is_empty()).then_some(n);
        self
    }
}

/// Deterministic pin overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryGraphPin {
    pub open_memory: Option<SharedString>,
    pub open_tool: Option<SharedString>,
    pub open_more_memories: bool,
    pub open_more_tools: bool,
    pub open_add: bool,
    pub freeze: Option<Duration>,
}

pub type MemoryToggleHandler = Rc<dyn Fn(&str, bool, &mut Window, &mut App) + 'static>;
pub type MemoryForgetHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type ToolToggleHandler = Rc<dyn Fn(&str, bool, &mut Window, &mut App) + 'static>;
pub type AddToolHandler = Rc<dyn Fn(&MemoryCatalogTool, &mut Window, &mut App) + 'static>;
pub type AddFilesHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Deterministic horizontally symmetric 3×3 pixel mark hash matching upstream `l(id)`.
pub fn pixel_pattern(id: &str) -> [bool; 9] {
    let mut t: u32 = 0;
    let mut utf16_buf = [0u16; 2];
    for ch in id.chars() {
        let code = ch.encode_utf16(&mut utf16_buf)[0];
        t = t.wrapping_mul(31).wrapping_add(u32::from(code));
    }
    for attempt in 0..64u32 {
        let n = (t >> (attempt % 26)) & 63;
        let mut grid = [false; 9];
        let mut count = 0usize;
        for row in 0..3 {
            let side = ((n >> (row * 2)) & 1) != 0;
            let mid = ((n >> (row * 2 + 1)) & 1) != 0;
            grid[row * 3] = side;
            grid[row * 3 + 1] = mid;
            grid[row * 3 + 2] = side;
            count += usize::from(side) * 2 + usize::from(mid);
        }
        if count >= 5 {
            return grid;
        }
        t = ((f64::from(t) * 1_103_515_245.0 + 12_345.0) as u64) as u32;
    }
    [true, false, true, false, true, false, true, false, true]
}

/// Formats relative age matching upstream `s(now - ts)`:
/// `"Just now"`, `"12m ago"`, `"3h ago"`, `"2d ago"`, `"2mo ago"`.
pub fn format_relative_time(delta_ms: i64) -> String {
    let secs = (delta_ms.max(0) as u64) / 1000;
    if secs < 60 {
        return "Just now".to_owned();
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m ago");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    let days = hours / 24;
    if days < 30 {
        return format!("{days}d ago");
    }
    format!("{}mo ago", days / 30)
}

/// Formats epoch ms as `"Nov 12"` matching `toLocaleDateString("en-US", { month: "short", day: "numeric" })`.
pub fn format_short_date(epoch_ms: i64) -> String {
    CivilDate::from_days_since_epoch(epoch_ms.div_euclid(86_400_000)).format_short_no_year()
}

pub fn memory_count_label(active_count: usize) -> String {
    match active_count {
        0 => "Nothing remembered yet".to_owned(),
        1 => "1 memory".to_owned(),
        n => format!("{n} memories"),
    }
}

pub fn tool_count_label(count: usize) -> String {
    match count {
        1 => "1 tool".to_owned(),
        n => format!("{n} tools"),
    }
}

/// Resolves the agent's status subtitle and whether it is a live activity state.
pub fn agent_status_text(
    agent: &MemoryAgent,
    active_using_names: &[SharedString],
    active_recalling_count: usize,
    learning: bool,
    active_memory_count: usize,
) -> (String, bool) {
    if !active_using_names.is_empty() {
        let joined: Vec<&str> = active_using_names
            .iter()
            .map(SharedString::as_ref)
            .collect();
        return (format!("Using {}", joined.join(", ")), true);
    }
    if active_recalling_count > 0 {
        let lbl = if active_recalling_count == 1 {
            "Recalling 1 memory".to_owned()
        } else {
            format!("Recalling {active_recalling_count} memories")
        };
        return (lbl, true);
    }
    if learning {
        return ("Learning…".to_owned(), true);
    }
    if let Some(sub) = &agent.subtitle {
        return (sub.to_string(), false);
    }
    (memory_count_label(active_memory_count), false)
}

/// Simple float rectangle used by stage layout and connector math.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct WideStageGeom {
    pub stage_h: f32,
    pub card_w: f32,
    pub agent: RectF,
    pub left_slots: [RectF; SLOTS],
    pub right_slots: [RectF; SLOTS],
}

pub(crate) fn compute_wide_stage(container_w: f32, has_tools: bool) -> WideStageGeom {
    let k = container_w;
    let card_w = ((k - AGENT_W) / 2.5).clamp(172.0, 208.0).round();
    let rads: [f32; SLOTS] = ANGLES_DEG.map(f32::to_radians);
    let mut min_dcos = f32::INFINITY;
    for i in 0..(SLOTS - 1) {
        let d = rads[i].cos() - rads[i + 1].cos();
        if d < min_dcos {
            min_dcos = d;
        }
    }
    let ry = (96.0 / min_dcos).max(236.0);
    let stage_h = (2.0 * ry * rads[0].cos() + CARD_H + 8.0).round();
    let cx = k * 0.5;
    let cy = stage_h * 0.5;
    let rx = k * 0.5 - card_w * 0.5 - 2.0;

    let agent_h = if has_tools {
        AGENT_H_WITH_TOOLS
    } else {
        AGENT_H_NO_TOOLS
    };
    let agent = RectF {
        x: (cx - AGENT_W * 0.5).round(),
        y: (cy - agent_h * 0.5).round(),
        w: AGENT_W,
        h: agent_h,
    };

    let slot_rect = |dir: f32, t: usize| -> RectF {
        let ox = cx + dir * rx * rads[t].sin();
        let oy = cy - ry * rads[t].cos();
        RectF {
            x: (ox - card_w * 0.5).round(),
            y: (oy - CARD_H * 0.5).round(),
            w: card_w,
            h: CARD_H,
        }
    };

    WideStageGeom {
        stage_h,
        card_w,
        agent,
        left_slots: std::array::from_fn(|t| slot_rect(-1.0, t)),
        right_slots: std::array::from_fn(|t| slot_rect(1.0, t)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RingSlotEntry {
    Item(usize),
    More(Vec<usize>),
}

/// Assigns up to 6 ring spots in middle-out order `[2, 3, 1, 4, 0, 5]`.
/// When `count > 6`, first 5 items occupy `[2, 3, 1, 4, 0]` and slot `5` holds overflow.
pub(crate) fn assign_ring_slots(count: usize) -> Vec<(usize, RingSlotEntry)> {
    let mut out = Vec::new();
    if count <= SLOTS {
        for (i, &slot) in FILL_ORDER.iter().take(count).enumerate() {
            out.push((slot, RingSlotEntry::Item(i)));
        }
    } else {
        for (i, &slot) in FILL_ORDER.iter().take(SLOTS - 1).enumerate() {
            out.push((slot, RingSlotEntry::Item(i)));
        }
        let overflow: Vec<usize> = ((SLOTS - 1)..count).collect();
        out.push((FILL_ORDER[SLOTS - 1], RingSlotEntry::More(overflow)));
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WireKind {
    Normal,
    Hot,
    Old,
    Off,
    Lit,
}

#[derive(Clone, Debug)]
struct WireSegment {
    from: (f32, f32),
    pts: Vec<(f32, f32)>,
    kind: WireKind,
}

#[derive(Clone, Debug)]
struct OuterArc {
    pts: Vec<(f32, f32)>,
    is_replace: bool,
}

fn push_arc_pts(out: &mut Vec<(f32, f32)>, cx: f32, cy: f32, r: f32, start_a: f32, end_a: f32) {
    const STEPS: usize = 6;
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let a = start_a + (end_a - start_a) * t;
        out.push((cx + a.cos() * r, cy + a.sin() * r));
    }
}

/// Horizontal -> vertical -> horizontal rounded orthogonal polyline (`ae`).
pub(crate) fn hvh_polyline(
    from: (f32, f32),
    to: (f32, f32),
    mid_x: f32,
    max_r: f32,
) -> Vec<(f32, f32)> {
    let (x0, y0) = from;
    let (x1, y1) = to;
    let dy = y1 - y0;
    if dy.abs() < 1.0 {
        return vec![from, to];
    }
    let dx1 = mid_x - x0;
    let dx2 = x1 - mid_x;
    let r = max_r.min(dy.abs() * 0.5).min(dx1.abs()).min(dx2.abs());
    if r < 0.5 {
        return vec![from, (mid_x, y0), (mid_x, y1), to];
    }
    let sx1 = dx1.signum();
    let sx2 = dx2.signum();
    let sy = dy.signum();

    let mut pts = vec![from, (mid_x - sx1 * r, y0)];
    let c1 = (mid_x - sx1 * r, y0 + sy * r);
    let a1_start = (-sy * FRAC_PI_2).rem_euclid(TAU);
    let a1_end = if sx1 > 0.0 { 0.0 } else { PI };
    let a1_delta = shortest_quarter_delta(a1_start, a1_end);
    push_arc_pts(&mut pts, c1.0, c1.1, r, a1_start, a1_start + a1_delta);

    pts.push((mid_x, y1 - sy * r));
    let c2 = (mid_x + sx2 * r, y1 - sy * r);
    let a2_start = if sx2 > 0.0 { PI } else { 0.0 };
    let a2_end = (sy * FRAC_PI_2).rem_euclid(TAU);
    let a2_delta = shortest_quarter_delta(a2_start, a2_end);
    push_arc_pts(&mut pts, c2.0, c2.1, r, a2_start, a2_start + a2_delta);

    pts.push(to);
    pts
}

/// Vertical -> horizontal -> vertical rounded orthogonal polyline (`b`).
pub(crate) fn vhv_polyline(
    from: (f32, f32),
    to: (f32, f32),
    mid_y: f32,
    max_r: f32,
) -> Vec<(f32, f32)> {
    let (x0, y0) = from;
    let (x1, y1) = to;
    let dx = x1 - x0;
    if dx.abs() < 1.0 {
        return vec![from, to];
    }
    let dy1 = mid_y - y0;
    let dy2 = y1 - mid_y;
    let r = max_r.min(dx.abs() * 0.5).min(dy1.abs()).min(dy2.abs());
    if r < 0.5 {
        return vec![from, (x0, mid_y), (x1, mid_y), to];
    }
    let sy1 = dy1.signum();
    let sy2 = dy2.signum();
    let sx = dx.signum();

    let mut pts = vec![from, (x0, mid_y - sy1 * r)];
    let c1 = (x0 + sx * r, mid_y - sy1 * r);
    let a1_start = if sx > 0.0 { PI } else { 0.0 };
    let a1_end = (sy1 * FRAC_PI_2).rem_euclid(TAU);
    let a1_delta = shortest_quarter_delta(a1_start, a1_end);
    push_arc_pts(&mut pts, c1.0, c1.1, r, a1_start, a1_start + a1_delta);

    pts.push((x1 - sx * r, mid_y));
    let c2 = (x1 - sx * r, mid_y + sy2 * r);
    let a2_start = (-sy2 * FRAC_PI_2).rem_euclid(TAU);
    let a2_end = if sx > 0.0 { 0.0 } else { PI };
    let a2_delta = shortest_quarter_delta(a2_start, a2_end);
    push_arc_pts(&mut pts, c2.0, c2.1, r, a2_start, a2_start + a2_delta);

    pts.push(to);
    pts
}

/// Vertical down -> rounded right L-elbow (`oe`) for narrow stacked layout.
pub(crate) fn l_elbow_polyline(from: (f32, f32), to: (f32, f32), max_r: f32) -> Vec<(f32, f32)> {
    let (x0, y0) = from;
    let (x1, y1) = to;
    let dx = (x1 - x0).max(0.0);
    let dy = (y1 - y0).max(0.0);
    let r = max_r.min(dx).min(dy);
    if r < 0.5 {
        return vec![from, (x0, y1), to];
    }
    let mut pts = vec![from, (x0, y1 - r)];
    push_arc_pts(&mut pts, x0 + r, y1 - r, r, PI, FRAC_PI_2);
    pts.push(to);
    pts
}

fn shortest_quarter_delta(from_a: f32, to_a: f32) -> f32 {
    let mut d = (to_a - from_a).rem_euclid(TAU);
    if d > PI {
        d -= TAU;
    }
    d
}

fn quad_bezier_polyline(p0: (f32, f32), ctrl: (f32, f32), p1: (f32, f32)) -> Vec<(f32, f32)> {
    const STEPS: usize = 16;
    let mut pts = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let u = 1.0 - t;
        let x = u * u * p0.0 + 2.0 * u * t * ctrl.0 + t * t * p1.0;
        let y = u * u * p0.1 + 2.0 * u * t * ctrl.1 + t * t * p1.1;
        pts.push((x, y));
    }
    pts
}

pub(crate) type WideConnectorMap = HashMap<usize, ((f32, f32), Vec<(f32, f32)>)>;

/// Computes exact wide connector anchor points & rounded polylines (`ce` + `se`).
pub(crate) fn compute_wide_connectors(agent: RectF, cards: &[(usize, RectF)]) -> WideConnectorMap {
    let mut left_group: Vec<(usize, RectF)> = Vec::new();
    let mut right_group: Vec<(usize, RectF)> = Vec::new();
    let mut vertical_group: Vec<(usize, RectF)> = Vec::new();

    for &(key, r) in cards {
        if r.right() <= agent.x - 16.0 {
            left_group.push((key, r));
        } else if r.x >= agent.right() + 16.0 {
            right_group.push((key, r));
        } else {
            vertical_group.push((key, r));
        }
    }

    left_group.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    right_group.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));

    let anchor_y = |idx: usize, n: usize| -> f32 {
        if n <= 1 {
            agent.y + agent.h * 0.5
        } else {
            agent.y + 18.0 + (idx as f32) * (agent.h - 36.0) / ((n - 1) as f32)
        }
    };

    let mut out = HashMap::with_capacity(cards.len());

    let n_left = left_group.len();
    for (i, (key, r)) in left_group.into_iter().enumerate() {
        let from = (agent.x, anchor_y(i, n_left));
        let to = (r.right(), r.cy());
        let mid_x = (r.right() + (agent.x - r.right()) * 0.5).round();
        out.insert(key, (from, hvh_polyline(from, to, mid_x, CORNER_R)));
    }

    let n_right = right_group.len();
    for (i, (key, r)) in right_group.into_iter().enumerate() {
        let from = (agent.right(), anchor_y(i, n_right));
        let to = (r.x, r.cy());
        let mid_x = (agent.right() + (r.x - agent.right()) * 0.5).round();
        out.insert(key, (from, hvh_polyline(from, to, mid_x, CORNER_R)));
    }

    for (key, r) in vertical_group {
        let ax = r.cx().clamp(agent.x + 20.0, agent.right() - 20.0);
        if r.cy() < agent.cy() {
            let from = (ax, agent.y);
            let to = (r.cx(), r.bottom());
            let mid_y = (r.bottom() + (agent.y - r.bottom()) * 0.5).round();
            out.insert(key, (from, vhv_polyline(from, to, mid_y, CORNER_R)));
        } else {
            let from = (ax, agent.bottom());
            let to = (r.cx(), r.y);
            let mid_y = (agent.bottom() + (r.y - agent.bottom()) * 0.5).round();
            out.insert(key, (from, vhv_polyline(from, to, mid_y, CORNER_R)));
        }
    }

    out
}

#[derive(Clone, Debug)]
pub(crate) struct NarrowLayout {
    pub agent: RectF,
    pub mem_header_y: Option<f32>,
    pub mem_rects: Vec<RectF>,
    pub tool_header_y: Option<f32>,
    pub tool_rects: Vec<RectF>,
    pub stage_h: f32,
}

pub(crate) fn compute_narrow_layout(
    container_w: f32,
    mem_count: usize,
    tool_count: usize,
) -> NarrowLayout {
    let agent_w = container_w.min(NARROW_AGENT_MAX_W);
    let agent_h = if tool_count > 0 {
        AGENT_H_WITH_TOOLS
    } else {
        AGENT_H_NO_TOOLS
    };
    let agent = RectF {
        x: 0.0,
        y: 0.0,
        w: agent_w,
        h: agent_h,
    };
    let card_w = (container_w - NARROW_INDENT).max(160.0);
    let mut y = agent_h + 12.0;

    let mem_header_y = (mem_count > 0).then(|| {
        let hy = y;
        y += NARROW_HEADER_H;
        hy
    });
    let mut mem_rects = Vec::with_capacity(mem_count);
    for _ in 0..mem_count {
        mem_rects.push(RectF {
            x: NARROW_INDENT,
            y,
            w: card_w,
            h: CARD_H,
        });
        y += NARROW_STEP;
    }

    if mem_count > 0 && tool_count > 0 {
        y += 8.0;
    }

    let tool_header_y = (tool_count > 0).then(|| {
        let hy = y;
        y += NARROW_HEADER_H;
        hy
    });
    let mut tool_rects = Vec::with_capacity(tool_count);
    for _ in 0..tool_count {
        tool_rects.push(RectF {
            x: NARROW_INDENT,
            y,
            w: card_w,
            h: CARD_H,
        });
        y += NARROW_STEP;
    }

    let stage_h = if mem_count == 0 && tool_count == 0 {
        agent_h
    } else {
        (y - 8.0).max(agent_h)
    };

    NarrowLayout {
        agent,
        mem_header_y,
        mem_rects,
        tool_header_y,
        tool_rects,
        stage_h,
    }
}

fn paint_polyline(
    origin: Point<Pixels>,
    pts: &[(f32, f32)],
    stroke_w: Pixels,
    dash_gap: Option<(f32, f32)>,
    dash_offset: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 2 || color.a <= 0.0 {
        return;
    }
    let to_pt = |(x, y): (f32, f32)| point(origin.x + px(x), origin.y + px(y));
    let Some((dash, gap)) = dash_gap else {
        let mut pb = PathBuilder::stroke(stroke_w);
        pb.move_to(to_pt(pts[0]));
        for &p in &pts[1..] {
            pb.line_to(to_pt(p));
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
        return;
    };

    let period = dash + gap;
    if period <= 0.0 {
        return;
    }
    let mut phase = dash_offset.rem_euclid(period);
    for seg in pts.windows(2) {
        let (x0, y0) = seg[0];
        let (x1, y1) = seg[1];
        let dx = x1 - x0;
        let dy = y1 - y0;
        let seg_len = dx.hypot(dy);
        if seg_len < 1e-4 {
            continue;
        }
        let ux = dx / seg_len;
        let uy = dy / seg_len;
        let mut s = 0.0f32;
        while s < seg_len {
            if phase < dash {
                let take = (dash - phase).min(seg_len - s);
                let mut pb = PathBuilder::stroke(stroke_w);
                pb.move_to(to_pt((x0 + ux * s, y0 + uy * s)));
                pb.line_to(to_pt((x0 + ux * (s + take), y0 + uy * (s + take))));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
                s += take;
                phase += take;
            } else {
                let skip = (period - phase).min(seg_len - s);
                s += skip;
                phase += skip;
            }
            if phase >= period - 1e-4 {
                phase -= period;
            }
        }
    }
}

struct StageHost {
    content: AnyElement,
    wires: Vec<WireSegment>,
    outer_arcs: Vec<OuterArc>,
    flow_offset: f32,
    look: Look,
}

impl IntoElement for StageHost {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for StageHost {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let origin = bounds.origin;
        // 1. Wires behind cards (muted/resting first, active/lit on top).
        for pass_hot in [false, true] {
            for wire in &self.wires {
                let is_top = matches!(wire.kind, WireKind::Hot | WireKind::Lit);
                if is_top != pass_hot {
                    continue;
                }
                let (col, dash, offset) = match wire.kind {
                    WireKind::Normal => (self.look.wire, None, 0.0),
                    WireKind::Hot => (self.look.light, Some((4.0, 6.0)), self.flow_offset),
                    WireKind::Old => (self.look.wire.opacity(0.45), None, 0.0),
                    WireKind::Off => (self.look.wire.opacity(0.25), Some((2.0, 4.0)), 0.0),
                    WireKind::Lit => (mix(self.look.light, self.look.card, 0.3), None, 0.0),
                };
                paint_polyline(origin, &wire.pts, px(WIRE_W), dash, offset, col, window);
            }
        }
        for arc in &self.outer_arcs {
            let col = if arc.is_replace {
                self.look.amber.opacity(0.7)
            } else {
                self.look.wire
            };
            paint_polyline(
                origin,
                &arc.pts,
                px(WIRE_W),
                Some((3.0, 4.0)),
                0.0,
                col,
                window,
            );
        }

        // 2. Cards & interactive UI.
        self.content.paint(window, cx);

        // 3. Deduplicated junction rings on top of agent card edge (z-index: 3).
        let mut rings: HashMap<(i32, i32), (f32, f32, bool)> = HashMap::new();
        for wire in &self.wires {
            let key = (wire.from.0.round() as i32, wire.from.1.round() as i32);
            let is_hot = wire.kind == WireKind::Hot;
            let entry = rings
                .entry(key)
                .or_insert((wire.from.0, wire.from.1, false));
            if is_hot {
                entry.2 = true;
            }
        }
        for (rx, ry, is_hot) in rings.into_values() {
            let center = point(origin.x + px(rx), origin.y + px(ry));
            let stroke = if is_hot {
                self.look.light
            } else {
                self.look.wire
            };
            paint_circle(center, px(RING_R + WIRE_W * 0.5), stroke, window);
            paint_circle(
                center,
                px((RING_R - WIRE_W * 0.5).max(1.2)),
                self.look.card,
                window,
            );
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum OpenPanel {
    Memory(SharedString),
    Tool(SharedString),
    MoreMemories,
    MoreTools,
    AddPill,
    AddPanel,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct IconCacheKey {
    path_hash: u64,
    color_rgba: u32,
    size_px: u32,
}

struct GraphState {
    open: Option<OpenPanel>,
    hovered_memory: Option<SharedString>,
    local_mem_disabled: HashMap<SharedString, bool>,
    local_tool_disabled: HashMap<SharedString, bool>,
    icon_cache: HashMap<IconCacheKey, Arc<RenderImage>>,
    root_width: Cell<Pixels>,
    started: Instant,
    focus: FocusHandle,
}

impl GraphState {
    fn new(cx: &mut gpui_kit::Context<Self>) -> Self {
        Self {
            open: None,
            hovered_memory: None,
            local_mem_disabled: HashMap::new(),
            local_tool_disabled: HashMap::new(),
            icon_cache: HashMap::new(),
            root_width: Cell::new(px(0.)),
            started: Instant::now(),
            focus: cx.focus_handle().tab_stop(true),
        }
    }
}

/// Radial agent memory & tool graph matching riff-uiux `MemoryGraph`.
#[derive(IntoElement)]
pub struct MemoryGraph {
    id: ElementId,
    agent: MemoryAgent,
    title: Option<SharedString>,
    memories: Vec<MemoryItem>,
    tools: Vec<MemoryTool>,
    using: Vec<SharedString>,
    recalling: Vec<SharedString>,
    learning: bool,
    catalog: Vec<MemoryCatalogTool>,
    now: Option<i64>,
    width: Option<Pixels>,
    on_toggle_memory: Option<MemoryToggleHandler>,
    on_forget: Option<MemoryForgetHandler>,
    on_toggle_tool: Option<ToolToggleHandler>,
    on_add_tool: Option<AddToolHandler>,
    on_add_files: Option<AddFilesHandler>,
    pin: MemoryGraphPin,
}

impl MemoryGraph {
    pub fn new(id: impl Into<ElementId>, agent: MemoryAgent) -> Self {
        Self {
            id: id.into(),
            agent,
            title: None,
            memories: Vec::new(),
            tools: Vec::new(),
            using: Vec::new(),
            recalling: Vec::new(),
            learning: false,
            catalog: Vec::new(),
            now: None,
            width: None,
            on_toggle_memory: None,
            on_forget: None,
            on_toggle_tool: None,
            on_add_tool: None,
            on_add_files: None,
            pin: MemoryGraphPin::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        self.title = (!t.is_empty()).then_some(t);
        self
    }

    pub fn memories(mut self, memories: impl IntoIterator<Item = MemoryItem>) -> Self {
        self.memories = memories.into_iter().collect();
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = MemoryTool>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn using(mut self, tool_ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.using = tool_ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn recalling(
        mut self,
        memory_ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.recalling = memory_ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn learning(mut self, learning: bool) -> Self {
        self.learning = learning;
        self
    }

    pub fn catalog(mut self, tools: impl IntoIterator<Item = MemoryCatalogTool>) -> Self {
        self.catalog = tools.into_iter().collect();
        self
    }

    pub fn now(mut self, epoch_ms: i64) -> Self {
        self.now = Some(epoch_ms);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_toggle_memory(
        mut self,
        handler: impl Fn(&str, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_memory = Some(Rc::new(handler));
        self
    }

    pub fn on_forget(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_forget = Some(Rc::new(handler));
        self
    }

    pub fn on_toggle_tool(
        mut self,
        handler: impl Fn(&str, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_tool = Some(Rc::new(handler));
        self
    }

    pub fn on_add_tool(
        mut self,
        handler: impl Fn(&MemoryCatalogTool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_add_tool = Some(Rc::new(handler));
        self
    }

    pub fn on_add_files(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_add_files = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: MemoryGraphPin) -> Self {
        self.pin = pin;
        self
    }
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn color_key(c: Hsla) -> u32 {
    let r = c.to_rgb();
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (b(r.r) << 24) | (b(r.g) << 16) | (b(r.b) << 8) | b(r.a)
}

fn first_initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "T".to_owned())
}

fn close_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut p1 = PathBuilder::stroke(px(1.4));
                    p1.move_to(pt(3.0, 3.0));
                    p1.line_to(pt(9.0, 9.0));
                    if let Ok(p) = p1.build() {
                        window.paint_path(p, color);
                    }
                    let mut p2 = PathBuilder::stroke(px(1.4));
                    p2.move_to(pt(9.0, 3.0));
                    p2.line_to(pt(3.0, 9.0));
                    if let Ok(p) = p2.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn plus_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut h = PathBuilder::stroke(px(1.5));
                    h.move_to(pt(2.5, 6.0));
                    h.line_to(pt(9.5, 6.0));
                    if let Ok(p) = h.build() {
                        window.paint_path(p, color);
                    }
                    let mut v = PathBuilder::stroke(px(1.5));
                    v.move_to(pt(6.0, 2.5));
                    v.line_to(pt(6.0, 9.5));
                    if let Ok(p) = v.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn pixel_mark_el(id: &str, color: Hsla, twinkle_phase: Option<f32>) -> AnyElement {
    let grid = pixel_pattern(id);
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let dot = 3.0f32;
                    let step = 4.5f32;
                    for row in 0..3 {
                        for col in 0..3 {
                            if grid[row * 3 + col] {
                                let alpha_mul = match twinkle_phase {
                                    Some(ph) => {
                                        let diag = (row + col) as f32 * 0.7;
                                        0.45 + 0.55 * (0.5 + 0.5 * (ph - diag).sin())
                                    }
                                    None => 1.0,
                                };
                                let rect = Bounds::new(
                                    point(
                                        b.origin.x + px(col as f32 * step),
                                        b.origin.y + px(row as f32 * step),
                                    ),
                                    size(px(dot), px(dot)),
                                );
                                paint_rounded(rect, px(0.75), color.opacity(alpha_mul), window);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn toggle_switch_pill(checked: bool, look: &Look) -> AnyElement {
    let track_bg = if checked { look.light } else { look.link };
    let thumb_left = if checked { px(13.) } else { px(2.) };
    div()
        .flex_none()
        .relative()
        .w(px(28.))
        .h(px(16.))
        .rounded_full()
        .bg(track_bg)
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(thumb_left)
                .size(px(12.))
                .rounded_full()
                .bg(hex(0xffffff)),
        )
        .into_any_element()
}

struct RenderCtx<'a> {
    root_id: ElementId,
    state: Entity<GraphState>,
    focus: FocusHandle,
    look: Look,
    tnum_font: gpui_kit::Font,
    now_ms: i64,
    scale_factor: f32,
    twinkle_phase: Option<f32>,
    agent: &'a MemoryAgent,
    memories: &'a [MemoryItem],
    tools: &'a [MemoryTool],
    catalog: &'a [MemoryCatalogTool],
    using_set: HashSet<SharedString>,
    recalling_set: HashSet<SharedString>,
    mem_disabled_map: HashMap<SharedString, bool>,
    tool_disabled_map: HashMap<SharedString, bool>,
    open_panel: Option<OpenPanel>,
    learning: bool,
    has_add: bool,
    on_toggle_memory: Option<MemoryToggleHandler>,
    on_forget: Option<MemoryForgetHandler>,
    on_toggle_tool: Option<ToolToggleHandler>,
    on_add_tool: Option<AddToolHandler>,
    on_add_files: Option<AddFilesHandler>,
}

impl<'a> RenderCtx<'a> {
    fn is_mem_disabled(&self, m: &MemoryItem) -> bool {
        self.mem_disabled_map
            .get(&m.id)
            .copied()
            .unwrap_or(m.disabled)
    }

    fn is_tool_disabled(&self, t: &MemoryTool) -> bool {
        self.tool_disabled_map
            .get(&t.id)
            .copied()
            .unwrap_or(t.disabled)
    }

    fn is_mem_hot(&self, m: &MemoryItem) -> bool {
        !self.is_mem_disabled(m) && self.recalling_set.contains(&m.id)
    }

    fn is_tool_hot(&self, t: &MemoryTool) -> bool {
        !self.is_tool_disabled(t) && self.using_set.contains(&t.id)
    }

    fn cached_svg(
        &self,
        path: &str,
        color: Hsla,
        logical_px: f32,
        cx: &mut App,
    ) -> Option<Arc<RenderImage>> {
        let size_px = ((logical_px * self.scale_factor).ceil() as u32).clamp(16, 64);
        let key = IconCacheKey {
            path_hash: hash_str(path),
            color_rgba: color_key(color),
            size_px,
        };
        self.state.update(cx, |s, _| {
            if let Some(im) = s.icon_cache.get(&key) {
                return Some(im.clone());
            }
            if s.icon_cache.len() > 128 {
                s.icon_cache.clear();
            }
            let built = rasterize_svg_icon(path, color, size_px)?;
            s.icon_cache.insert(key, built.clone());
            Some(built)
        })
    }

    fn render_logo(
        &self,
        logo: Option<&MemoryLogo>,
        fallback_name: &str,
        size_px: f32,
        cx: &mut App,
    ) -> AnyElement {
        match logo {
            Some(MemoryLogo::Image(src)) => img(src.clone())
                .flex_none()
                .size(px(size_px))
                .rounded(px(3.))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            Some(MemoryLogo::Brand(slug)) => {
                if let Some(spec) = brand_icon_spec(slug) {
                    let col = if self.look.dark {
                        spec.dark_color.map(hex).unwrap_or(self.look.ink)
                    } else {
                        spec.light_color.map(hex).unwrap_or(self.look.ink)
                    };
                    if let Some(im) = self.cached_svg(spec.path, col, size_px, cx) {
                        return img(im)
                            .flex_none()
                            .size(px(size_px))
                            .object_fit(ObjectFit::Contain)
                            .into_any_element();
                    }
                }
                self.letter_tile(fallback_name, size_px)
            }
            Some(MemoryLogo::SvgPath { path, color }) => {
                let col = color.unwrap_or(self.look.ink);
                if let Some(im) = self.cached_svg(path, col, size_px, cx) {
                    return img(im)
                        .flex_none()
                        .size(px(size_px))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element();
                }
                self.letter_tile(fallback_name, size_px)
            }
            None => self.letter_tile(fallback_name, size_px),
        }
    }

    fn letter_tile(&self, name: &str, size_px: f32) -> AnyElement {
        div()
            .flex_none()
            .size(px(size_px))
            .rounded(px(4.))
            .bg(self.look.tag)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px((size_px * 0.65).max(8.5)))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(self.look.text)
            .child(first_initial(name))
            .into_any_element()
    }

    fn render_artifact_icon(
        &self,
        art: &MemoryArtifact,
        size_px: f32,
        opacity: f32,
        cx: &mut App,
    ) -> AnyElement {
        if art.logo.is_some() {
            return div()
                .flex_none()
                .opacity(opacity)
                .child(self.render_logo(art.logo.as_ref(), &art.name, size_px, cx))
                .into_any_element();
        }
        let vis = detect_artifact_visual(&art.name, art.kind.as_deref());
        let look = self.look.clone();
        div()
            .flex_none()
            .size(px(size_px))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                        paint_artifact_visual(vis, bounds, opacity, &look, window);
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }

    fn hot_card_decoration(&self, hot: bool, selected: bool) -> (Hsla, Hsla, Vec<BoxShadow>) {
        let mut shadows = self.look.card_shadow.clone();
        if hot {
            shadows.push(BoxShadow {
                color: self.look.light.opacity(0.22),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.0),
                inset: false,
            });
            return (
                mix(self.look.light, self.look.card, 0.93),
                mix(self.look.light, self.look.line, 0.35),
                shadows,
            );
        }
        if selected {
            shadows.push(BoxShadow {
                color: self.look.light.opacity(0.35),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.5),
                inset: false,
            });
            return (
                self.look.card,
                mix(self.look.light, self.look.line, 0.45),
                shadows,
            );
        }
        (self.look.card, self.look.line, shadows)
    }

    fn render_agent_card(&self, rect: RectF, cx: &mut App) -> AnyElement {
        let active_using_names: Vec<SharedString> = self
            .tools
            .iter()
            .filter(|t| self.is_tool_hot(t))
            .map(|t| t.name.clone())
            .collect();
        let active_recalling = self.memories.iter().filter(|m| self.is_mem_hot(m)).count();
        let active_mem_count = self.memories.iter().filter(|m| !m.outdated).count();

        let (status_txt, is_live) = agent_status_text(
            self.agent,
            &active_using_names,
            active_recalling,
            self.learning,
            active_mem_count,
        );

        let avatar_inner: AnyElement = if self.agent.logo.is_some() {
            self.render_logo(self.agent.logo.as_ref(), &self.agent.name, 17.0, cx)
        } else {
            pixel_mark_el(
                &self.agent.id,
                self.look.blue,
                is_live.then_some(self.twinkle_phase).flatten(),
            )
        };

        let avatar_tile = div()
            .flex_none()
            .size(px(30.))
            .rounded(px(10.))
            .bg(self.look.card)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.card_shadow.clone())
            .flex()
            .items_center()
            .justify_center()
            .child(avatar_inner);

        let top_row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(avatar_tile)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.look.strong)
                            .child(self.agent.name.clone()),
                    )
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(if is_live {
                                self.look.brand_fg
                            } else {
                                self.look.muted
                            })
                            .child(status_txt),
                    ),
            );

        let tools_row = (!self.tools.is_empty()).then(|| {
            let total = self.tools.len();
            let mut indices: Vec<usize> = (0..total).collect();
            if total > SLOTS {
                indices.sort_by_key(|&i| {
                    let t = &self.tools[i];
                    if self.is_tool_hot(t) {
                        0u8
                    } else if !self.is_tool_disabled(t) {
                        1u8
                    } else {
                        2u8
                    }
                });
            }
            let show = if total > SLOTS { SLOTS - 1 } else { total };
            let overflow = total.saturating_sub(show);

            let mut row = div().w_full().flex().items_center().gap(px(5.));
            for &idx in indices.iter().take(show) {
                let tool = &self.tools[idx];
                let off = self.is_tool_disabled(tool);
                let hot = self.is_tool_hot(tool);
                let opacity = if off {
                    0.12
                } else if hot {
                    1.0
                } else {
                    0.35
                };
                let tile_bg = if hot {
                    mix(self.look.light, self.look.card, 0.91)
                } else {
                    self.look.card
                };
                let tile_border = if hot {
                    self.look.light.opacity(0.5)
                } else {
                    self.look.line
                };

                let st_t = self.state.clone();
                let focus_t = self.focus.clone();
                let tid = tool.id.clone();

                row = row.child(
                    div()
                        .id(ElementId::from((
                            self.root_id.clone(),
                            format!("ag-tool-{}", tool.id),
                        )))
                        .role(Role::Button)
                        .aria_label(format!("Inspect {}", tool.name))
                        .test_support()
                        .flex_none()
                        .size(px(22.))
                        .rounded_full()
                        .bg(tile_bg)
                        .border_1()
                        .border_color(tile_border)
                        .opacity(opacity)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            st_t.update(cx, |s, cx| {
                                s.open = Some(OpenPanel::Tool(tid.clone()));
                                cx.notify();
                            });
                            focus_t.focus(window, cx);
                        })
                        .child(self.render_logo(tool.logo.as_ref(), &tool.name, 12.0, cx)),
                );
            }
            if overflow > 0 {
                let st_m = self.state.clone();
                let focus_m = self.focus.clone();
                row = row.child(
                    div()
                        .id(ElementId::from((self.root_id.clone(), "ag-tool-more")))
                        .role(Role::Button)
                        .aria_label(format!("{overflow} more tools"))
                        .test_support()
                        .flex_none()
                        .size(px(22.))
                        .rounded_full()
                        .bg(self.look.tag)
                        .border_1()
                        .border_color(self.look.line)
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(self.tnum_font.clone())
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(self.look.muted)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            st_m.update(cx, |s, cx| {
                                s.open = Some(OpenPanel::MoreTools);
                                cx.notify();
                            });
                            focus_m.focus(window, cx);
                        })
                        .child(format!("+{overflow}")),
                );
            }
            row
        });

        let st_ag = self.state.clone();
        let focus_ag = self.focus.clone();
        let has_add = self.has_add;

        div()
            .id(ElementId::from((self.root_id.clone(), "agent-card")))
            .role(Role::Button)
            .aria_label(self.agent.name.clone())
            .test_support()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .pt(px(16.))
            .pr(px(18.))
            .pb(px(16.))
            .pl(px(16.))
            .rounded(px(14.))
            .bg(self.look.card)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.agent_shadow.clone())
            .when(has_add, |d| d.cursor(CursorStyle::PointingHand))
            .flex()
            .flex_col()
            .justify_between()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if has_add {
                    st_ag.update(cx, |s, cx| {
                        s.open = match s.open {
                            Some(OpenPanel::AddPill | OpenPanel::AddPanel) => None,
                            _ => Some(OpenPanel::AddPill),
                        };
                        cx.notify();
                    });
                }
                focus_ag.focus(window, cx);
            })
            .child(top_row)
            .when_some(tools_row, |d, row| d.child(row))
            .into_any_element()
    }

    fn render_memory_card(&self, mem: &MemoryItem, rect: RectF, cx: &mut App) -> AnyElement {
        let off = self.is_mem_disabled(mem);
        let hot = self.is_mem_hot(mem);
        let selected = matches!(&self.open_panel, Some(OpenPanel::Memory(id)) if id == &mem.id);
        let (bg, border, shadows) = self.hot_card_decoration(hot, selected);

        let sub = mem
            .source
            .clone()
            .or_else(|| mem.tag.clone())
            .unwrap_or_else(|| SharedString::from("Remembered"));

        let artifact_row = mem.artifact.as_ref().map(|art| {
            let icon_opacity = if mem.outdated { 0.45 } else { 1.0 };
            div()
                .mt(px(3.))
                .w_full()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(self.render_artifact_icon(art, 16.0, icon_opacity, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(if mem.outdated {
                            self.look.muted
                        } else {
                            self.look.text
                        })
                        .child(art.name.clone()),
                )
        });

        let st_h = self.state.clone();
        let st_c = self.state.clone();
        let focus_c = self.focus.clone();
        let mid_h = mem.id.clone();
        let mid_c = mem.id.clone();

        div()
            .id(ElementId::from((
                self.root_id.clone(),
                format!("mem-{}", mem.id),
            )))
            .role(Role::Button)
            .aria_label(mem.text.clone())
            .test_support()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .px(px(11.))
            .rounded(self.look.radius_lg)
            .bg(bg)
            .border_1()
            .border_color(border)
            .shadow(shadows)
            .when(off, |d| d.opacity(0.38))
            .cursor(CursorStyle::PointingHand)
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(2.))
            .on_hover(move |over, _, cx| {
                st_h.update(cx, |s, cx| {
                    let next = if *over {
                        Some(mid_h.clone())
                    } else if s.hovered_memory.as_ref() == Some(&mid_h) {
                        None
                    } else {
                        s.hovered_memory.clone()
                    };
                    if s.hovered_memory != next {
                        s.hovered_memory = next;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                st_c.update(cx, |s, cx| {
                    s.open = match &s.open {
                        Some(OpenPanel::Memory(cur)) if cur == &mid_c => None,
                        _ => Some(OpenPanel::Memory(mid_c.clone())),
                    };
                    cx.notify();
                });
                focus_c.focus(window, cx);
            })
            .child(
                div()
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.5))
                    .line_height(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if mem.outdated {
                        self.look.muted
                    } else {
                        self.look.strong
                    })
                    .child(mem.text.clone()),
            )
            .child(
                div()
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .text_color(self.look.muted)
                    .child(sub),
            )
            .when_some(artifact_row, |d, row| d.child(row))
            .into_any_element()
    }

    fn render_tool_card(&self, tool: &MemoryTool, rect: RectF, cx: &mut App) -> AnyElement {
        let off = self.is_tool_disabled(tool);
        let hot = self.is_tool_hot(tool);
        let selected = matches!(&self.open_panel, Some(OpenPanel::Tool(id)) if id == &tool.id);
        let (bg, border, shadows) = self.hot_card_decoration(hot, selected);

        let right_status = if off {
            Some(("Off".to_owned(), self.look.muted))
        } else if hot {
            Some(("In use".to_owned(), self.look.brand_fg))
        } else {
            tool.used
                .map(|ts| (format_relative_time(self.now_ms - ts), self.look.muted))
        };

        let line2 = match (&tool.access, &tool.scope) {
            (Some(a), Some(s)) => format!("{a} · {s}"),
            (Some(a), None) => a.to_string(),
            (None, Some(s)) => s.to_string(),
            (None, None) => "Connected".to_owned(),
        };

        let line3 = tool.note.as_ref().map(|n| n.to_string()).or_else(|| {
            tool.calls.map(|c| {
                if c == 1 {
                    "1 call".to_owned()
                } else {
                    format!("{c} calls")
                }
            })
        });

        let st_c = self.state.clone();
        let focus_c = self.focus.clone();
        let tid_c = tool.id.clone();

        div()
            .id(ElementId::from((
                self.root_id.clone(),
                format!("tool-{}", tool.id),
            )))
            .role(Role::Button)
            .aria_label(tool.name.clone())
            .test_support()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .px(px(11.))
            .rounded(self.look.radius_lg)
            .bg(bg)
            .border_1()
            .border_color(border)
            .shadow(shadows)
            .when(off, |d| d.opacity(0.38))
            .cursor(CursorStyle::PointingHand)
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(2.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                st_c.update(cx, |s, cx| {
                    s.open = match &s.open {
                        Some(OpenPanel::Tool(cur)) if cur == &tid_c => None,
                        _ => Some(OpenPanel::Tool(tid_c.clone())),
                    };
                    cx.notify();
                });
                focus_c.focus(window, cx);
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(self.render_logo(tool.logo.as_ref(), &tool.name, 14.0, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.look.strong)
                            .child(tool.name.clone()),
                    )
                    .when_some(right_status, |d, (txt, col)| {
                        d.child(
                            div()
                                .flex_none()
                                .font(self.tnum_font.clone())
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .text_color(col)
                                .whitespace_nowrap()
                                .child(txt),
                        )
                    }),
            )
            .child(
                div()
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .text_color(self.look.text)
                    .child(line2),
            )
            .when_some(line3, |d, l3| {
                d.child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font(self.tnum_font.clone())
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(self.look.muted)
                        .child(l3),
                )
            })
            .into_any_element()
    }

    fn render_more_card(
        &self,
        is_tools: bool,
        indices: &[usize],
        rect: RectF,
        cx: &mut App,
    ) -> AnyElement {
        let count = indices.len();
        let mut tiles = div().flex_none().flex().items_center();
        for (k, &idx) in indices.iter().take(3).enumerate() {
            let glyph: AnyElement = if is_tools {
                let tool = &self.tools[idx];
                self.render_logo(tool.logo.as_ref(), &tool.name, 14.0, cx)
            } else {
                let mem = &self.memories[idx];
                if let Some(art) = &mem.artifact {
                    self.render_artifact_icon(art, 14.0, 1.0, cx)
                } else {
                    self.letter_tile(&mem.text, 14.0)
                }
            };
            tiles = tiles.child(
                div()
                    .flex_none()
                    .size(px(28.))
                    .rounded_full()
                    .bg(self.look.card)
                    .border_1()
                    .border_color(self.look.line)
                    .shadow(self.look.card_shadow.clone())
                    .when(k > 0, |d| d.ml(px(-9.)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph),
            );
        }

        let noun = if is_tools { "tools" } else { "memories" };
        let aria = format!("+{count} more {noun}");
        let st_c = self.state.clone();
        let focus_c = self.focus.clone();
        let target = if is_tools {
            OpenPanel::MoreTools
        } else {
            OpenPanel::MoreMemories
        };

        div()
            .id(ElementId::from((
                self.root_id.clone(),
                if is_tools { "more-tools" } else { "more-mems" },
            )))
            .role(Role::Button)
            .aria_label(aria)
            .test_support()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .px(px(11.))
            .rounded(self.look.radius_lg)
            .bg(self.look.card)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.card_shadow.clone())
            .cursor(CursorStyle::PointingHand)
            .flex()
            .items_center()
            .gap(px(10.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                st_c.update(cx, |s, cx| {
                    s.open = if s.open.as_ref() == Some(&target) {
                        None
                    } else {
                        Some(target.clone())
                    };
                    cx.notify();
                });
                focus_c.focus(window, cx);
            })
            .child(tiles)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font(self.tnum_font.clone())
                            .text_size(px(13.5))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.look.strong)
                            .child(format!("+{count} more")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(16.))
                            .text_color(self.look.muted)
                            .child(noun),
                    ),
            )
            .into_any_element()
    }

    fn render_memory_popover(&self, mem: &MemoryItem, cx: &mut App) -> AnyElement {
        let off = self.is_mem_disabled(mem);
        let hot = self.is_mem_hot(mem);

        let mut chips = div().flex_1().flex().flex_wrap().items_center().gap(px(4.));
        if let Some(tag) = &mem.tag {
            chips = chips.child(self.chip_pill(tag.clone(), self.look.tag, self.look.text));
        }
        if let Some(via_id) = &mem.via
            && let Some(tool) = self.tools.iter().find(|t| &t.id == via_id)
        {
            chips = chips.child(self.chip_pill(tool.name.clone(), self.look.tag, self.look.text));
        }
        if hot {
            chips = chips.child(self.chip_pill(
                "Recalling".into(),
                mix(self.look.light, self.look.card, 0.85),
                self.look.brand_fg,
            ));
        }
        if mem.outdated {
            chips = chips.child(self.chip_pill(
                "Outdated".into(),
                mix(self.look.amber, self.look.card, 0.85),
                self.look.amber,
            ));
        }

        let header = div()
            .w_full()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(8.))
            .child(chips)
            .child(self.close_popover_btn("mem-close"));

        let artifact_card = mem.artifact.as_ref().map(|art| {
            div()
                .w_full()
                .p(px(8.))
                .rounded(self.look.radius)
                .bg(self.look.tag)
                .flex()
                .items_center()
                .gap(px(8.))
                .child(self.render_artifact_icon(art, 18.0, 1.0, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(self.look.strong)
                        .child(art.name.clone()),
                )
        });

        let source_row = mem.source.as_ref().map(|src| {
            div()
                .w_full()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(self.look.muted)
                .child(format!("Source: {src}"))
        });

        // Replaces / Replaced-by links
        let replaced_by = self
            .memories
            .iter()
            .find(|other| other.replaces.as_ref() == Some(&mem.id));
        let replaces_target = mem
            .replaces
            .as_ref()
            .and_then(|old_id| self.memories.iter().find(|m| &m.id == old_id));

        let replace_links = (replaced_by.is_some() || replaces_target.is_some()).then(|| {
            let mut col = div().w_full().flex().flex_col().gap(px(4.));
            if let Some(newer) = replaced_by {
                col = col.child(self.memory_jump_link(
                    "replaced-by",
                    format!("Replaced by: {}", newer.text),
                    newer.id.clone(),
                    self.look.amber,
                ));
            }
            if let Some(older) = replaces_target {
                col = col.child(self.memory_jump_link(
                    "replaces",
                    format!("Replaces: {}", older.text),
                    older.id.clone(),
                    self.look.text,
                ));
            }
            col
        });

        // Related links (both outgoing and incoming)
        let mut rel_ids: Vec<SharedString> = mem.related.clone();
        for other in self.memories {
            if other.related.contains(&mem.id) && !rel_ids.contains(&other.id) {
                rel_ids.push(other.id.clone());
            }
        }
        let related_row = (!rel_ids.is_empty()).then(|| {
            let mut wrap = div().w_full().flex().flex_wrap().gap(px(4.));
            for rid in &rel_ids {
                if let Some(target) = self.memories.iter().find(|m| &m.id == rid) {
                    let st_j = self.state.clone();
                    let focus_j = self.focus.clone();
                    let tid = target.id.clone();
                    wrap = wrap.child(
                        div()
                            .id(ElementId::from((
                                self.root_id.clone(),
                                format!("rel-{}", target.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("Open related {}", target.text))
                            .test_support()
                            .h(px(22.))
                            .px(px(7.))
                            .rounded_full()
                            .bg(self.look.tag)
                            .flex()
                            .items_center()
                            .max_w(px(220.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(11.5))
                            .text_color(self.look.text)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                st_j.update(cx, |s, cx| {
                                    s.open = Some(OpenPanel::Memory(tid.clone()));
                                    cx.notify();
                                });
                                focus_j.focus(window, cx);
                            })
                            .child(target.text.clone()),
                    );
                }
            }
            wrap
        });

        // "Use this memory" toggle switch
        let enabled = !off;
        let st_tog = self.state.clone();
        let focus_tog = self.focus.clone();
        let mid_tog = mem.id.clone();
        let cb_tog = self.on_toggle_memory.clone();

        let toggle_row = div()
            .id(ElementId::from((self.root_id.clone(), "mem-toggle")))
            .role(Role::CheckBox)
            .aria_label("Use this memory")
            .test_support()
            .w_full()
            .py(px(6.))
            .border_t_1()
            .border_color(self.look.line)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                let next_enabled = !enabled;
                st_tog.update(cx, |s, cx| {
                    s.local_mem_disabled.insert(mid_tog.clone(), !next_enabled);
                    cx.notify();
                });
                focus_tog.focus(window, cx);
                if let Some(cb) = &cb_tog {
                    cb(mid_tog.as_ref(), next_enabled, window, cx);
                }
            })
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(self.look.ink)
                    .child("Use this memory"),
            )
            .child(toggle_switch_pill(enabled, &self.look));

        // Footer: Learned / Used + Forget button
        let mut meta_parts = Vec::new();
        if let Some(l) = mem.learned {
            meta_parts.push(format!("Learned {}", format_short_date(l)));
        }
        if let Some(u) = mem.used {
            meta_parts.push(format!("Used {}", format_relative_time(self.now_ms - u)));
        }
        let meta_txt = meta_parts.join(" · ");

        let forget_btn = self.on_forget.as_ref().map(|cb| {
            let st_f = self.state.clone();
            let focus_f = self.focus.clone();
            let mid_f = mem.id.clone();
            let cb_f = cb.clone();
            div()
                .id(ElementId::from((self.root_id.clone(), "mem-forget")))
                .role(Role::Button)
                .aria_label("Forget memory")
                .test_support()
                .flex_none()
                .h(px(24.))
                .px(px(8.))
                .rounded(px(6.))
                .hover({
                    let bg = self.look.tag;
                    move |s| s.bg(bg)
                })
                .flex()
                .items_center()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(self.look.danger)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    st_f.update(cx, |s, cx| {
                        s.open = None;
                        cx.notify();
                    });
                    focus_f.focus(window, cx);
                    cb_f(mid_f.as_ref(), window, cx);
                })
                .child("Forget")
        });

        let footer = (!meta_txt.is_empty() || forget_btn.is_some()).then(|| {
            div()
                .w_full()
                .pt(px(6.))
                .border_t_1()
                .border_color(self.look.line)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font(self.tnum_font.clone())
                        .text_size(px(11.5))
                        .text_color(self.look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(meta_txt),
                )
                .when_some(forget_btn, |d, b| d.child(b))
        });

        div()
            .id(ElementId::from((self.root_id.clone(), "mem-dialog")))
            .role(Role::Dialog)
            .aria_label(format!("Memory: {}", mem.text))
            .test_support()
            .w(px(POPOVER_W))
            .p(px(12.))
            .rounded(self.look.radius_lg)
            .bg(self.look.overlay)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.popover_shadow.clone())
            .flex()
            .flex_col()
            .gap(px(8.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(
                div()
                    .w_full()
                    .text_size(px(13.5))
                    .line_height(px(19.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.look.strong)
                    .child(mem.text.clone()),
            )
            .when_some(artifact_card, |d, el| d.child(el))
            .when_some(source_row, |d, el| d.child(el))
            .when_some(replace_links, |d, el| d.child(el))
            .when_some(related_row, |d, el| d.child(el))
            .child(toggle_row)
            .when_some(footer, |d, el| d.child(el))
            .into_any_element()
    }

    fn render_tool_popover(&self, tool: &MemoryTool, cx: &mut App) -> AnyElement {
        let off = self.is_tool_disabled(tool);
        let hot = self.is_tool_hot(tool);

        let header = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.render_logo(tool.logo.as_ref(), &tool.name, 18.0, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.look.strong)
                            .child(tool.name.clone()),
                    )
                    .when(hot, |d| {
                        d.child(self.chip_pill(
                            "In use".into(),
                            mix(self.look.light, self.look.card, 0.85),
                            self.look.brand_fg,
                        ))
                    }),
            )
            .child(self.close_popover_btn("tool-close"));

        let chips_el = (tool.access.is_some() || tool.scope.is_some()).then(|| {
            let mut row = div().w_full().flex().flex_wrap().gap(px(4.));
            if let Some(a) = &tool.access {
                row = row.child(self.chip_pill(a.clone(), self.look.tag, self.look.text));
            }
            if let Some(s) = &tool.scope {
                row = row.child(self.chip_pill(s.clone(), self.look.tag, self.look.text));
            }
            row
        });

        let note_el = tool.note.as_ref().map(|n| {
            div()
                .w_full()
                .text_size(px(12.5))
                .line_height(px(17.))
                .text_color(self.look.text)
                .child(n.clone())
        });

        // "Allow access" toggle
        let enabled = !off;
        let st_tog = self.state.clone();
        let focus_tog = self.focus.clone();
        let tid_tog = tool.id.clone();
        let cb_tog = self.on_toggle_tool.clone();

        let toggle_row = div()
            .id(ElementId::from((self.root_id.clone(), "tool-toggle")))
            .role(Role::CheckBox)
            .aria_label("Allow access")
            .test_support()
            .w_full()
            .py(px(6.))
            .border_t_1()
            .border_color(self.look.line)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                let next_enabled = !enabled;
                st_tog.update(cx, |s, cx| {
                    s.local_tool_disabled.insert(tid_tog.clone(), !next_enabled);
                    cx.notify();
                });
                focus_tog.focus(window, cx);
                if let Some(cb) = &cb_tog {
                    cb(tid_tog.as_ref(), next_enabled, window, cx);
                }
            })
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(self.look.ink)
                    .child("Allow access"),
            )
            .child(toggle_switch_pill(enabled, &self.look));

        // Taught memories via this tool
        let taught: Vec<&MemoryItem> = self
            .memories
            .iter()
            .filter(|m| m.via.as_ref() == Some(&tool.id))
            .collect();
        let taught_el = (!taught.is_empty()).then(|| {
            let mut list = div()
                .w_full()
                .pt(px(6.))
                .border_t_1()
                .border_color(self.look.line)
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(self.look.muted)
                        .child("Taught memories"),
                );
            for m in taught {
                list = list.child(self.memory_jump_link(
                    "taught",
                    m.text.to_string(),
                    m.id.clone(),
                    self.look.ink,
                ));
            }
            list
        });

        // Footer: Used / calls
        let mut foot_parts = Vec::new();
        if let Some(u) = tool.used {
            foot_parts.push(format!("Used {}", format_relative_time(self.now_ms - u)));
        }
        if let Some(c) = tool.calls {
            foot_parts.push(if c == 1 {
                "1 call".to_owned()
            } else {
                format!("{c} calls")
            });
        }
        let foot_el = (!foot_parts.is_empty()).then(|| {
            div()
                .w_full()
                .pt(px(6.))
                .border_t_1()
                .border_color(self.look.line)
                .font(self.tnum_font.clone())
                .text_size(px(11.5))
                .text_color(self.look.muted)
                .child(foot_parts.join(" · "))
        });

        div()
            .id(ElementId::from((self.root_id.clone(), "tool-dialog")))
            .role(Role::Dialog)
            .aria_label(format!("Tool: {}", tool.name))
            .test_support()
            .w(px(POPOVER_W))
            .p(px(12.))
            .rounded(self.look.radius_lg)
            .bg(self.look.overlay)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.popover_shadow.clone())
            .flex()
            .flex_col()
            .gap(px(8.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .when_some(chips_el, |d, el| d.child(el))
            .when_some(note_el, |d, el| d.child(el))
            .child(toggle_row)
            .when_some(taught_el, |d, el| d.child(el))
            .when_some(foot_el, |d, el| d.child(el))
            .into_any_element()
    }

    fn render_more_popover(&self, is_tools: bool, indices: &[usize], cx: &mut App) -> AnyElement {
        let title = if is_tools {
            format!("{} more tools", indices.len())
        } else {
            format!("{} more memories", indices.len())
        };
        let aria = if is_tools {
            "More tools"
        } else {
            "More memories"
        };

        let mut list = div()
            .id(ElementId::from((
                self.root_id.clone(),
                if is_tools {
                    "more-tools-scroll"
                } else {
                    "more-mems-scroll"
                },
            )))
            .max_h(px(260.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.));

        let hover_bg = self.look.tag;
        for &idx in indices {
            let st_c = self.state.clone();
            let focus_c = self.focus.clone();
            if is_tools {
                let tool = &self.tools[idx];
                let tid = tool.id.clone();
                list = list.child(
                    div()
                        .id(ElementId::from((
                            self.root_id.clone(),
                            format!("more-t-{}", tool.id),
                        )))
                        .role(Role::Button)
                        .aria_label(format!("Open {}", tool.name))
                        .test_support()
                        .w_full()
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            st_c.update(cx, |s, cx| {
                                s.open = Some(OpenPanel::Tool(tid.clone()));
                                cx.notify();
                            });
                            focus_c.focus(window, cx);
                        })
                        .child(self.render_logo(tool.logo.as_ref(), &tool.name, 14.0, cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(self.look.strong)
                                .child(tool.name.clone()),
                        ),
                );
            } else {
                let mem = &self.memories[idx];
                let mid = mem.id.clone();
                list = list.child(
                    div()
                        .id(ElementId::from((
                            self.root_id.clone(),
                            format!("more-m-{}", mem.id),
                        )))
                        .role(Role::Button)
                        .aria_label(format!("Open {}", mem.text))
                        .test_support()
                        .w_full()
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            st_c.update(cx, |s, cx| {
                                s.open = Some(OpenPanel::Memory(mid.clone()));
                                cx.notify();
                            });
                            focus_c.focus(window, cx);
                        })
                        .child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(self.look.strong)
                                .child(mem.text.clone()),
                        )
                        .when_some(mem.source.clone().or_else(|| mem.tag.clone()), |d, sub| {
                            d.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(self.look.muted)
                                    .child(sub),
                            )
                        }),
                );
            }
        }

        div()
            .id(ElementId::from((
                self.root_id.clone(),
                if is_tools {
                    "more-tools-dialog"
                } else {
                    "more-mems-dialog"
                },
            )))
            .role(Role::Dialog)
            .aria_label(aria)
            .test_support()
            .w(px(POPOVER_W))
            .p(px(12.))
            .rounded(self.look.radius_lg)
            .bg(self.look.overlay)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.popover_shadow.clone())
            .flex()
            .flex_col()
            .gap(px(8.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.look.strong)
                            .child(title),
                    )
                    .child(self.close_popover_btn("more-close")),
            )
            .child(list)
            .into_any_element()
    }

    fn render_add_pill(&self) -> AnyElement {
        let st_c = self.state.clone();
        let focus_c = self.focus.clone();
        div()
            .id(ElementId::from((self.root_id.clone(), "add-pill")))
            .role(Role::Button)
            .aria_label("Add")
            .test_support()
            .h(px(30.))
            .px(px(12.))
            .rounded_full()
            .bg(self.look.overlay)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.popover_shadow.clone())
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.look.strong)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                st_c.update(cx, |s, cx| {
                    s.open = Some(OpenPanel::AddPanel);
                    cx.notify();
                });
                focus_c.focus(window, cx);
            })
            .child(plus_icon(self.look.muted))
            .child("Add")
            .into_any_element()
    }

    fn render_add_panel(&self, cx: &mut App) -> AnyElement {
        let title = format!("Add to {}", self.agent.name);
        let drop_zone = self.on_add_files.as_ref().map(|cb| {
            let cb_f = cb.clone();
            let st_f = self.state.clone();
            let focus_f = self.focus.clone();
            let tag_bg = self.look.tag;
            div()
                .id(ElementId::from((self.root_id.clone(), "add-files")))
                .role(Role::Button)
                .aria_label("Add files")
                .test_support()
                .w_full()
                .py(px(12.))
                .px(px(10.))
                .rounded(self.look.radius)
                .border_1()
                .border_dashed()
                .border_color(self.look.link)
                .hover(move |s| s.bg(tag_bg))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    st_f.update(cx, |s, cx| {
                        s.open = None;
                        cx.notify();
                    });
                    focus_f.focus(window, cx);
                    cb_f(window, cx);
                })
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(self.look.strong)
                        .child("Drop files to teach"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(self.look.muted)
                        .child("PDF, Markdown, CSV, DOCX"),
                )
        });

        let catalog_el = (!self.catalog.is_empty()).then(|| {
            let mut list = div().w_full().flex().flex_col().gap(px(4.));
            for item in self.catalog {
                let st_a = self.state.clone();
                let focus_a = self.focus.clone();
                let cb_a = self.on_add_tool.clone();
                let item_clone = item.clone();
                let tag_bg = self.look.tag;

                list = list.child(
                    div()
                        .w_full()
                        .px(px(6.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .hover(move |s| s.bg(tag_bg))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(self.render_logo(item.logo.as_ref(), &item.name, 15.0, cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(self.look.strong)
                                        .child(item.name.clone()),
                                )
                                .when_some(
                                    item.note.clone().or_else(|| item.access.clone()),
                                    |d, sub| {
                                        d.child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(self.look.muted)
                                                .child(sub),
                                        )
                                    },
                                ),
                        )
                        .child(
                            div()
                                .id(ElementId::from((
                                    self.root_id.clone(),
                                    format!("add-tool-{}", item.id),
                                )))
                                .role(Role::Button)
                                .aria_label(format!("Add tool {}", item.name))
                                .test_support()
                                .flex_none()
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(6.))
                                .bg(self.look.primary_bg)
                                .flex()
                                .items_center()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(self.look.primary_fg)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    st_a.update(cx, |s, cx| {
                                        s.open = None;
                                        cx.notify();
                                    });
                                    focus_a.focus(window, cx);
                                    if let Some(cb) = &cb_a {
                                        cb(&item_clone, window, cx);
                                    }
                                })
                                .child("Connect"),
                        ),
                );
            }
            list
        });

        div()
            .id(ElementId::from((self.root_id.clone(), "add-dialog")))
            .role(Role::Dialog)
            .aria_label(title.clone())
            .test_support()
            .w(px(POPOVER_W))
            .p(px(12.))
            .rounded(self.look.radius_lg)
            .bg(self.look.overlay)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.popover_shadow.clone())
            .flex()
            .flex_col()
            .gap(px(8.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.look.strong)
                            .child(title),
                    )
                    .child(self.close_popover_btn("add-close")),
            )
            .when_some(drop_zone, |d, dz| d.child(dz))
            .when_some(catalog_el, |d, cat| d.child(cat))
            .into_any_element()
    }

    fn chip_pill(&self, text: SharedString, bg: Hsla, fg: Hsla) -> AnyElement {
        div()
            .h(px(20.))
            .px(px(6.))
            .rounded_full()
            .bg(bg)
            .flex()
            .items_center()
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .whitespace_nowrap()
            .child(text)
            .into_any_element()
    }

    fn close_popover_btn(&self, suffix: &'static str) -> AnyElement {
        let st_c = self.state.clone();
        let focus_c = self.focus.clone();
        let hover_bg = self.look.tag;
        div()
            .id(ElementId::from((self.root_id.clone(), suffix)))
            .role(Role::Button)
            .aria_label("Close details")
            .test_support()
            .flex_none()
            .size(px(22.))
            .rounded(px(6.))
            .hover(move |s| s.bg(hover_bg))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                st_c.update(cx, |s, cx| {
                    s.open = None;
                    cx.notify();
                });
                focus_c.focus(window, cx);
            })
            .child(close_icon(self.look.muted))
            .into_any_element()
    }

    fn memory_jump_link(
        &self,
        prefix: &'static str,
        label: String,
        target_id: SharedString,
        color: Hsla,
    ) -> AnyElement {
        let st_j = self.state.clone();
        let focus_j = self.focus.clone();
        let tid = target_id.clone();
        let hover_bg = self.look.tag;
        div()
            .id(ElementId::from((
                self.root_id.clone(),
                format!("{prefix}-{target_id}"),
            )))
            .role(Role::Button)
            .aria_label(label.clone())
            .test_support()
            .w_full()
            .px(px(6.))
            .py(px(4.))
            .rounded(px(5.))
            .hover(move |s| s.bg(hover_bg))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(12.))
            .text_color(color)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                st_j.update(cx, |s, cx| {
                    s.open = Some(OpenPanel::Memory(tid.clone()));
                    cx.notify();
                });
                focus_j.focus(window, cx);
            })
            .child(label)
            .into_any_element()
    }
}

impl RenderOnce for MemoryGraph {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let agent = self.agent;
        let title = self.title;
        let memories = self.memories;
        let tools = self.tools;
        let using = self.using;
        let recalling = self.recalling;
        let learning = self.learning;
        let catalog = self.catalog;
        let now_opt = self.now;
        let explicit_width = self.width;
        let on_toggle_memory = self.on_toggle_memory;
        let on_forget = self.on_forget;
        let on_toggle_tool = self.on_toggle_tool;
        let on_add_tool = self.on_add_tool;
        let on_add_files = self.on_add_files;
        let pin = self.pin;

        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();

        let state = window.use_keyed_state(ElementId::from((id.clone(), "state")), cx, |_, cx| {
            GraphState::new(cx)
        });

        let (
            open_state,
            hovered_memory,
            local_mem_disabled,
            local_tool_disabled,
            measured_w,
            started,
            focus,
        ) = {
            let s = state.read(cx);
            (
                s.open.clone(),
                s.hovered_memory.clone(),
                s.local_mem_disabled.clone(),
                s.local_tool_disabled.clone(),
                s.root_width.get().as_f32(),
                s.started,
                s.focus.clone(),
            )
        };

        let open_panel = if let Some(mid) = pin.open_memory {
            Some(OpenPanel::Memory(mid))
        } else if let Some(tid) = pin.open_tool {
            Some(OpenPanel::Tool(tid))
        } else if pin.open_more_memories {
            Some(OpenPanel::MoreMemories)
        } else if pin.open_more_tools {
            Some(OpenPanel::MoreTools)
        } else if pin.open_add {
            Some(OpenPanel::AddPanel)
        } else {
            open_state
        };

        let using_set: HashSet<SharedString> = using.into_iter().collect();
        let recalling_set: HashSet<SharedString> = recalling.into_iter().collect();

        let has_live = learning
            || tools.iter().any(|t| {
                !local_tool_disabled
                    .get(&t.id)
                    .copied()
                    .unwrap_or(t.disabled)
                    && using_set.contains(&t.id)
            })
            || memories.iter().any(|m| {
                !local_mem_disabled.get(&m.id).copied().unwrap_or(m.disabled)
                    && recalling_set.contains(&m.id)
            });

        let (flow_offset, twinkle_phase) = if let Some(at) = pin.freeze {
            let secs = at.as_secs_f32();
            let flow = (secs * 14.0).rem_euclid(10.0);
            let twinkle = if at.is_zero() {
                None
            } else {
                Some((secs / 1.2) * TAU)
            };
            (flow, twinkle)
        } else if has_live && !reduce_motion {
            window.request_animation_frame();
            let secs = started.elapsed().as_secs_f32();
            ((secs * 14.0).rem_euclid(10.0), Some((secs / 1.2) * TAU))
        } else {
            (0.0, None)
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let effective_w = explicit_width
            .map(f32::from)
            .or_else(|| (measured_w > 1.0).then_some(measured_w))
            .unwrap_or(760.0);
        let now_ms = now_opt.unwrap_or_else(now_epoch_ms);
        let has_add = on_add_tool.is_some() || on_add_files.is_some() || !catalog.is_empty();

        // Active memory for hover/selected relation arcs and `via` tool highlighting.
        let focus_mem_id: Option<SharedString> = match &open_panel {
            Some(OpenPanel::Memory(mid)) => Some(mid.clone()),
            _ => hovered_memory,
        };
        let lit_via_tool_id: Option<SharedString> = focus_mem_id
            .as_deref()
            .and_then(|mid| memories.iter().find(|m| m.id.as_ref() == mid))
            .and_then(|m| m.via.clone());

        let rctx = RenderCtx {
            root_id: id.clone(),
            state: state.clone(),
            focus: focus.clone(),
            look: look.clone(),
            tnum_font: tnum_font.clone(),
            now_ms,
            scale_factor: window.scale_factor().clamp(1.0, 2.0),
            twinkle_phase,
            agent: &agent,
            memories: &memories,
            tools: &tools,
            catalog: &catalog,
            using_set,
            recalling_set,
            mem_disabled_map: local_mem_disabled,
            tool_disabled_map: local_tool_disabled,
            open_panel: open_panel.clone(),
            learning,
            has_add,
            on_toggle_memory,
            on_forget,
            on_toggle_tool,
            on_add_tool,
            on_add_files,
        };

        // Optional header bar (when `title` is present).
        let active_mem_count = memories.iter().filter(|m| !m.outdated).count();
        let header_bar = title.as_ref().map(|t| {
            div()
                .w_full()
                .mb(px(12.))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(t.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(memory_count_label(active_mem_count))
                        .when(!tools.is_empty(), |d| {
                            d.child(tool_count_label(tools.len()))
                        }),
                )
        });

        let wide = effective_w >= WIDE_BREAKPOINT;
        let mut stage_children: Vec<AnyElement> = Vec::new();
        let mut wires: Vec<WireSegment> = Vec::new();
        let mut outer_arcs: Vec<OuterArc> = Vec::new();
        let mut mem_rect_by_id: HashMap<SharedString, RectF> = HashMap::new();
        let mut tool_rect_by_id: HashMap<SharedString, RectF> = HashMap::new();
        let mut more_mem_indices: Vec<usize> = Vec::new();
        let mut more_tool_indices: Vec<usize> = Vec::new();
        let mut more_mem_rect: Option<RectF> = None;
        let mut more_tool_rect: Option<RectF> = None;
        let agent_rect: RectF;
        let stage_h: f32;

        if wide {
            let geom = compute_wide_stage(effective_w, !tools.is_empty());
            agent_rect = geom.agent;
            stage_h = geom.stage_h;

            let mem_slots = assign_ring_slots(memories.len());
            let tool_slots = assign_ring_slots(tools.len());

            // Collect placed cards with unique numeric keys for connector calculation.
            let mut placed: Vec<(usize, RectF)> = Vec::new();
            for (slot_idx, _) in &mem_slots {
                placed.push((*slot_idx, geom.left_slots[*slot_idx]));
            }
            for (slot_idx, _) in &tool_slots {
                placed.push((SLOTS + *slot_idx, geom.right_slots[*slot_idx]));
            }
            let conn_map = compute_wide_connectors(geom.agent, &placed);

            // Render memory cards & wires.
            for (slot_idx, entry) in mem_slots {
                let rect = geom.left_slots[slot_idx];
                let kind = match &entry {
                    RingSlotEntry::Item(i) => {
                        let m = &memories[*i];
                        mem_rect_by_id.insert(m.id.clone(), rect);
                        stage_children.push(rctx.render_memory_card(m, rect, cx));
                        if rctx.is_mem_disabled(m) {
                            WireKind::Off
                        } else if rctx.is_mem_hot(m) {
                            WireKind::Hot
                        } else if m.outdated {
                            WireKind::Old
                        } else {
                            WireKind::Normal
                        }
                    }
                    RingSlotEntry::More(idxs) => {
                        let any_hot = idxs.iter().any(|&i| rctx.is_mem_hot(&memories[i]));
                        more_mem_indices = idxs.clone();
                        more_mem_rect = Some(rect);
                        stage_children.push(rctx.render_more_card(false, idxs, rect, cx));
                        if any_hot {
                            WireKind::Hot
                        } else {
                            WireKind::Normal
                        }
                    }
                };
                if let Some((from, pts)) = conn_map.get(&slot_idx) {
                    wires.push(WireSegment {
                        from: *from,
                        pts: pts.clone(),
                        kind,
                    });
                }
            }

            // Render tool cards & wires.
            for (slot_idx, entry) in tool_slots {
                let rect = geom.right_slots[slot_idx];
                let kind = match &entry {
                    RingSlotEntry::Item(i) => {
                        let t = &tools[*i];
                        tool_rect_by_id.insert(t.id.clone(), rect);
                        stage_children.push(rctx.render_tool_card(t, rect, cx));
                        if rctx.is_tool_disabled(t) {
                            WireKind::Off
                        } else if rctx.is_tool_hot(t) {
                            WireKind::Hot
                        } else if lit_via_tool_id.as_ref() == Some(&t.id) {
                            WireKind::Lit
                        } else {
                            WireKind::Normal
                        }
                    }
                    RingSlotEntry::More(idxs) => {
                        let any_hot = idxs.iter().any(|&i| rctx.is_tool_hot(&tools[i]));
                        let any_lit = idxs
                            .iter()
                            .any(|&i| lit_via_tool_id.as_ref() == Some(&tools[i].id));
                        more_tool_indices = idxs.clone();
                        more_tool_rect = Some(rect);
                        stage_children.push(rctx.render_more_card(true, idxs, rect, cx));
                        if any_hot {
                            WireKind::Hot
                        } else if any_lit {
                            WireKind::Lit
                        } else {
                            WireKind::Normal
                        }
                    }
                };
                if let Some((from, pts)) = conn_map.get(&(SLOTS + slot_idx)) {
                    wires.push(WireSegment {
                        from: *from,
                        pts: pts.clone(),
                        kind,
                    });
                }
            }

            // Center agent card.
            stage_children.push(rctx.render_agent_card(geom.agent, cx));
        } else {
            let narrow = compute_narrow_layout(effective_w, memories.len(), tools.len());
            agent_rect = narrow.agent;
            stage_h = narrow.stage_h;

            stage_children.push(rctx.render_agent_card(narrow.agent, cx));

            if let Some(hy) = narrow.mem_header_y {
                stage_children.push(
                    div()
                        .absolute()
                        .left(px(30.))
                        .top(px(hy))
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(format!("Memory {active_mem_count}"))
                        .into_any_element(),
                );
            }
            for (m, &rect) in memories.iter().zip(narrow.mem_rects.iter()) {
                mem_rect_by_id.insert(m.id.clone(), rect);
                stage_children.push(rctx.render_memory_card(m, rect, cx));
                let from = (NARROW_RAIL_X, narrow.agent.h);
                let to = (rect.x, rect.cy());
                let kind = if rctx.is_mem_disabled(m) {
                    WireKind::Off
                } else if rctx.is_mem_hot(m) {
                    WireKind::Hot
                } else if m.outdated {
                    WireKind::Old
                } else {
                    WireKind::Normal
                };
                wires.push(WireSegment {
                    from,
                    pts: l_elbow_polyline(from, to, CORNER_R),
                    kind,
                });
            }

            if let Some(hy) = narrow.tool_header_y {
                stage_children.push(
                    div()
                        .absolute()
                        .left(px(30.))
                        .top(px(hy))
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(format!("Tools {}", tools.len()))
                        .into_any_element(),
                );
            }
            for (t, &rect) in tools.iter().zip(narrow.tool_rects.iter()) {
                tool_rect_by_id.insert(t.id.clone(), rect);
                stage_children.push(rctx.render_tool_card(t, rect, cx));
                let from = (NARROW_RAIL_X, narrow.agent.h);
                let to = (rect.x, rect.cy());
                let kind = if rctx.is_tool_disabled(t) {
                    WireKind::Off
                } else if rctx.is_tool_hot(t) {
                    WireKind::Hot
                } else if lit_via_tool_id.as_ref() == Some(&t.id) {
                    WireKind::Lit
                } else {
                    WireKind::Normal
                };
                wires.push(WireSegment {
                    from,
                    pts: l_elbow_polyline(from, to, CORNER_R),
                    kind,
                });
            }
        }

        // Outer dashed arcs when a memory is hovered or selected.
        if let Some(fid) = &focus_mem_id
            && let Some(src_mem) = memories.iter().find(|m| &m.id == fid)
            && let Some(&src_rect) = mem_rect_by_id.get(fid)
        {
            let mut linked: Vec<(SharedString, bool)> = Vec::new();
            for rid in &src_mem.related {
                linked.push((rid.clone(), false));
            }
            if let Some(old) = &src_mem.replaces {
                linked.push((old.clone(), true));
            }
            for other in &memories {
                if other.replaces.as_ref() == Some(fid) {
                    linked.push((other.id.clone(), true));
                } else if other.related.contains(fid) && !linked.iter().any(|(x, _)| x == &other.id)
                {
                    linked.push((other.id.clone(), false));
                }
            }
            for (tid, is_replace) in linked {
                if let Some(&dst_rect) = mem_rect_by_id.get(&tid) {
                    let (p0, ctrl, p1) = if wide {
                        let out_x = (src_rect.x.min(dst_rect.x) - 18.0).max(2.0);
                        (
                            (src_rect.x, src_rect.cy()),
                            (out_x, (src_rect.cy() + dst_rect.cy()) * 0.5),
                            (dst_rect.x, dst_rect.cy()),
                        )
                    } else {
                        let out_x = (src_rect.right().max(dst_rect.right()) - 6.0).max(0.0);
                        (
                            (src_rect.right(), src_rect.cy()),
                            (out_x + 12.0, (src_rect.cy() + dst_rect.cy()) * 0.5),
                            (dst_rect.right(), dst_rect.cy()),
                        )
                    };
                    outer_arcs.push(OuterArc {
                        pts: quad_bezier_polyline(p0, ctrl, p1),
                        is_replace,
                    });
                }
            }
        }

        // Active floating popover (deferred above cards & junction rings).
        let popover_el: Option<AnyElement> = open_panel.as_ref().and_then(|panel| match panel {
            OpenPanel::Memory(mid) => {
                let mem = memories.iter().find(|m| &m.id == mid)?;
                let anchor = mem_rect_by_id
                    .get(mid)
                    .copied()
                    .or(more_mem_rect)
                    .unwrap_or(agent_rect);
                let pop_x = anchor.x.clamp(0.0, (effective_w - POPOVER_W).max(0.0));
                let pop_y = (anchor.bottom() + 6.0).min((stage_h - 140.0).max(0.0));
                let pop = rctx.render_memory_popover(mem, cx);
                Some(
                    deferred(div().absolute().left(px(pop_x)).top(px(pop_y)).child(pop))
                        .with_priority(30)
                        .into_any_element(),
                )
            }
            OpenPanel::Tool(tid) => {
                let tool = tools.iter().find(|t| &t.id == tid)?;
                let anchor = tool_rect_by_id
                    .get(tid)
                    .copied()
                    .or(more_tool_rect)
                    .unwrap_or(agent_rect);
                let pop_x =
                    (anchor.right() - POPOVER_W).clamp(0.0, (effective_w - POPOVER_W).max(0.0));
                let pop_y = (anchor.bottom() + 6.0).min((stage_h - 140.0).max(0.0));
                let pop = rctx.render_tool_popover(tool, cx);
                Some(
                    deferred(div().absolute().left(px(pop_x)).top(px(pop_y)).child(pop))
                        .with_priority(30)
                        .into_any_element(),
                )
            }
            OpenPanel::MoreMemories => {
                let anchor = more_mem_rect.unwrap_or(agent_rect);
                let pop_x = anchor.x.clamp(0.0, (effective_w - POPOVER_W).max(0.0));
                let pop_y = (anchor.y - 180.0).max(0.0);
                let pop = rctx.render_more_popover(false, &more_mem_indices, cx);
                Some(
                    deferred(div().absolute().left(px(pop_x)).top(px(pop_y)).child(pop))
                        .with_priority(30)
                        .into_any_element(),
                )
            }
            OpenPanel::MoreTools => {
                let anchor = more_tool_rect.unwrap_or(agent_rect);
                let pop_x =
                    (anchor.right() - POPOVER_W).clamp(0.0, (effective_w - POPOVER_W).max(0.0));
                let pop_y = (anchor.y - 180.0).max(0.0);
                let pop = rctx.render_more_popover(true, &more_tool_indices, cx);
                Some(
                    deferred(div().absolute().left(px(pop_x)).top(px(pop_y)).child(pop))
                        .with_priority(30)
                        .into_any_element(),
                )
            }
            OpenPanel::AddPill => {
                let pill_w = 72.0;
                let pop_x =
                    (agent_rect.cx() - pill_w * 0.5).clamp(0.0, (effective_w - pill_w).max(0.0));
                let pop_y = agent_rect.bottom() + 8.0;
                let pill = rctx.render_add_pill();
                Some(
                    deferred(div().absolute().left(px(pop_x)).top(px(pop_y)).child(pill))
                        .with_priority(30)
                        .into_any_element(),
                )
            }
            OpenPanel::AddPanel => {
                let pop_x = (agent_rect.cx() - POPOVER_W * 0.5)
                    .clamp(0.0, (effective_w - POPOVER_W).max(0.0));
                let pop_y = (agent_rect.bottom() + 8.0).min((stage_h - 140.0).max(0.0));
                let panel_el = rctx.render_add_panel(cx);
                Some(
                    deferred(
                        div()
                            .absolute()
                            .left(px(pop_x))
                            .top(px(pop_y))
                            .child(panel_el),
                    )
                    .with_priority(30)
                    .into_any_element(),
                )
            }
        });

        let stage_inner = div()
            .relative()
            .w_full()
            .h(px(stage_h))
            .children(stage_children)
            .when_some(popover_el, |d, pop| d.child(pop));

        let stage = StageHost {
            content: stage_inner.into_any_element(),
            wires,
            outer_arcs,
            flow_offset,
            look: look.clone(),
        };

        let st_measure = state.clone();
        let width_probe = canvas(
            move |b: Bounds<Pixels>, window, cx| {
                let prev = st_measure.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let st_bg = state.clone();
        let st_key = state.clone();
        let region_label = title
            .clone()
            .unwrap_or_else(|| SharedString::from(format!("{} memory graph", agent.name)));

        div()
            .id(id)
            .role(Role::Region)
            .aria_label(region_label)
            .track_focus(&focus)
            .relative()
            .when_some(explicit_width, |d, w| d.w(w))
            .when(explicit_width.is_none(), |d| d.w_full())
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                st_bg.update(cx, |s, cx| {
                    if s.open.is_some() {
                        s.open = None;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" && !ev.keystroke.modifiers.modified() {
                    st_key.update(cx, |s, cx| {
                        if s.open.is_some() {
                            s.open = None;
                            cx.stop_propagation();
                            cx.notify();
                        }
                    });
                }
            })
            .child(width_probe)
            .when_some(header_bar, |d, bar| d.child(bar))
            .child(stage)
    }
}

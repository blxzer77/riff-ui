//! riff-uiux `AgentGraph`: live two-orbit network of a lead agent, subagents,
//! tools, and human checkpoints connected by call-weighted orthogonal rounded
//! links, status badges, alert chips, and an interactive node inspector dialog.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::{
    AnyElement, App, Bounds, Corners, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, canvas, div, font, point,
    prelude::FluentBuilder as _, px, size,
};

use crate::paint::{format_grouped, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
pub use style::GraphNodeIcon;
use style::{
    BREATHE_PERIOD_MS, BadgeGlyph, CALLS_PER_MIN_WINDOW_MS, CORNER_RADIUS, DEFAULT_HEAT_WINDOW_MS,
    DEFAULT_WIDTH, IDLE_THRESHOLD_MS, Look, NARROW_BP, PULSE_PERIOD_MS, SPIN_PERIOD_MS,
    center_halo_image, icon_close, icon_network, icon_person, node_icon_el, paint_badge_glyph,
};

pub type SelectNodeHandler = Rc<dyn Fn(Option<&GraphNode>, &mut Window, &mut App) + 'static>;
pub type CostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Structural role of a [`GraphNode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GraphNodeKind {
    #[default]
    Agent,
    Tool,
    User,
}

/// Live runtime status of a [`GraphNode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GraphNodeStatus {
    #[default]
    Idle,
    Working,
    Waiting,
    Done,
    Error,
}

/// One node in [`AgentGraph`].
#[derive(Clone, Debug, PartialEq)]
pub struct GraphNode {
    pub id: SharedString,
    pub name: SharedString,
    pub short: Option<SharedString>,
    pub kind: GraphNodeKind,
    pub lead: bool,
    pub status: GraphNodeStatus,
    pub detail: Option<SharedString>,
    pub doing: Option<SharedString>,
    pub cost: Option<f64>,
    pub icon: Option<GraphNodeIcon>,
    pub brand: bool,
}

impl GraphNode {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            short: None,
            kind: GraphNodeKind::Agent,
            lead: false,
            status: GraphNodeStatus::Idle,
            detail: None,
            doing: None,
            cost: None,
            icon: None,
            brand: false,
        }
    }

    pub fn agent(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self::new(id, name).kind(GraphNodeKind::Agent)
    }

    pub fn tool(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self::new(id, name).kind(GraphNodeKind::Tool)
    }

    pub fn user(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self::new(id, name).kind(GraphNodeKind::User)
    }

    pub fn kind(mut self, kind: GraphNodeKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn short(mut self, short: impl Into<SharedString>) -> Self {
        let s = short.into();
        self.short = (!s.is_empty()).then_some(s);
        self
    }

    pub fn lead(mut self, lead: bool) -> Self {
        self.lead = lead;
        self
    }

    pub fn status(mut self, status: GraphNodeStatus) -> Self {
        self.status = status;
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn doing(mut self, doing: impl Into<SharedString>) -> Self {
        let d = doing.into();
        self.doing = (!d.is_empty()).then_some(d);
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }

    pub fn icon(mut self, icon: GraphNodeIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn brand(mut self, brand: bool) -> Self {
        self.brand = brand;
        self
    }
}

/// A declared static edge between two [`GraphNode`]s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphEdge {
    pub from: SharedString,
    pub to: SharedString,
}

impl GraphEdge {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

/// Outcome of a [`GraphCall`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GraphCallStatus {
    Running,
    #[default]
    Ok,
    Error,
}

/// One recorded tool or inter-agent call rendered along an edge and inside the
/// node detail inspector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphCall {
    pub id: SharedString,
    pub from: SharedString,
    pub to: SharedString,
    pub label: SharedString,
    pub at: i64,
    pub duration_ms: Option<u64>,
    pub status: GraphCallStatus,
}

impl GraphCall {
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
        label: impl Into<SharedString>,
        at: i64,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            label: label.into(),
            at,
            duration_ms: None,
            status: GraphCallStatus::Ok,
        }
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn status(mut self, status: GraphCallStatus) -> Self {
        self.status = status;
        self
    }
}

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct AgentGraphPin {
    pub selected: Option<SharedString>,
    pub hovered: Option<SharedString>,
    pub freeze: Option<Duration>,
}

/// Default USD cost formatter matching upstream (`$0.00`, `<$0.01` when `0 < |v| < 0.005`).
pub fn format_cost(amount: f64) -> String {
    if !amount.is_finite() {
        return "$0.00".to_owned();
    }
    let sign = if amount < 0.0 { "-" } else { "" };
    let abs = amount.abs();
    if abs > 0.0 && abs < 0.005 {
        return format!("{sign}<$0.01");
    }
    let cents = (abs * 100.0).round() as u64;
    let whole = cents / 100;
    let frac = cents % 100;
    format!("{sign}${}.{frac:02}", format_grouped(whole))
}

fn format_call_duration(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.1}s", ms as f64 / 1000.0)
    }
}

fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        words
            .iter()
            .take(2)
            .filter_map(|w| w.chars().next())
            .flat_map(char::to_uppercase)
            .collect()
    } else {
        name.chars().take(2).flat_map(char::to_uppercase).collect()
    }
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// --- Exact two-orbit placement & orthogonal rounded routing -----------------

pub(crate) fn node_size(kind: GraphNodeKind, lead: bool, narrow: bool) -> f32 {
    if narrow {
        match (kind, lead) {
            (GraphNodeKind::Agent, true) => 42.0,
            (GraphNodeKind::Agent, false) => 34.0,
            (GraphNodeKind::Tool | GraphNodeKind::User, _) => 28.0,
        }
    } else {
        match (kind, lead) {
            (GraphNodeKind::Agent, true) => 56.0,
            (GraphNodeKind::Agent, false) => 46.0,
            (GraphNodeKind::Tool | GraphNodeKind::User, _) => 34.0,
        }
    }
}

pub(crate) fn default_stage_height(w: f32) -> f32 {
    let narrow = w < NARROW_BP;
    let base = if narrow {
        (w * 1.7).clamp(380.0, 640.0)
    } else {
        (w * 0.6).clamp(360.0, 520.0)
    };
    base.round() + 32.0
}

struct ArcEllipse {
    xs: Vec<f32>,
    ys: Vec<f32>,
    cum: Vec<f32>,
    total: f32,
}

impl ArcEllipse {
    fn new(cx: f32, cy: f32, rx: f32, ry: f32) -> Self {
        const SEGS: usize = 240;
        let mut xs: Vec<f32> = Vec::with_capacity(SEGS + 1);
        let mut ys: Vec<f32> = Vec::with_capacity(SEGS + 1);
        let mut cum: Vec<f32> = Vec::with_capacity(SEGS + 1);
        for i in 0..=SEGS {
            let theta = -FRAC_PI_2 + TAU * (i as f32 / SEGS as f32);
            let x: f32 = cx + rx * theta.cos();
            let y: f32 = cy + ry * theta.sin();
            if i == 0 {
                cum.push(0.0);
            } else {
                let d = (x - xs[i - 1]).hypot(y - ys[i - 1]);
                cum.push(cum[i - 1] + d);
            }
            xs.push(x);
            ys.push(y);
        }
        let total = *cum.last().unwrap_or(&1.0);
        Self { xs, ys, cum, total }
    }

    fn point(&self, frac: f32) -> (f32, f32) {
        let f = frac.rem_euclid(1.0);
        let target = f * self.total;
        let idx = match self.cum.binary_search_by(|v| v.total_cmp(&target)) {
            Ok(i) => return (self.xs[i], self.ys[i]),
            Err(i) => i.saturating_sub(1).min(self.xs.len() - 2),
        };
        let span = (self.cum[idx + 1] - self.cum[idx]).max(1e-6);
        let t = ((target - self.cum[idx]) / span).clamp(0.0, 1.0);
        (
            self.xs[idx] + (self.xs[idx + 1] - self.xs[idx]) * t,
            self.ys[idx] + (self.ys[idx + 1] - self.ys[idx]) * t,
        )
    }
}

fn circular_mean(fracs: &[f32]) -> f32 {
    if fracs.is_empty() {
        return 0.0;
    }
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    for &f in fracs {
        let a = f * TAU;
        sx += a.cos();
        sy += a.sin();
    }
    if sx.hypot(sy) < 1e-6 {
        return fracs[0].rem_euclid(1.0);
    }
    sy.atan2(sx).rem_euclid(TAU) / TAU
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct PlacedNode {
    pub id: SharedString,
    pub x: f32,
    pub y: f32,
    pub ring: u8,
    pub size: f32,
    pub is_lead: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct OrbitLayout {
    pub cx: f32,
    pub cy: f32,
    pub rx: f32,
    pub ry: f32,
    pub ix: f32,
    pub iy: f32,
    pub nodes: HashMap<SharedString, PlacedNode>,
}

pub(crate) fn canonical_edge_key(a: &str, b: &str) -> (SharedString, SharedString) {
    if a <= b {
        (a.to_owned().into(), b.to_owned().into())
    } else {
        (b.to_owned().into(), a.to_owned().into())
    }
}

pub(crate) fn collect_edge_keys(
    nodes: &[GraphNode],
    edges: &[GraphEdge],
    calls: &[GraphCall],
) -> Vec<(SharedString, SharedString)> {
    let valid: BTreeSet<&str> = nodes.iter().map(|n| n.id.as_ref()).collect();
    let mut seen: BTreeSet<(SharedString, SharedString)> = BTreeSet::new();
    let mut out = Vec::new();
    let mut push = |a: &str, b: &str| {
        if a == b || !valid.contains(a) || !valid.contains(b) {
            return;
        }
        let key = canonical_edge_key(a, b);
        if seen.insert(key.clone()) {
            out.push(key);
        }
    };
    for e in edges {
        push(e.from.as_ref(), e.to.as_ref());
    }
    for c in calls {
        push(c.from.as_ref(), c.to.as_ref());
    }
    out
}

/// Exact two-orbit placement algorithm matching upstream `_(nodes, edges, w, h)`.
pub(crate) fn place_two_orbit(
    nodes: &[GraphNode],
    edge_keys: &[(SharedString, SharedString)],
    w: f32,
    h: f32,
) -> OrbitLayout {
    let narrow = w < NARROW_BP;
    let tool_size = node_size(GraphNodeKind::Tool, false, narrow);
    let half_tool = tool_size * 0.5;
    let pad_x = half_tool + if narrow { 28.0 } else { 48.0 };
    let pad_top = half_tool + if narrow { 40.0 } else { 46.0 };
    let pad_bot = pad_top;
    let cx = w * 0.5;
    let rx = (w * 0.5 - pad_x).max(40.0);
    let ry = ((h - pad_top - pad_bot) * 0.5).max(40.0);
    let cy = pad_top + ry;
    let ix = 0.5f32;
    let iy = if narrow { 0.64 } else { 0.5 };

    let inner = ArcEllipse::new(cx, cy, rx * ix, ry * iy);
    let outer = ArcEllipse::new(cx, cy, rx, ry);

    // Undirected adjacency
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for (a, b) in edge_keys {
        adj.entry(a.as_ref()).or_default().push(b.as_ref());
        adj.entry(b.as_ref()).or_default().push(a.as_ref());
    }

    let lead_id: Option<&str> = nodes
        .iter()
        .find(|n| n.kind == GraphNodeKind::Agent && n.lead)
        .or_else(|| nodes.iter().find(|n| n.kind == GraphNodeKind::Agent))
        .map(|n| n.id.as_ref());

    let mut placed: HashMap<SharedString, PlacedNode> = HashMap::with_capacity(nodes.len());

    // Ring 0: lead agent at center
    if let Some(lid) = lead_id {
        placed.insert(
            lid.to_owned().into(),
            PlacedNode {
                id: lid.to_owned().into(),
                x: cx,
                y: cy,
                ring: 0,
                size: node_size(GraphNodeKind::Agent, true, narrow),
                is_lead: true,
            },
        );
    }

    // Ring 1: other agents evenly around inner ellipse
    let other_agents: Vec<&GraphNode> = nodes
        .iter()
        .filter(|n| n.kind == GraphNodeKind::Agent && Some(n.id.as_ref()) != lead_id)
        .collect();
    let mut agent_frac: HashMap<&str, f32> = HashMap::new();
    let te_len = other_agents.len();
    for (i, a) in other_agents.iter().enumerate() {
        let frac = if te_len == 1 {
            0.5
        } else {
            (i as f32 + 0.5) / te_len as f32
        };
        let (x, y) = inner.point(frac);
        agent_frac.insert(a.id.as_ref(), frac);
        placed.insert(
            a.id.clone(),
            PlacedNode {
                id: a.id.clone(),
                x,
                y,
                ring: 1,
                size: node_size(GraphNodeKind::Agent, false, narrow),
                is_lead: false,
            },
        );
    }

    // Ring 2: outer nodes (tools + user) sorted by preferred angle
    let outer_nodes: Vec<&GraphNode> = nodes
        .iter()
        .filter(|n| n.kind != GraphNodeKind::Agent)
        .collect();
    let c_len = outer_nodes.len();
    let mut outer_items: Vec<(usize, &GraphNode, f32)> = outer_nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let neigh_fracs: Vec<f32> = adj
                .get(n.id.as_ref())
                .map(|list| {
                    list.iter()
                        .filter_map(|nid| agent_frac.get(nid).copied())
                        .collect()
                })
                .unwrap_or_default();
            let pref = if !neigh_fracs.is_empty() {
                circular_mean(&neigh_fracs)
            } else if n.kind == GraphNodeKind::User {
                0.0
            } else {
                (i as f32 + 0.5) / c_len.max(1) as f32
            };
            (i, *n, pref)
        })
        .collect();

    outer_items.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));

    let base_offset = if c_len > 0 {
        let diffs: Vec<f32> = outer_items
            .iter()
            .enumerate()
            .map(|(i, item)| (item.2 - i as f32 / c_len as f32).rem_euclid(1.0))
            .collect();
        circular_mean(&diffs)
    } else {
        0.0
    };

    let mut outer_order: Vec<SharedString> = Vec::with_capacity(c_len);
    for (i, (_, n, _)) in outer_items.iter().enumerate() {
        let frac = (base_offset + i as f32 / c_len as f32).rem_euclid(1.0);
        let (x, y) = outer.point(frac);
        placed.insert(
            n.id.clone(),
            PlacedNode {
                id: n.id.clone(),
                x,
                y,
                ring: 2,
                size: node_size(n.kind, false, narrow),
                is_lead: false,
            },
        );
        outer_order.push(n.id.clone());
    }

    // Collision avoidance for outer nodes
    let (mx, my) = if narrow { (64.0, 76.0) } else { (96.0, 84.0) };
    let collides =
        |map: &HashMap<SharedString, PlacedNode>, id: &str, x: f32, y: f32, scale: f32| {
            map.values().any(|o| {
                o.id.as_ref() != id && (x - o.x).abs() < mx * scale && (y - o.y).abs() < my * scale
            })
        };

    let x_min = (half_tool + 12.0).min(w * 0.5);
    let x_max = (w - half_tool - 12.0).max(w * 0.5);
    let y_min = (half_tool + 24.0).min(h * 0.5);
    let y_max = (h - half_tool - 24.0).max(h * 0.5);

    for oid in &outer_order {
        let (ox, oy) = {
            let p = &placed[oid];
            (p.x, p.y)
        };
        if collides(&placed, oid.as_ref(), ox, oy, 0.8) {
            let base_ang = (oy - cy).atan2(ox - cx);
            let offsets = [0.0f32, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6];
            'spiral: for step in 1..=15 {
                let dist = step as f32 * 8.0;
                for &ang_off in &offsets {
                    let ang = base_ang + ang_off;
                    let nx = (ox + dist * ang.cos()).clamp(x_min, x_max);
                    let ny = (oy + dist * ang.sin()).clamp(y_min, y_max);
                    if !collides(&placed, oid.as_ref(), nx, ny, 0.8) {
                        if let Some(p) = placed.get_mut(oid) {
                            p.x = nx;
                            p.y = ny;
                        }
                        break 'spiral;
                    }
                }
            }
        }
    }

    // Orthogonal snap to connected ring-1 (or ring-0) neighbor
    let snap_lim = (w * 0.12).min(96.0);
    for oid in &outer_order {
        let target_xy = adj.get(oid.as_ref()).and_then(|neighs| {
            neighs
                .iter()
                .filter_map(|nid| placed.get(*nid))
                .filter(|p| p.ring == 1)
                .map(|p| (p.x, p.y))
                .next()
                .or_else(|| {
                    neighs
                        .iter()
                        .filter_map(|nid| placed.get(*nid))
                        .filter(|p| p.ring == 0)
                        .map(|p| (p.x, p.y))
                        .next()
                })
        });
        let Some((tx, ty)) = target_xy else {
            continue;
        };
        let (ox, oy) = (placed[oid].x, placed[oid].y);
        let dx = (ox - tx).abs();
        let dy = (oy - ty).abs();
        let can_snap_x =
            dx <= 8.0 || (dx <= snap_lim && !collides(&placed, oid.as_ref(), tx, oy, 1.0));
        let can_snap_y =
            dy <= 8.0 || (dy <= snap_lim && !collides(&placed, oid.as_ref(), ox, ty, 1.0));
        if dx <= dy {
            if can_snap_x {
                if let Some(p) = placed.get_mut(oid) {
                    p.x = tx;
                }
            } else if can_snap_y && let Some(p) = placed.get_mut(oid) {
                p.y = ty;
            }
        } else if can_snap_y {
            if let Some(p) = placed.get_mut(oid) {
                p.y = ty;
            }
        } else if can_snap_x && let Some(p) = placed.get_mut(oid) {
            p.x = tx;
        }
    }

    OrbitLayout {
        cx,
        cy,
        rx,
        ry,
        ix,
        iy,
        nodes: placed,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PortSide {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TurnMode {
    V,
    H,
    VH,
    HV,
}

#[derive(Clone, Debug)]
pub(crate) struct RoutedEdge {
    pub a: SharedString,
    pub b: SharedString,
    pub start: (f32, f32),
    pub corner: Option<(f32, f32)>,
    pub end: (f32, f32),
    pub corner_r: f32,
}

impl RoutedEdge {
    pub(crate) fn sample_point(&self, t: f32) -> (f32, f32) {
        let t = t.clamp(0.0, 1.0);
        match self.corner {
            None => (
                self.start.0 + (self.end.0 - self.start.0) * t,
                self.start.1 + (self.end.1 - self.start.1) * t,
            ),
            Some(k) => {
                let d1 = (k.0 - self.start.0).hypot(k.1 - self.start.1);
                let d2 = (self.end.0 - k.0).hypot(self.end.1 - k.1);
                let total = (d1 + d2).max(1e-5);
                let s = t * total;
                if s <= d1 {
                    let u = (s / d1.max(1e-5)).clamp(0.0, 1.0);
                    (
                        self.start.0 + (k.0 - self.start.0) * u,
                        self.start.1 + (k.1 - self.start.1) * u,
                    )
                } else {
                    let u = ((s - d1) / d2.max(1e-5)).clamp(0.0, 1.0);
                    (k.0 + (self.end.0 - k.0) * u, k.1 + (self.end.1 - k.1) * u)
                }
            }
        }
    }
}

fn seg_hits_box(a: (f32, f32), b: (f32, f32), cx: f32, cy: f32, half: f32) -> bool {
    let min_x = cx - half;
    let max_x = cx + half;
    let min_y = cy - half;
    let max_y = cy + half;
    if (a.0 - b.0).abs() < 0.5 {
        // Vertical segment
        let x = (a.0 + b.0) * 0.5;
        let y0 = a.1.min(b.1);
        let y1 = a.1.max(b.1);
        x >= min_x && x <= max_x && y1 >= min_y && y0 <= max_y
    } else {
        // Horizontal segment
        let y = (a.1 + b.1) * 0.5;
        let x0 = a.0.min(b.0);
        let x1 = a.0.max(b.0);
        y >= min_y && y <= max_y && x1 >= min_x && x0 <= max_x
    }
}

fn count_turn_hits(
    mode: TurnMode,
    p: &PlacedNode,
    q: &PlacedNode,
    all: &HashMap<SharedString, PlacedNode>,
) -> usize {
    let corner = match mode {
        TurnMode::VH => (p.x, q.y),
        TurnMode::HV => (q.x, p.y),
        TurnMode::V | TurnMode::H => return 0,
    };
    let mut hits = 0usize;
    for other in all.values() {
        if other.id == p.id || other.id == q.id {
            continue;
        }
        let half = other.size * 0.5 + 6.0;
        if seg_hits_box((p.x, p.y), corner, other.x, other.y, half)
            || seg_hits_box(corner, (q.x, q.y), other.x, other.y, half)
        {
            hits += 1;
        }
    }
    hits
}

/// Exact orthogonal rounded link routing matching upstream `ee(...)`.
pub(crate) fn route_edges(
    edge_keys: &[(SharedString, SharedString)],
    layout: &OrbitLayout,
    lane_step: f32,
) -> Vec<RoutedEdge> {
    struct EdgeDraft {
        a: SharedString,
        b: SharedString,
        p_id: SharedString,
        q_id: SharedString,
        mode: TurnMode,
        p_side: PortSide,
        q_side: PortSide,
        p_order: f32,
        q_order: f32,
    }

    let mut drafts = Vec::with_capacity(edge_keys.len());
    for (a_id, b_id) in edge_keys {
        let (Some(na), Some(nb)) = (layout.nodes.get(a_id), layout.nodes.get(b_id)) else {
            continue;
        };
        let (p, q) = if na.ring < nb.ring || (na.ring == nb.ring && na.id <= nb.id) {
            (na, nb)
        } else {
            (nb, na)
        };

        let mode = if (q.x - p.x).abs() < 1.0 {
            TurnMode::V
        } else if (q.y - p.y).abs() < 1.0 {
            TurnMode::H
        } else {
            let outward = (q.x - layout.cx).abs() > (p.x - layout.cx).abs();
            let default_mode = if p.ring == 0 {
                TurnMode::VH
            } else if p.ring == q.ring || outward {
                TurnMode::HV
            } else {
                TurnMode::VH
            };
            let alt_mode = if default_mode == TurnMode::VH {
                TurnMode::HV
            } else {
                TurnMode::VH
            };
            let h_def = count_turn_hits(default_mode, p, q, &layout.nodes);
            let h_alt = count_turn_hits(alt_mode, p, q, &layout.nodes);
            if h_alt < h_def {
                alt_mode
            } else {
                default_mode
            }
        };

        let (p_side, q_side, p_order, q_order) = match mode {
            TurnMode::V => {
                if q.y >= p.y {
                    (PortSide::Bottom, PortSide::Top, q.x, p.x)
                } else {
                    (PortSide::Top, PortSide::Bottom, q.x, p.x)
                }
            }
            TurnMode::H => {
                if q.x >= p.x {
                    (PortSide::Right, PortSide::Left, q.y, p.y)
                } else {
                    (PortSide::Left, PortSide::Right, q.y, p.y)
                }
            }
            TurnMode::VH => {
                let ps = if q.y >= p.y {
                    PortSide::Bottom
                } else {
                    PortSide::Top
                };
                let qs = if p.x <= q.x {
                    PortSide::Left
                } else {
                    PortSide::Right
                };
                (ps, qs, q.x, p.y)
            }
            TurnMode::HV => {
                let ps = if q.x >= p.x {
                    PortSide::Right
                } else {
                    PortSide::Left
                };
                let qs = if p.y <= q.y {
                    PortSide::Top
                } else {
                    PortSide::Bottom
                };
                (ps, qs, q.y, p.x)
            }
        };

        drafts.push(EdgeDraft {
            a: a_id.clone(),
            b: b_id.clone(),
            p_id: p.id.clone(),
            q_id: q.id.clone(),
            mode,
            p_side,
            q_side,
            p_order,
            q_order,
        });
    }

    // Group ports sharing (node_id, side) and compute parallel lane offsets
    type PortGroupMap = HashMap<(SharedString, PortSide), Vec<(usize, bool, f32)>>;
    let mut groups: PortGroupMap = HashMap::new();
    for (idx, d) in drafts.iter().enumerate() {
        groups
            .entry((d.p_id.clone(), d.p_side))
            .or_default()
            .push((idx, true, d.p_order));
        groups
            .entry((d.q_id.clone(), d.q_side))
            .or_default()
            .push((idx, false, d.q_order));
    }

    let mut p_offsets = vec![0.0f32; drafts.len()];
    let mut q_offsets = vec![0.0f32; drafts.len()];
    for ((nid, _side), mut members) in groups {
        let count = members.len();
        if count <= 1 {
            continue;
        }
        members.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
        let node_sz = layout.nodes.get(&nid).map_or(34.0, |n| n.size);
        let step = lane_step.min((node_sz * 0.6) / (count - 1) as f32);
        let mid = (count - 1) as f32 * 0.5;
        for (pos, &(e_idx, is_p, _)) in members.iter().enumerate() {
            let off = (pos as f32 - mid) * step;
            if is_p {
                p_offsets[e_idx] = off;
            } else {
                q_offsets[e_idx] = off;
            }
        }
    }

    let port_xy = |n: &PlacedNode, side: PortSide, off: f32| -> (f32, f32) {
        let half = n.size * 0.5;
        match side {
            PortSide::Top => (n.x + off, n.y - half),
            PortSide::Bottom => (n.x + off, n.y + half),
            PortSide::Left => (n.x - half, n.y + off),
            PortSide::Right => (n.x + half, n.y + off),
        }
    };

    let mut out = Vec::with_capacity(drafts.len());
    for (idx, d) in drafts.iter().enumerate() {
        let p = &layout.nodes[&d.p_id];
        let q = &layout.nodes[&d.q_id];
        let mut start = port_xy(p, d.p_side, p_offsets[idx]);
        let mut end = port_xy(q, d.q_side, q_offsets[idx]);

        let corner = match d.mode {
            TurnMode::V => {
                // Keep straight vertical edges strictly vertical
                let avg_x = (start.0 + end.0) * 0.5;
                start.0 = avg_x;
                end.0 = avg_x;
                None
            }
            TurnMode::H => {
                let avg_y = (start.1 + end.1) * 0.5;
                start.1 = avg_y;
                end.1 = avg_y;
                None
            }
            TurnMode::VH => Some((start.0, end.1)),
            TurnMode::HV => Some((end.0, start.1)),
        };

        let corner_r = if let Some(k) = corner {
            let l1 = (k.0 - start.0).hypot(k.1 - start.1);
            let l2 = (end.0 - k.0).hypot(end.1 - k.1);
            CORNER_RADIUS.min(l1 * 0.5).min(l2 * 0.5)
        } else {
            0.0
        };

        out.push(RoutedEdge {
            a: d.a.clone(),
            b: d.b.clone(),
            start,
            corner,
            end,
            corner_r,
        });
    }

    out
}

pub(crate) fn edge_stroke_width(count: usize, max_count: usize) -> f32 {
    if count == 0 {
        return 1.25;
    }
    let max_n = max_count.max(1) as f32;
    1.25 + 2.75 * (count as f32 / max_n).sqrt()
}

fn paint_routed_edge(
    edge: &RoutedEdge,
    origin: Point<Pixels>,
    stroke_w: f32,
    color: Hsla,
    window: &mut Window,
) {
    let pt = |xy: (f32, f32)| point(origin.x + px(xy.0), origin.y + px(xy.1));
    let mut pb = PathBuilder::stroke(px(stroke_w));
    pb.move_to(pt(edge.start));
    if let Some(k) = edge.corner {
        let cr = edge.corner_r;
        if cr > 0.25 {
            let l1 = (k.0 - edge.start.0).hypot(k.1 - edge.start.1).max(1e-5);
            let l2 = (edge.end.0 - k.0).hypot(edge.end.1 - k.1).max(1e-5);
            let cb = (
                k.0 - (k.0 - edge.start.0) / l1 * cr,
                k.1 - (k.1 - edge.start.1) / l1 * cr,
            );
            let ca = (
                k.0 + (edge.end.0 - k.0) / l2 * cr,
                k.1 + (edge.end.1 - k.1) / l2 * cr,
            );
            // Exact quadratic-to-cubic Bezier conversion: C1 = cb + 2/3*(k-cb), C2 = ca + 2/3*(k-ca)
            let c1 = (
                cb.0 + (k.0 - cb.0) * (2.0 / 3.0),
                cb.1 + (k.1 - cb.1) * (2.0 / 3.0),
            );
            let c2 = (
                ca.0 + (k.0 - ca.0) * (2.0 / 3.0),
                ca.1 + (k.1 - ca.1) * (2.0 / 3.0),
            );
            pb.line_to(pt(cb));
            pb.cubic_bezier_to(pt(ca), pt(c1), pt(c2));
            pb.line_to(pt(edge.end));
        } else {
            pb.line_to(pt(k));
            pb.line_to(pt(edge.end));
        }
    } else {
        pb.line_to(pt(edge.end));
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

struct GraphState {
    selected: Option<SharedString>,
    hovered: Option<SharedString>,
    root_width: Cell<Pixels>,
    focus_handle: FocusHandle,
    started: Instant,
}

/// Interactive two-orbit multi-agent topology graph with call-weighted
/// orthogonal links, live status badges, alert chips, and detail inspector.
#[derive(IntoElement)]
pub struct AgentGraph {
    id: ElementId,
    title: SharedString,
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
    calls: Vec<GraphCall>,
    height: Option<Pixels>,
    heat_window_ms: i64,
    now_ms: Option<i64>,
    width: Option<Pixels>,
    on_select: Option<SelectNodeHandler>,
    format_cost: Option<CostFormatter>,
    pin: Option<AgentGraphPin>,
}

impl AgentGraph {
    pub fn new(id: impl Into<ElementId>, nodes: impl IntoIterator<Item = GraphNode>) -> Self {
        Self {
            id: id.into(),
            title: "Agent network".into(),
            nodes: nodes.into_iter().collect(),
            edges: Vec::new(),
            calls: Vec::new(),
            height: None,
            heat_window_ms: DEFAULT_HEAT_WINDOW_MS,
            now_ms: None,
            width: None,
            on_select: None,
            format_cost: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn edges(mut self, edges: impl IntoIterator<Item = GraphEdge>) -> Self {
        self.edges = edges.into_iter().collect();
        self
    }

    pub fn calls(mut self, calls: impl IntoIterator<Item = GraphCall>) -> Self {
        self.calls = calls.into_iter().collect();
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn heat_window_ms(mut self, ms: i64) -> Self {
        self.heat_window_ms = ms.max(1);
        self
    }

    pub fn now_ms(mut self, ms: i64) -> Self {
        self.now_ms = Some(ms);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&GraphNode>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn format_cost(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Some(Rc::new(formatter));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentGraphPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

struct EdgeDrawSpec {
    routed: RoutedEdge,
    stroke_w: f32,
    color: Hsla,
    pulse_frac: Option<f32>,
}

impl RenderOnce for AgentGraph {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();
        let init_w = self.width.unwrap_or(DEFAULT_WIDTH);

        let state: Entity<GraphState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                GraphState {
                    selected: None,
                    hovered: None,
                    root_width: Cell::new(init_w),
                    focus_handle: cx.focus_handle(),
                    started: Instant::now(),
                }
            });

        let (state_selected, state_hovered, measured_w, focus_handle, started) = {
            let s = state.read(cx);
            (
                s.selected.clone(),
                s.hovered.clone(),
                self.width.unwrap_or_else(|| s.root_width.get()),
                s.focus_handle.clone(),
                s.started,
            )
        };

        let selected_id = pin.selected.clone().or(state_selected);
        let hovered_id = pin.hovered.clone().or(state_hovered);
        let focus_node_id = hovered_id.clone().or_else(|| selected_id.clone());

        let root_w = f32::from(measured_w).max(240.0);
        let stage_w = (root_w - 8.0).max(220.0);
        let narrow = stage_w < NARROW_BP;
        let stage_h = self
            .height
            .map(f32::from)
            .unwrap_or_else(|| default_stage_height(stage_w));
        let now = self.now_ms.unwrap_or_else(now_epoch_ms);

        let any_working = self
            .nodes
            .iter()
            .any(|n| n.status == GraphNodeStatus::Working);
        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);

        if !is_frozen && any_working {
            window.request_animation_frame();
        }

        let spin_angle = if is_frozen {
            0.0
        } else {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        };
        let breathe_t = if is_frozen {
            0.0
        } else {
            0.5 - 0.5 * ((anim_ms % BREATHE_PERIOD_MS) / BREATHE_PERIOD_MS * TAU).cos()
        };
        let pulse_phase = (anim_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;

        let cost_fmt = |v: f64| -> String {
            match &self.format_cost {
                Some(f) => f(v),
                None => format_cost(v),
            }
        };

        let nodes_by_id: HashMap<SharedString, &GraphNode> =
            self.nodes.iter().map(|n| (n.id.clone(), n)).collect();
        let edge_keys = collect_edge_keys(&self.nodes, &self.edges, &self.calls);
        let layout = place_two_orbit(&self.nodes, &edge_keys, stage_w, stage_h);
        let lane_step = if narrow { 6.0 } else { 8.0 };
        let routed_edges = route_edges(&edge_keys, &layout, lane_step);

        // Connected neighbor set for hover/selection highlighting
        let mut connected: HashMap<SharedString, BTreeSet<SharedString>> = HashMap::new();
        for (a, b) in &edge_keys {
            connected.entry(a.clone()).or_default().insert(b.clone());
            connected.entry(b.clone()).or_default().insert(a.clone());
        }

        // Edge heat & recency stats
        let heat_start = now - self.heat_window_ms;
        let mut edge_heat: HashMap<(SharedString, SharedString), usize> = HashMap::new();
        let mut edge_last_at: HashMap<(SharedString, SharedString), i64> = HashMap::new();
        for c in &self.calls {
            let key = canonical_edge_key(c.from.as_ref(), c.to.as_ref());
            if c.at >= heat_start && c.at <= now {
                *edge_heat.entry(key.clone()).or_insert(0) += 1;
            }
            let entry = edge_last_at.entry(key).or_insert(c.at);
            if c.at > *entry {
                *entry = c.at;
            }
        }
        let max_heat = edge_heat.values().copied().max().unwrap_or(1).max(1);

        // --- Header Bar (.ui-agg__bar) ---
        let agent_count = self
            .nodes
            .iter()
            .filter(|n| n.kind == GraphNodeKind::Agent)
            .count();
        let tool_count = self
            .nodes
            .iter()
            .filter(|n| n.kind == GraphNodeKind::Tool)
            .count();
        let calls_per_min = self
            .calls
            .iter()
            .filter(|c| c.at > now - CALLS_PER_MIN_WINDOW_MS && c.at <= now)
            .count();
        let any_cost = self.nodes.iter().any(|n| n.cost.is_some());
        let total_cost: f64 = self.nodes.iter().filter_map(|n| n.cost).sum();

        let mut tnum = font(theme.font_family.clone());
        tnum.features = tabular_figures();
        let mut tnum_semi = tnum.clone();
        tnum_semi.weight = FontWeight::SEMIBOLD;

        let mut alert_chips: Vec<AnyElement> = Vec::new();
        for node in &self.nodes {
            let chip_meta = match node.status {
                GraphNodeStatus::Waiting => Some((
                    format!("{} needs you", node.name),
                    look.warn_bg,
                    look.warn_fg,
                    look.warn,
                )),
                GraphNodeStatus::Error => Some((
                    format!("{} failed", node.name),
                    look.danger_bg,
                    look.danger_fg,
                    look.danger,
                )),
                _ => None,
            };
            if let Some((label, bg, fg, dot_col)) = chip_meta {
                let st_chip = state.clone();
                let fh_chip = focus_handle.clone();
                let on_sel = self.on_select.clone();
                let node_clone = node.clone();
                alert_chips.push(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("alert-{}", node.id),
                        )))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .test_support()
                        .flex_none()
                        .h(px(24.))
                        .px(px(8.))
                        .rounded_full()
                        .bg(bg)
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_chip.focus(window, cx);
                            st_chip.update(cx, |s, cx| {
                                s.selected = Some(node_clone.id.clone());
                                cx.notify();
                            });
                            if let Some(cb) = &on_sel {
                                cb(Some(&node_clone), window, cx);
                            }
                        })
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |b: Bounds<Pixels>, (), window, _| {
                                    paint_circle(b.center(), b.size.width * 0.5, dot_col, window);
                                },
                            )
                            .flex_none()
                            .size(px(6.)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(fg)
                                .whitespace_nowrap()
                                .child(label),
                        )
                        .into_any_element(),
                );
            }
        }

        let summary_row = div()
            .flex_none()
            .when(!narrow, |d| d.ml_auto())
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .font(tnum.clone())
            .text_size(px(12.5))
            .line_height(px(18.))
            .text_color(look.muted)
            .when(agent_count > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(4.))
                        .child(
                            div()
                                .font(tnum_semi.clone())
                                .text_color(look.ink)
                                .child(agent_count.to_string()),
                        )
                        .child(if agent_count == 1 { "agent" } else { "agents" }),
                )
            })
            .when(tool_count > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(4.))
                        .child(
                            div()
                                .font(tnum_semi.clone())
                                .text_color(look.ink)
                                .child(tool_count.to_string()),
                        )
                        .child(if tool_count == 1 { "tool" } else { "tools" }),
                )
            })
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(4.))
                    .child(
                        div()
                            .font(tnum_semi.clone())
                            .text_color(look.ink)
                            .child(calls_per_min.to_string()),
                    )
                    .child("calls/min"),
            )
            .when(any_cost, |d| {
                d.child(
                    div()
                        .font(tnum_semi.clone())
                        .text_color(look.ink)
                        .when(total_cost == 0.0, |s| s.opacity(0.4))
                        .child(cost_fmt(total_cost)),
                )
            });

        let title_group = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .child(icon_network(look.pulse))
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .child(self.title.clone()),
            )
            .children(alert_chips);

        let header_bar = if narrow {
            div()
                .w_full()
                .pt(px(7.))
                .px(px(12.))
                .pb(px(9.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(title_group)
                .child(summary_row)
        } else {
            div()
                .w_full()
                .pt(px(7.))
                .px(px(12.))
                .pb(px(9.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(title_group)
                .child(summary_row)
        };

        // --- Stage Canvas: Soft Radial Halo + Orthogonal Weighted Edges ---
        let mut draw_edges: Vec<EdgeDrawSpec> = Vec::with_capacity(routed_edges.len());
        for re in &routed_edges {
            let key = canonical_edge_key(re.a.as_ref(), re.b.as_ref());
            let count = edge_heat.get(&key).copied().unwrap_or(0);
            let last_at = edge_last_at.get(&key).copied();
            let idle = last_at.is_none_or(|t| now - t > IDLE_THRESHOLD_MS);
            let na = nodes_by_id.get(&re.a).copied();
            let nb = nodes_by_id.get(&re.b).copied();
            let is_ask = matches!(
                (na, nb),
                (Some(a), Some(b))
                    if (a.status == GraphNodeStatus::Waiting && b.kind == GraphNodeKind::User)
                        || (b.status == GraphNodeStatus::Waiting && a.kind == GraphNodeKind::User)
            );
            let stroke_w = edge_stroke_width(count, max_heat);
            let (base_col, base_op) = if is_ask {
                (look.warn, 0.9)
            } else if idle {
                (look.link, 0.38)
            } else {
                (look.link, 0.75)
            };

            let (col, op) = if let Some(ref fid) = focus_node_id {
                if &re.a == fid || &re.b == fid {
                    (if is_ask { look.warn } else { look.pulse }, 1.0)
                } else {
                    (base_col, 0.1)
                }
            } else {
                (base_col, base_op)
            };

            let pulse_frac = if !is_frozen && !idle && count > 0 {
                Some(pulse_phase)
            } else {
                None
            };

            draw_edges.push(EdgeDrawSpec {
                routed: re.clone(),
                stroke_w,
                color: col.opacity(op),
                pulse_frac,
            });
        }

        let halo_img = center_halo_image(look.dark);
        let halo_rx = layout.rx * layout.ix * 0.9;
        let halo_ry = layout.ry * layout.iy * 0.9;
        let halo_cx = layout.cx;
        let halo_cy = layout.cy;
        let pulse_col = look.pulse;

        let edges_canvas = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, (), window, _| {
                // Soft center radial halo
                let halo_b = Bounds::new(
                    point(
                        b.left() + px(halo_cx - halo_rx),
                        b.top() + px(halo_cy - halo_ry),
                    ),
                    size(px(halo_rx * 2.0), px(halo_ry * 2.0)),
                );
                let _ = window.paint_image(
                    halo_b,
                    halo_b,
                    Corners::all(px(0.)),
                    halo_img.clone(),
                    0,
                    false,
                );

                // Weighted orthogonal rounded edges
                for spec in &draw_edges {
                    paint_routed_edge(&spec.routed, b.origin, spec.stroke_w, spec.color, window);
                    if let Some(pf) = spec.pulse_frac {
                        for (k, op) in [(0.0f32, 1.0f32), (-0.04, 0.55), (-0.08, 0.25)] {
                            let u = (pf + k).rem_euclid(1.0);
                            let (px_x, px_y) = spec.routed.sample_point(u);
                            paint_circle(
                                point(b.left() + px(px_x), b.top() + px(px_y)),
                                px(2.6 - k.abs() * 12.0),
                                pulse_col.opacity(op),
                                window,
                            );
                        }
                    }
                }
            },
        )
        .size_full();

        // --- Squircle Nodes, Badges & Labels ---
        let mut node_els: Vec<AnyElement> = Vec::with_capacity(self.nodes.len() * 2);
        for node in &self.nodes {
            let Some(placed) = layout.nodes.get(&node.id) else {
                continue;
            };
            let d = placed.size;
            let r = d * 0.27;
            let is_selected = selected_id.as_ref() == Some(&node.id);
            let is_hovered = hovered_id.as_ref() == Some(&node.id);
            let is_dimmed = if let Some(ref fid) = focus_node_id {
                fid != &node.id && !connected.get(fid).is_some_and(|set| set.contains(&node.id))
            } else {
                false
            };

            let (bg, fg) = match node.kind {
                GraphNodeKind::User => (look.user_bg, look.user_fg),
                GraphNodeKind::Agent | GraphNodeKind::Tool => {
                    if node.brand {
                        (look.brand_bg, look.brand_fg)
                    } else {
                        (look.card, look.ink)
                    }
                }
            };

            let border_col = match node.status {
                GraphNodeStatus::Waiting => look.warn,
                GraphNodeStatus::Error => look.danger,
                GraphNodeStatus::Working => look.pulse,
                GraphNodeStatus::Idle | GraphNodeStatus::Done => {
                    if is_selected || is_hovered {
                        look.pulse
                    } else if node.kind == GraphNodeKind::User {
                        Hsla::transparent_black()
                    } else {
                        look.line
                    }
                }
            };
            let border_w = match node.status {
                GraphNodeStatus::Waiting | GraphNodeStatus::Error => px(2.0),
                _ => px(1.5),
            };

            // Soft breathing ring behind working squircle
            if node.status == GraphNodeStatus::Working && !is_dimmed {
                let pad = 4.0 + 3.0 * breathe_t;
                let ring_op = 0.22 - 0.12 * breathe_t;
                let ring_d = d + pad * 2.0;
                let ring_r = r + pad * 0.7;
                node_els.push(
                    div()
                        .absolute()
                        .left(px(placed.x - ring_d * 0.5))
                        .top(px(placed.y - ring_d * 0.5))
                        .size(px(ring_d))
                        .rounded(px(ring_r))
                        .border_2()
                        .border_color(look.pulse.opacity(ring_op))
                        .into_any_element(),
                );
            }

            let icon_px = px((d * 0.48).round());
            let inner_mark: AnyElement = if let Some(ic) = node.icon {
                node_icon_el(ic, icon_px, fg, look.dark)
            } else if node.kind == GraphNodeKind::User {
                icon_person(icon_px, fg)
            } else {
                div()
                    .text_size(px((d * 0.30).round()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(initials(node.name.as_ref()))
                    .into_any_element()
            };

            // Status badge at top: -6px, left: d - 9px (relative to squircle top-left)
            let badge_spec = match node.status {
                GraphNodeStatus::Working => Some((look.pulse, BadgeGlyph::Spinner)),
                GraphNodeStatus::Done => Some((look.ok, BadgeGlyph::Check)),
                GraphNodeStatus::Waiting => Some((look.warn, BadgeGlyph::Bang)),
                GraphNodeStatus::Error => Some((look.danger, BadgeGlyph::Cross)),
                GraphNodeStatus::Idle => None,
            };
            let badge_el = badge_spec.map(|(badge_bg, glyph)| {
                let panel_ring = look.panel;
                let white = gpui_kit::rgb(0xffffff).into();
                div()
                    .absolute()
                    .top(px(-6.))
                    .left(px(d - 9.0))
                    .size(px(16.))
                    .rounded_full()
                    .bg(badge_bg)
                    .border_2()
                    .border_color(panel_ring)
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |b: Bounds<Pixels>, (), window, _| {
                                paint_badge_glyph(glyph, b, white, spin_angle, window);
                            },
                        )
                        .size_full(),
                    )
            });

            let st_hov = state.clone();
            let st_click = state.clone();
            let fh_click = focus_handle.clone();
            let nid_hov = node.id.clone();
            let node_click = node.clone();
            let on_sel = self.on_select.clone();

            let squircle = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("node-{}", node.id),
                )))
                .role(Role::Button)
                .aria_label(node.name.clone())
                .test_support()
                .absolute()
                .left(px(placed.x - d * 0.5))
                .top(px(placed.y - d * 0.5))
                .size(px(d))
                .rounded(px(r))
                .bg(bg)
                .border(border_w)
                .border_color(border_col)
                .shadow(look.node_shadow.clone())
                .when(is_dimmed, |s| s.opacity(0.3))
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |hov, _, cx| {
                    st_hov.update(cx, |s, cx| {
                        if *hov {
                            if s.hovered.as_ref() != Some(&nid_hov) {
                                s.hovered = Some(nid_hov.clone());
                                cx.notify();
                            }
                        } else if s.hovered.as_ref() == Some(&nid_hov) {
                            s.hovered = None;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh_click.focus(window, cx);
                    let next_selected = st_click.update(cx, |s, cx| {
                        let next = if s.selected.as_ref() == Some(&node_click.id) {
                            None
                        } else {
                            Some(node_click.id.clone())
                        };
                        s.selected = next.clone();
                        cx.notify();
                        next
                    });
                    if let Some(cb) = &on_sel {
                        if next_selected.is_some() {
                            cb(Some(&node_click), window, cx);
                        } else {
                            cb(None, window, cx);
                        }
                    }
                })
                .child(inner_mark)
                .when_some(badge_el, |s, b| s.child(b))
                .into_any_element();
            node_els.push(squircle);

            // Node Label pill (above or below)
            let is_agent = node.kind == GraphNodeKind::Agent;
            let above = if is_agent {
                narrow && placed.ring == 1 && placed.y < layout.cy
            } else {
                placed.y < layout.cy - layout.ry * 0.45
            };
            let display_name = if narrow {
                node.short.as_ref().unwrap_or(&node.name).clone()
            } else {
                node.name.clone()
            };
            let sub_line: Option<(SharedString, Hsla)> = if !narrow && is_agent {
                match node.status {
                    GraphNodeStatus::Waiting => Some(("Needs you".into(), look.warn_fg)),
                    GraphNodeStatus::Error => Some(("Error".into(), look.danger_fg)),
                    _ => node.detail.clone().map(|det| (det, look.muted)),
                }
            } else {
                None
            };

            let label_w = if narrow { 92.0 } else { 132.0 };
            let label_h = if sub_line.is_some() { 32.0 } else { 18.0 };
            let gap = if is_agent { 7.0 } else { 5.0 };
            let label_top = if above {
                (placed.y - d * 0.5 - gap - label_h).max(4.0)
            } else {
                (placed.y + d * 0.5 + gap).min(stage_h - label_h - 4.0)
            };
            let label_left =
                (placed.x - label_w * 0.5).clamp(4.0, (stage_w - label_w - 4.0).max(4.0));

            let label_el = div()
                .absolute()
                .left(px(label_left))
                .top(px(label_top))
                .w(px(label_w))
                .when(is_dimmed, |s| s.opacity(0.3))
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .max_w_full()
                        .px(px(5.))
                        .py(px(1.))
                        .rounded(px(5.))
                        .bg(look.panel.opacity(0.92))
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(
                            div()
                                .max_w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(if is_agent { px(12.5) } else { px(12.) })
                                .line_height(if is_agent { px(16.) } else { px(15.) })
                                .font_weight(if is_agent {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if is_agent { look.ink } else { look.text })
                                .child(display_name),
                        )
                        .when_some(sub_line, |d, (sub_text, sub_col)| {
                            d.child(
                                div()
                                    .max_w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(sub_col)
                                    .child(sub_text),
                            )
                        }),
                )
                .into_any_element();
            node_els.push(label_el);
        }

        // --- Node Detail Inspector Dialog (.ui-agg__card) ---
        let detail_card_el = selected_id.as_ref().and_then(|sid| {
            let node = nodes_by_id.get(sid).copied()?;
            let placed = layout.nodes.get(sid)?;

            let card_w = (stage_w - 20.0).clamp(220.0, 286.0);
            let card_left = if placed.x < stage_w * 0.52 {
                (placed.x + placed.size * 0.5 + 14.0).min(stage_w - card_w - 10.0)
            } else {
                (placed.x - placed.size * 0.5 - 14.0 - card_w).max(10.0)
            }
            .clamp(10.0, (stage_w - card_w - 10.0).max(10.0));
            let card_top = (placed.y - 60.0).clamp(10.0, (stage_h - 210.0).max(10.0));

            let (status_label, status_bg, status_fg) = match node.status {
                GraphNodeStatus::Working => ("Working", look.brand_bg, look.pulse),
                GraphNodeStatus::Done => ("Done", look.ok_bg, look.ok_fg),
                GraphNodeStatus::Waiting => ("Needs you", look.warn_bg, look.warn_fg),
                GraphNodeStatus::Error => ("Error", look.danger_bg, look.danger_fg),
                GraphNodeStatus::Idle => ("Idle", look.chip, look.muted),
            };

            let (tile_bg, tile_fg) = match node.kind {
                GraphNodeKind::User => (look.user_bg, look.user_fg),
                _ if node.brand => (look.brand_bg, look.brand_fg),
                _ => (look.chip, look.ink),
            };
            let tile_mark: AnyElement = if let Some(ic) = node.icon {
                node_icon_el(ic, px(15.), tile_fg, look.dark)
            } else if node.kind == GraphNodeKind::User {
                icon_person(px(15.), tile_fg)
            } else {
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tile_fg)
                    .child(initials(node.name.as_ref()))
                    .into_any_element()
            };

            let activity_text = if let Some(ref d) = node.doing {
                d.to_string()
            } else {
                let peer_names: Vec<&str> = connected
                    .get(&node.id)
                    .map(|set| {
                        set.iter()
                            .filter_map(|pid| nodes_by_id.get(pid).map(|n| n.name.as_ref()))
                            .take(4)
                            .collect()
                    })
                    .unwrap_or_default();
                let prefix = if node.kind == GraphNodeKind::Agent {
                    "Works with"
                } else {
                    "Used by"
                };
                if peer_names.is_empty() {
                    format!("{prefix} no connected nodes")
                } else {
                    format!("{prefix} {}", peer_names.join(", "))
                }
            };

            let mut node_calls: Vec<&GraphCall> = self
                .calls
                .iter()
                .filter(|c| c.from == node.id || c.to == node.id)
                .collect();
            node_calls.sort_by_key(|c| std::cmp::Reverse(c.at));

            let node_cpm = node_calls
                .iter()
                .filter(|c| c.at > now - CALLS_PER_MIN_WINDOW_MS && c.at <= now)
                .count();

            let mut call_rows: Vec<AnyElement> = Vec::new();
            for call in node_calls.into_iter().take(4) {
                let outgoing = call.from == node.id;
                let peer_id = if outgoing { &call.to } else { &call.from };
                let peer = nodes_by_id.get(peer_id).copied();
                let peer_mark: AnyElement = if let Some(p) = peer {
                    if let Some(ic) = p.icon {
                        node_icon_el(ic, px(12.), look.muted, look.dark)
                    } else if p.kind == GraphNodeKind::User {
                        icon_person(px(12.), look.muted)
                    } else {
                        div()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.muted)
                            .child(initials(p.name.as_ref()))
                            .into_any_element()
                    }
                } else {
                    div().w(px(12.)).into_any_element()
                };

                let (meta_text, meta_col) = match call.status {
                    GraphCallStatus::Error => ("Failed".to_owned(), look.danger_fg),
                    GraphCallStatus::Running => ("Running".to_owned(), look.pulse),
                    GraphCallStatus::Ok => (
                        call.duration_ms
                            .map(format_call_duration)
                            .unwrap_or_else(|| "ok".to_owned()),
                        look.muted,
                    ),
                };

                call_rows.push(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("call-row-{}", call.id),
                        )))
                        .role(Role::ListItem)
                        .test_support()
                        .w_full()
                        .h(px(26.))
                        .px(px(6.))
                        .rounded(px(6.))
                        .bg(look.chip)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .text_color(if outgoing { look.pulse } else { look.muted })
                                .child(if outgoing { "→" } else { "←" }),
                        )
                        .child(peer_mark)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.))
                                .text_color(look.ink)
                                .child(call.label.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font(tnum.clone())
                                .text_size(px(11.))
                                .text_color(meta_col)
                                .whitespace_nowrap()
                                .child(meta_text),
                        )
                        .into_any_element(),
                );
            }

            let st_close = state.clone();
            let on_sel_close = self.on_select.clone();
            let hover_chip = look.chip;

            Some(
                div()
                    .id(ElementId::from((self.id.clone(), "detail-card")))
                    .role(Role::Dialog)
                    .aria_label(format!("{} details", node.name))
                    .test_support()
                    .absolute()
                    .left(px(card_left))
                    .top(px(card_top))
                    .w(px(card_w))
                    .p(px(12.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .shadow(look.pop_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(28.))
                                    .rounded(px(8.))
                                    .bg(tile_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(tile_mark),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(17.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(look.ink)
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(node.name.clone()),
                                    )
                                    .when_some(node.detail.clone(), |d, det| {
                                        d.child(
                                            div()
                                                .text_size(px(11.5))
                                                .line_height(px(15.))
                                                .text_color(look.muted)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .child(det),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .h(px(20.))
                                    .px(px(7.))
                                    .rounded_full()
                                    .bg(status_bg)
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(status_fg)
                                    .whitespace_nowrap()
                                    .child(status_label),
                            )
                            .child(
                                div()
                                    .id(ElementId::from((self.id.clone(), "detail-close")))
                                    .role(Role::Button)
                                    .aria_label("Close details")
                                    .test_support()
                                    .flex_none()
                                    .size(px(24.))
                                    .rounded(px(6.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(move |s| s.bg(hover_chip))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, window, cx| {
                                        st_close.update(cx, |s, cx| {
                                            s.selected = None;
                                            cx.notify();
                                        });
                                        if let Some(cb) = &on_sel_close {
                                            cb(None, window, cx);
                                        }
                                    })
                                    .child(icon_close(look.muted)),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(if node.doing.is_some() {
                                look.ink
                            } else {
                                look.muted
                            })
                            .child(activity_text),
                    )
                    .when(!call_rows.is_empty(), |d| {
                        d.child(
                            div()
                                .id(ElementId::from((self.id.clone(), "detail-calls")))
                                .role(Role::List)
                                .aria_label("Recent calls")
                                .test_support()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .children(call_rows),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .pt(px(6.))
                            .border_t_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .justify_between()
                            .font(tnum.clone())
                            .text_size(px(11.5))
                            .text_color(look.muted)
                            .child(node.cost.map(cost_fmt).unwrap_or_else(|| "—".to_owned()))
                            .child(if node_cpm == 1 {
                                "1 call / min".to_owned()
                            } else {
                                format!("{node_cpm} calls / min")
                            }),
                    )
                    .into_any_element(),
            )
        });

        // --- Stage panel (.ui-agg__panel) ---
        let st_dismiss = state.clone();
        let on_sel_dismiss = self.on_select.clone();
        let stage = div()
            .id(ElementId::from((self.id.clone(), "stage")))
            .relative()
            .w_full()
            .h(px(stage_h))
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let had_selected = st_dismiss.update(cx, |s, cx| {
                    if s.selected.is_some() {
                        s.selected = None;
                        cx.notify();
                        true
                    } else {
                        false
                    }
                });
                if had_selected && let Some(cb) = &on_sel_dismiss {
                    cb(None, window, cx);
                }
            })
            .child(div().absolute().inset_0().child(edges_canvas))
            .children(node_els)
            .when_some(detail_card_el, |d, card| d.child(card));

        // --- Footer Legend (.ui-agg__legend) ---
        let p_col = look.pulse;
        let l_col = look.link;
        let w_col = look.warn;
        let legend = div()
            .w_full()
            .px(px(12.))
            .pb(px(12.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(16.))
            .gap_y(px(4.))
            .text_size(px(11.5))
            .line_height(px(16.))
            .text_color(look.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |b: Bounds<Pixels>, (), window, _| {
                                let cy = b.center().y;
                                paint_circle(
                                    point(b.left() + px(2.), cy),
                                    px(1.5),
                                    p_col.opacity(0.35),
                                    window,
                                );
                                paint_circle(
                                    point(b.left() + px(6.5), cy),
                                    px(2.0),
                                    p_col.opacity(0.65),
                                    window,
                                );
                                paint_circle(point(b.left() + px(12.), cy), px(2.5), p_col, window);
                            },
                        )
                        .flex_none()
                        .w(px(15.))
                        .h(px(10.)),
                    )
                    .child("Call"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(7.))
                            .rounded_full()
                            .border(px(1.5))
                            .border_color(p_col),
                    )
                    .child("Answer"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(14.))
                            .h(px(3.5))
                            .rounded_full()
                            .bg(l_col),
                    )
                    .child("Busier link"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |b: Bounds<Pixels>, (), window, _| {
                                paint_circle(b.center(), b.size.width * 0.5, w_col, window);
                            },
                        )
                        .flex_none()
                        .size(px(7.)),
                    )
                    .child("Needs you"),
            );

        let panel = div()
            .w_full()
            .rounded(look.panel_radius)
            .bg(look.panel)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(stage)
            .child(legend);

        let st_measure = state.clone();
        let width_probe = canvas(
            move |b: Bounds<Pixels>, window, cx| {
                if b.size.width > px(0.) {
                    let prev = st_measure.read(cx).root_width.get();
                    if (prev - b.size.width).abs() > px(1.) {
                        st_measure.read(cx).root_width.set(b.size.width);
                        let st_next = st_measure.clone();
                        window.on_next_frame(move |_, cx| {
                            st_next.update(cx, |_, cx| cx.notify());
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let st_esc = state;
        let on_sel_esc = self.on_select;
        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .test_support()
            .track_focus(&focus_handle)
            .relative()
            .w_full()
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    let had = st_esc.update(cx, |s, cx| {
                        if s.selected.is_some() {
                            s.selected = None;
                            cx.notify();
                            true
                        } else {
                            false
                        }
                    });
                    if had {
                        if let Some(cb) = &on_sel_esc {
                            cb(None, window, cx);
                        }
                        cx.stop_propagation();
                    }
                }
            })
            .child(div().absolute().inset_0().child(width_probe))
            .child(header_bar)
            .child(panel);

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root
    }
}

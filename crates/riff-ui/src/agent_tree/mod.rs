//! riff-uiux `AgentTree`: multi-agent live hierarchy tree with top summary bar,
//! waiting/failed resolution popovers, responsive wide branching vs. narrow
//! stacked layout, orthogonal rounded connectors, rolled-up branch costs, and
//! collapsible subtrees.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, Element, ElementId, Entity, FocusHandle, FontWeight,
    GlobalElementId, Hsla, ImageSource, InspectorElementId, InteractiveElement as _, IntoElement,
    KeyDownEvent, LayoutId, MouseButton, ObjectFit, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, Window, canvas, deferred, div, font, img, point, px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    BESIDE_GAP, CARD_W, COL_GAP, DOT_RADIUS, INDENT, Look, POPOVER_W, RAIL_OFFSET, ROOT_ROW_GAP,
    STACK_GAP, STROKE_W, WIDE_MIN_W,
};

/// Lifecycle state of an agent in [`AgentTree`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AgentStatus {
    #[default]
    Queued,
    Running,
    Waiting,
    Done,
    Failed,
    Stopped,
}

impl AgentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Waiting => "Needs you",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Stopped => "Stopped",
        }
    }

    pub fn from_str_id(id: &str) -> Option<Self> {
        match id {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "waiting" => Some(Self::Waiting),
            "done" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            "stopped" => Some(Self::Stopped),
            _ => None,
        }
    }

    pub fn is_dim_status(self) -> bool {
        matches!(self, Self::Queued | Self::Stopped)
    }
}

/// Resolution action chosen in the waiting or failed popover dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentResolveAction {
    Approve,
    Reject,
    Retry,
    Dismiss,
}

/// Which header summary popover dialog is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentTreeDialogKind {
    Waiting,
    Failed,
}

/// Compact tool badge shown beside an agent's task text.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentToolBadge {
    pub label: SharedString,
    pub color: Option<Hsla>,
}

impl AgentToolBadge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            color: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// One agent node in [`AgentTree`].
#[derive(Clone)]
pub struct AgentNode {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub status: AgentStatus,
    pub task: Option<SharedString>,
    pub cost: Option<f64>,
    /// Start timestamp in epoch milliseconds.
    pub started: Option<i64>,
    /// End timestamp in epoch milliseconds (falls back to `now` when omitted).
    pub ended: Option<i64>,
    /// Prompt shown in the "needs you" popover when `status == Waiting`.
    pub ask: Option<SharedString>,
    /// Error message shown in the "failed" popover when `status == Failed`.
    pub error: Option<SharedString>,
    pub avatar: Option<ImageSource>,
    pub tools: Vec<AgentToolBadge>,
    pub children: Vec<AgentNode>,
}

impl AgentNode {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            status: AgentStatus::Queued,
            task: None,
            cost: None,
            started: None,
            ended: None,
            ask: None,
            error: None,
            avatar: None,
            tools: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn status(mut self, status: AgentStatus) -> Self {
        self.status = status;
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        let t = task.into();
        self.task = (!t.is_empty()).then_some(t);
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = cost.is_finite().then_some(cost.max(0.0));
        self
    }

    pub fn started(mut self, started_ms: i64) -> Self {
        self.started = Some(started_ms);
        self
    }

    pub fn ended(mut self, ended_ms: i64) -> Self {
        self.ended = Some(ended_ms);
        self
    }

    pub fn ask(mut self, ask: impl Into<SharedString>) -> Self {
        let a = ask.into();
        self.ask = (!a.is_empty()).then_some(a);
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        let e = error.into();
        self.error = (!e.is_empty()).then_some(e);
        self
    }

    pub fn avatar(mut self, avatar: impl Into<ImageSource>) -> Self {
        self.avatar = Some(avatar.into());
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = AgentToolBadge>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = AgentNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    pub fn child(mut self, child: AgentNode) -> Self {
        self.children.push(child);
        self
    }
}

/// Deterministic overrides for stories and visual tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentTreePin {
    pub open_dialog: Option<AgentTreeDialogKind>,
    pub freeze: Option<Duration>,
}

pub type AgentSelectHandler = Rc<dyn Fn(&AgentNode, &mut Window, &mut App) + 'static>;
pub type AgentCollapsedHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
pub type AgentResolveHandler =
    Rc<dyn Fn(&AgentNode, AgentResolveAction, &mut Window, &mut App) + 'static>;
pub type AgentCostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Default cost formatter matching riff-uiux's `agent-tree`:
/// `0 < c < 0.005` -> `"<$0.01"`, `< 10` -> `"$0.42"`, else `"$12"`.
pub fn format_agent_cost(cost: f64) -> String {
    if !cost.is_finite() || cost <= 0.0 {
        return "$0.00".to_owned();
    }
    if cost < 0.005 {
        return "<$0.01".to_owned();
    }
    if cost < 10.0 {
        return format!("${cost:.2}");
    }
    format!("${}", cost.round() as u64)
}

/// Formats elapsed milliseconds matching riff-uiux's `s$1`:
/// `45s`, `1m 20s`, `1h 05m`, `1d 3h`.
pub fn format_agent_elapsed(ms: i64) -> String {
    let secs = (ms.max(0) as u64) / 1000;
    if secs < 60 {
        return format!("{secs}s");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m {}s", secs % 60);
    }
    let hours = mins / 60;
    if hours < 24 {
        format!("{hours}h {:02}m", mins % 60)
    } else {
        format!("{}d {}h", hours / 24, hours % 24)
    }
}

/// Extracts up to two uppercase initials from an agent name.
pub fn agent_initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(ch) = word.chars().find(|c| c.is_alphanumeric()) {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        }
    }
    if out.is_empty() { "A".to_owned() } else { out }
}

pub(crate) fn branch_cost(node: &AgentNode) -> f64 {
    let own = node
        .cost
        .filter(|c| c.is_finite() && *c > 0.0)
        .unwrap_or(0.0);
    own + node.children.iter().map(branch_cost).sum::<f64>()
}

pub(crate) fn descendant_count(node: &AgentNode) -> usize {
    node.children.iter().map(|c| 1 + descendant_count(c)).sum()
}

pub(crate) fn visible_max_rel_depth(node: &AgentNode, collapsed: &HashSet<SharedString>) -> usize {
    if node.children.is_empty() || collapsed.contains(&node.id) {
        return 0;
    }
    1 + node
        .children
        .iter()
        .map(|c| visible_max_rel_depth(c, collapsed))
        .max()
        .unwrap_or(0)
}

pub(crate) fn sum_of_columns(root: &AgentNode, collapsed: &HashSet<SharedString>) -> f32 {
    if root.children.is_empty() || collapsed.contains(&root.id) {
        return CARD_W;
    }
    let cols_w: f32 = root
        .children
        .iter()
        .map(|child| {
            let rel = visible_max_rel_depth(child, collapsed);
            CARD_W + (rel as f32) * INDENT
        })
        .sum();
    let gaps = (root.children.len().saturating_sub(1) as f32) * COL_GAP;
    cols_w + gaps
}

pub(crate) fn is_wide_layout(
    width: f32,
    root: &AgentNode,
    beside: Option<&AgentNode>,
    collapsed: &HashSet<SharedString>,
) -> bool {
    let cols = sum_of_columns(root, collapsed);
    let top_row = if beside.is_some() {
        CARD_W * 2.0 + BESIDE_GAP
    } else {
        CARD_W
    };
    width >= WIDE_MIN_W.max(cols).max(top_row)
}

pub(crate) fn narrow_indent_step(width: f32, max_depth: usize) -> f32 {
    let denom = max_depth.max(1) as f32;
    let raw = (width - 180.0) / denom;
    raw.clamp(12.0, INDENT)
}

pub(crate) struct TreeSummary<'a> {
    pub total: usize,
    pub running: usize,
    pub waiting: Vec<&'a AgentNode>,
    pub failed: Vec<&'a AgentNode>,
    pub total_cost: f64,
}

pub(crate) fn collect_summary<'a>(
    root: &'a AgentNode,
    beside: Option<&'a AgentNode>,
) -> TreeSummary<'a> {
    fn walk<'a>(node: &'a AgentNode, out: &mut TreeSummary<'a>) {
        out.total += 1;
        match node.status {
            AgentStatus::Running => out.running += 1,
            AgentStatus::Waiting => out.waiting.push(node),
            AgentStatus::Failed => out.failed.push(node),
            _ => {}
        }
        if let Some(c) = node.cost
            && c.is_finite()
            && c > 0.0
        {
            out.total_cost += c;
        }
        for child in &node.children {
            walk(child, out);
        }
    }

    let mut summary = TreeSummary {
        total: 0,
        running: 0,
        waiting: Vec::new(),
        failed: Vec::new(),
        total_cost: 0.0,
    };
    walk(root, &mut summary);
    if let Some(b) = beside {
        walk(b, &mut summary);
    }
    summary
}

fn collect_subtree_ids(node: &AgentNode, target: &SharedString, out: &mut HashSet<SharedString>) {
    fn gather_all(node: &AgentNode, out: &mut HashSet<SharedString>) {
        out.insert(node.id.clone());
        for c in &node.children {
            gather_all(c, out);
        }
    }

    if &node.id == target {
        gather_all(node, out);
        return;
    }
    for c in &node.children {
        collect_subtree_ids(c, target, out);
    }
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

struct TreeState {
    initialized: bool,
    collapsed: Vec<SharedString>,
    selected: Option<SharedString>,
    open_dialog: Option<AgentTreeDialogKind>,
    hovered_fold: Option<SharedString>,
    hovered_card: Option<SharedString>,
    root_width: Cell<Pixels>,
    started: Instant,
    focus: FocusHandle,
}

impl TreeState {
    fn new(cx: &mut gpui_kit::Context<Self>) -> Self {
        Self {
            initialized: false,
            collapsed: Vec::new(),
            selected: None,
            open_dialog: None,
            hovered_fold: None,
            hovered_card: None,
            root_width: Cell::new(px(0.)),
            started: Instant::now(),
            focus: cx.focus_handle(),
        }
    }
}

/// Multi-agent live hierarchy tree matching riff-uiux's `AgentTree`.
#[derive(IntoElement)]
pub struct AgentTree {
    id: ElementId,
    root: AgentNode,
    beside: Option<AgentNode>,
    title: SharedString,
    now: Option<i64>,
    width: Option<Pixels>,
    selected: Option<Option<SharedString>>,
    default_selected: Option<SharedString>,
    on_select: Option<AgentSelectHandler>,
    collapsed: Option<Vec<SharedString>>,
    default_collapsed: Vec<SharedString>,
    on_collapsed_change: Option<AgentCollapsedHandler>,
    on_resolve: Option<AgentResolveHandler>,
    format_cost: AgentCostFormatter,
    pin: AgentTreePin,
}

impl AgentTree {
    pub fn new(id: impl Into<ElementId>, root: AgentNode) -> Self {
        Self {
            id: id.into(),
            root,
            beside: None,
            title: "Agents".into(),
            now: None,
            width: None,
            selected: None,
            default_selected: None,
            on_select: None,
            collapsed: None,
            default_collapsed: Vec::new(),
            on_collapsed_change: None,
            on_resolve: None,
            format_cost: Rc::new(format_agent_cost),
            pin: AgentTreePin::default(),
        }
    }

    pub fn beside(mut self, node: AgentNode) -> Self {
        self.beside = Some(node);
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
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

    pub fn selected(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.selected = Some(id.map(Into::into));
        self
    }

    pub fn default_selected(mut self, id: impl Into<SharedString>) -> Self {
        self.default_selected = Some(id.into());
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&AgentNode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn collapsed(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.collapsed = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_collapsed(
        mut self,
        ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_collapsed = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn on_collapsed_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }

    pub fn on_resolve(
        mut self,
        handler: impl Fn(&AgentNode, AgentResolveAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resolve = Some(Rc::new(handler));
        self
    }

    pub fn format_cost(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Rc::new(f);
        self
    }

    pub fn pin(mut self, pin: AgentTreePin) -> Self {
        self.pin = pin;
        self
    }
}

#[derive(Clone)]
enum ConnectorEdge {
    WideBranch {
        parent: SharedString,
        child: SharedString,
        muted: bool,
        dimmed: bool,
    },
    VerticalElbow {
        parent: SharedString,
        child: SharedString,
        muted: bool,
        dimmed: bool,
    },
    BesideDashed {
        root: SharedString,
        beside: SharedString,
    },
}

struct ConnectorHost {
    content: AnyElement,
    bounds_map: Rc<RefCell<HashMap<SharedString, Bounds<Pixels>>>>,
    edges: Vec<ConnectorEdge>,
    look: Look,
}

impl IntoElement for ConnectorHost {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for ConnectorHost {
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
        let id = self.content.request_layout(window, cx);
        (id, ())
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
        self.bounds_map.borrow_mut().clear();
        self.content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        {
            let map = self.bounds_map.borrow();
            paint_connectors(&map, &self.edges, &self.look, window);
        }
        self.content.paint(window, cx);
        {
            let map = self.bounds_map.borrow();
            paint_connector_dots(&map, &self.edges, &self.look, window);
        }
    }
}

fn push_quarter_arc(
    pb: &mut PathBuilder,
    center: Point<Pixels>,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
) {
    const STEPS: usize = 8;
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let a = start_angle + (end_angle - start_angle) * t;
        pb.line_to(point(
            center.x + px(a.cos() * radius),
            center.y + px(a.sin() * radius),
        ));
    }
}

fn paint_dashed_segment(
    p0: Point<Pixels>,
    p1: Point<Pixels>,
    stroke_w: Pixels,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut Window,
) {
    let dx = (p1.x - p0.x).as_f32();
    let dy = (p1.y - p0.y).as_f32();
    let len = dx.hypot(dy);
    if len < 1.0 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let mut pos = 0.0f32;
    while pos < len {
        let end = (pos + dash).min(len);
        let mut pb = PathBuilder::stroke(stroke_w);
        pb.move_to(point(p0.x + px(ux * pos), p0.y + px(uy * pos)));
        pb.line_to(point(p0.x + px(ux * end), p0.y + px(uy * end)));
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
        pos += dash + gap;
    }
}

fn paint_connectors(
    map: &HashMap<SharedString, Bounds<Pixels>>,
    edges: &[ConnectorEdge],
    look: &Look,
    window: &mut Window,
) {
    // Draw muted lines first so active blue lines cleanly sit on top of shared stems.
    for pass_active in [false, true] {
        for edge in edges {
            match edge {
                ConnectorEdge::BesideDashed { root, beside } => {
                    if pass_active {
                        continue;
                    }
                    if let (Some(rb), Some(bb)) = (map.get(root), map.get(beside)) {
                        let y = rb.top() + rb.size.height * 0.5;
                        paint_dashed_segment(
                            point(rb.right(), y),
                            point(bb.left(), y),
                            px(STROKE_W),
                            4.0,
                            4.0,
                            look.link_muted,
                            window,
                        );
                    }
                }
                ConnectorEdge::WideBranch {
                    parent,
                    child,
                    muted,
                    dimmed,
                } => {
                    if (*muted) == pass_active {
                        continue;
                    }
                    let (Some(pb_rect), Some(cb_rect)) = (map.get(parent), map.get(child)) else {
                        continue;
                    };
                    let mut col = if *muted { look.link_muted } else { look.link };
                    if *dimmed {
                        col = col.opacity(0.4);
                    }
                    let px_c = pb_rect.center().x;
                    let py_b = pb_rect.bottom();
                    let cx_c = cb_rect.center().x;
                    let cy_t = cb_rect.top();
                    let mid_y = py_b + (cy_t - py_b) * 0.5;
                    let dx = (cx_c - px_c).as_f32();

                    let mut path = PathBuilder::stroke(px(STROKE_W));
                    path.move_to(point(px_c, py_b));
                    if dx.abs() < 1.0 {
                        path.line_to(point(cx_c, cy_t));
                    } else {
                        let r = 10.0_f32
                            .min(dx.abs() * 0.5)
                            .min((mid_y - py_b).as_f32().max(0.0))
                            .min((cy_t - mid_y).as_f32().max(0.0));
                        let dir = dx.signum();
                        path.line_to(point(px_c, mid_y - px(r)));
                        if dir > 0.0 {
                            push_quarter_arc(
                                &mut path,
                                point(px_c + px(r), mid_y - px(r)),
                                r,
                                std::f32::consts::PI,
                                FRAC_PI_2,
                            );
                            path.line_to(point(cx_c - px(r), mid_y));
                            push_quarter_arc(
                                &mut path,
                                point(cx_c - px(r), mid_y + px(r)),
                                r,
                                -FRAC_PI_2,
                                0.0,
                            );
                        } else {
                            push_quarter_arc(
                                &mut path,
                                point(px_c - px(r), mid_y - px(r)),
                                r,
                                0.0,
                                FRAC_PI_2,
                            );
                            path.line_to(point(cx_c + px(r), mid_y));
                            push_quarter_arc(
                                &mut path,
                                point(cx_c + px(r), mid_y + px(r)),
                                r,
                                -FRAC_PI_2,
                                -std::f32::consts::PI,
                            );
                        }
                        path.line_to(point(cx_c, cy_t));
                    }
                    if let Ok(built) = path.build() {
                        window.paint_path(built, col);
                    }
                }
                ConnectorEdge::VerticalElbow {
                    parent,
                    child,
                    muted,
                    dimmed,
                } => {
                    if (*muted) == pass_active {
                        continue;
                    }
                    let (Some(pb_rect), Some(cb_rect)) = (map.get(parent), map.get(child)) else {
                        continue;
                    };
                    let mut col = if *muted { look.link_muted } else { look.link };
                    if *dimmed {
                        col = col.opacity(0.4);
                    }
                    let rail_x = (pb_rect.left() + px(RAIL_OFFSET)).min(cb_rect.left() - px(3.));
                    let start_y = pb_rect.bottom();
                    let target_x = cb_rect.left();
                    let target_y = cb_rect.top() + cb_rect.size.height * 0.5;
                    let dx = (target_x - rail_x).as_f32().max(0.0);
                    let dy = (target_y - start_y).as_f32().max(0.0);
                    let r = 10.0_f32.min(dx).min(dy);

                    let mut path = PathBuilder::stroke(px(STROKE_W));
                    path.move_to(point(rail_x, start_y));
                    path.line_to(point(rail_x, target_y - px(r)));
                    if r > 0.5 {
                        push_quarter_arc(
                            &mut path,
                            point(rail_x + px(r), target_y - px(r)),
                            r,
                            std::f32::consts::PI,
                            FRAC_PI_2,
                        );
                    }
                    path.line_to(point(target_x, target_y));
                    if let Ok(built) = path.build() {
                        window.paint_path(built, col);
                    }
                }
            }
        }
    }
}

fn paint_connector_dots(
    map: &HashMap<SharedString, Bounds<Pixels>>,
    edges: &[ConnectorEdge],
    look: &Look,
    window: &mut Window,
) {
    // Track (anchor_key -> (point, any_active, all_dimmed))
    let mut dots: HashMap<(SharedString, bool), (Point<Pixels>, bool, bool)> = HashMap::new();
    for edge in edges {
        match edge {
            ConnectorEdge::WideBranch {
                parent,
                muted,
                dimmed,
                ..
            } => {
                if let Some(pb) = map.get(parent) {
                    let pt = point(pb.center().x, pb.bottom());
                    let entry = dots
                        .entry((parent.clone(), true))
                        .or_insert((pt, false, true));
                    if !*muted {
                        entry.1 = true;
                    }
                    if !*dimmed {
                        entry.2 = false;
                    }
                }
            }
            ConnectorEdge::VerticalElbow {
                parent,
                child,
                muted,
                dimmed,
            } => {
                if let (Some(pb), Some(cb)) = (map.get(parent), map.get(child)) {
                    let rail_x = (pb.left() + px(RAIL_OFFSET)).min(cb.left() - px(3.));
                    let pt = point(rail_x, pb.bottom());
                    let entry = dots
                        .entry((parent.clone(), false))
                        .or_insert((pt, false, true));
                    if pt.x < entry.0.x {
                        entry.0.x = pt.x;
                    }
                    if !*muted {
                        entry.1 = true;
                    }
                    if !*dimmed {
                        entry.2 = false;
                    }
                }
            }
            ConnectorEdge::BesideDashed { .. } => {}
        }
    }

    for (center, active, all_dimmed) in dots.into_values() {
        let mut ring = if active { look.link } else { look.link_muted };
        if all_dimmed {
            ring = ring.opacity(0.4);
        }
        paint_circle(center, px(DOT_RADIUS + STROKE_W * 0.5), ring, window);
        paint_circle(
            center,
            px((DOT_RADIUS - STROKE_W * 0.5).max(1.2)),
            look.dot,
            window,
        );
    }
}

fn sparkle_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let cx = b.center().x.as_f32();
                    let cy = b.center().y.as_f32();
                    let rx = b.size.width.as_f32() * 0.44;
                    let ry = b.size.height.as_f32() * 0.44;
                    let inner = 0.24;
                    let pts = [
                        (0.0, -1.0),
                        (inner, -inner),
                        (1.0, 0.0),
                        (inner, inner),
                        (0.0, 1.0),
                        (-inner, inner),
                        (-1.0, 0.0),
                        (-inner, -inner),
                    ];
                    let mut pb = PathBuilder::fill();
                    for (i, &(x, y)) in pts.iter().enumerate() {
                        let p = point(px(cx + x * rx), px(cy + y * ry));
                        if i == 0 {
                            pb.move_to(p);
                        } else {
                            pb.line_to(p);
                        }
                    }
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn chevron_icon(color: Hsla, folded: bool) -> AnyElement {
    div()
        .flex_none()
        .size(px(11.))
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
                    let mut pb = PathBuilder::stroke(px(1.5));
                    if folded {
                        pb.move_to(pt(4.5, 3.0));
                        pb.line_to(pt(7.8, 6.0));
                        pb.line_to(pt(4.5, 9.0));
                    } else {
                        pb.move_to(pt(3.0, 4.5));
                        pb.line_to(pt(6.0, 7.8));
                        pb.line_to(pt(9.0, 4.5));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn status_glyph(status: AgentStatus, color: Hsla, spin_angle: f32) -> AnyElement {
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
                    let s = b.size.width.as_f32() / 12.0;
                    match status {
                        AgentStatus::Queued => {
                            let c = b.center();
                            let r = 3.8 * s;
                            let mut pb = PathBuilder::stroke(px(1.3 * s));
                            for i in 0..=16 {
                                let a = (i as f32 / 16.0) * TAU;
                                let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                                if i == 0 {
                                    pb.move_to(p);
                                } else {
                                    pb.line_to(p);
                                }
                            }
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        AgentStatus::Running => {
                            let c = b.center();
                            let r = 4.0 * s;
                            let mut track = PathBuilder::stroke(px(1.4 * s));
                            for i in 0..=16 {
                                let a = (i as f32 / 16.0) * TAU;
                                let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                                if i == 0 {
                                    track.move_to(p);
                                } else {
                                    track.line_to(p);
                                }
                            }
                            if let Ok(p) = track.build() {
                                window.paint_path(p, color.opacity(0.24));
                            }
                            let mut arc = PathBuilder::stroke(px(1.5 * s));
                            let start = spin_angle - FRAC_PI_2;
                            let sweep = TAU * 0.34;
                            for i in 0..=12 {
                                let a = start + sweep * (i as f32 / 12.0);
                                let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                                if i == 0 {
                                    arc.move_to(p);
                                } else {
                                    arc.line_to(p);
                                }
                            }
                            if let Ok(p) = arc.build() {
                                window.paint_path(p, color);
                            }
                        }
                        AgentStatus::Waiting => {
                            let c = b.center();
                            let r = 4.2 * s;
                            let mut ring = PathBuilder::stroke(px(1.3 * s));
                            for i in 0..=16 {
                                let a = (i as f32 / 16.0) * TAU;
                                let p = point(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                                if i == 0 {
                                    ring.move_to(p);
                                } else {
                                    ring.line_to(p);
                                }
                            }
                            if let Ok(p) = ring.build() {
                                window.paint_path(p, color);
                            }
                            let mut hands = PathBuilder::stroke(px(1.3 * s));
                            hands.move_to(pt(6.0, 3.6));
                            hands.line_to(pt(6.0, 6.2));
                            hands.line_to(pt(7.8, 7.2));
                            if let Ok(p) = hands.build() {
                                window.paint_path(p, color);
                            }
                        }
                        AgentStatus::Done => {
                            let mut pb = PathBuilder::stroke(px(1.6 * s));
                            pb.move_to(pt(2.5, 6.3));
                            pb.line_to(pt(5.0, 8.8));
                            pb.line_to(pt(9.6, 3.6));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        AgentStatus::Failed => {
                            let mut tri = PathBuilder::stroke(px(1.3 * s));
                            tri.move_to(pt(6.0, 2.0));
                            tri.line_to(pt(10.3, 9.6));
                            tri.line_to(pt(1.7, 9.6));
                            tri.close();
                            if let Ok(p) = tri.build() {
                                window.paint_path(p, color);
                            }
                            let mut stem = PathBuilder::stroke(px(1.3 * s));
                            stem.move_to(pt(6.0, 4.7));
                            stem.line_to(pt(6.0, 7.0));
                            if let Ok(p) = stem.build() {
                                window.paint_path(p, color);
                            }
                            paint_circle(pt(6.0, 8.4), px(0.75 * s), color, window);
                        }
                        AgentStatus::Stopped => {
                            let mut sq = PathBuilder::fill();
                            sq.move_to(pt(3.4, 3.4));
                            sq.line_to(pt(8.6, 3.4));
                            sq.line_to(pt(8.6, 8.6));
                            sq.line_to(pt(3.4, 8.6));
                            sq.close();
                            if let Ok(p) = sq.build() {
                                window.paint_path(p, color);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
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

struct RenderCtx {
    root_id: ElementId,
    state: Entity<TreeState>,
    look: Look,
    tnum_font: gpui_kit::Font,
    now_ms: i64,
    spin_angle: f32,
    collapsed_list: Rc<Vec<SharedString>>,
    collapsed_set: Rc<HashSet<SharedString>>,
    selected: Option<SharedString>,
    selected_subtree: HashSet<SharedString>,
    root_node_id: SharedString,
    hovered_fold: Option<SharedString>,
    hovered_card: Option<SharedString>,
    controlled_collapsed: bool,
    controlled_selected: bool,
    on_select: Option<AgentSelectHandler>,
    on_collapsed_change: Option<AgentCollapsedHandler>,
    format_cost: AgentCostFormatter,
    bounds_map: Rc<RefCell<HashMap<SharedString, Bounds<Pixels>>>>,
}

impl RenderCtx {
    fn status_colors(&self, status: AgentStatus) -> (Hsla, Hsla) {
        match status {
            AgentStatus::Queued | AgentStatus::Stopped => (self.look.chip, self.look.muted),
            AgentStatus::Running => (self.look.brand_bg, self.look.brand_fg),
            AgentStatus::Waiting => (self.look.warn_bg, self.look.warn_fg),
            AgentStatus::Done => (self.look.ok_bg, self.look.ok_fg),
            AgentStatus::Failed => (self.look.danger_bg, self.look.danger_fg),
        }
    }

    fn is_dimmed(&self, id: &SharedString) -> bool {
        if let Some(sel) = &self.selected
            && sel != &self.root_node_id
        {
            return !self.selected_subtree.contains(id);
        }
        false
    }

    fn render_card(&self, node: &AgentNode, width: Pixels) -> AnyElement {
        let is_selected = self.selected.as_ref() == Some(&node.id);
        let dimmed = self.is_dimmed(&node.id);
        let opacity = if dimmed {
            0.4
        } else if node.status.is_dim_status() {
            0.6
        } else {
            1.0
        };

        let (pill_bg, pill_fg) = self.status_colors(node.status);
        let status_pill = div()
            .flex_none()
            .h(px(20.))
            .px(px(6.))
            .rounded_full()
            .bg(pill_bg)
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(14.))
            .text_color(pill_fg)
            .whitespace_nowrap()
            .child(status_glyph(node.status, pill_fg, self.spin_angle))
            .child(node.status.label());

        let avatar: AnyElement = if let Some(src) = &node.avatar {
            img(src.clone())
                .flex_none()
                .size(px(24.))
                .rounded(px(8.))
                .object_fit(ObjectFit::Cover)
                .into_any_element()
        } else {
            div()
                .flex_none()
                .size(px(24.))
                .rounded(px(8.))
                .bg(self.look.chip)
                .border_1()
                .border_color(self.look.line)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(self.look.text)
                .child(agent_initials(&node.name))
                .into_any_element()
        };

        let name_col = div()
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
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(16.))
                    .text_color(self.look.ink)
                    .child(node.name.clone()),
            )
            .when_some(node.model.clone(), |d, model| {
                d.child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(11.5))
                        .line_height(px(14.))
                        .text_color(self.look.muted)
                        .child(model),
                )
            });

        let top_row = div()
            .w_full()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(avatar)
            .child(name_col)
            .child(status_pill);

        // Optional tool badges row (overlapping 17x17, -5px overlap, max 3 + `+{n-3}` if >4)
        let tools_el = (!node.tools.is_empty()).then(|| {
            let total = node.tools.len();
            let show_count = if total > 4 { 3 } else { total };
            let overflow = total.saturating_sub(show_count);
            let mut strip = div().flex_none().flex().items_center().pt(px(1.));
            for (idx, tool) in node.tools.iter().take(show_count).enumerate() {
                let badge_col = tool.color.unwrap_or(self.look.text);
                let init = agent_initials(&tool.label)
                    .chars()
                    .next()
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "T".to_owned());
                strip = strip.child(
                    div()
                        .flex_none()
                        .size(px(17.))
                        .rounded(px(5.))
                        .bg(self.look.card)
                        .border_1()
                        .border_color(self.look.line)
                        .when(idx > 0, |d| d.ml(px(-5.)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(badge_col)
                        .child(init),
                );
            }
            if overflow > 0 {
                strip = strip.child(
                    div()
                        .flex_none()
                        .h(px(17.))
                        .px(px(4.))
                        .rounded(px(5.))
                        .bg(self.look.chip)
                        .border_1()
                        .border_color(self.look.line)
                        .ml(px(-4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(self.tnum_font.clone())
                        .text_size(px(9.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(self.look.muted)
                        .child(format!("+{overflow}")),
                );
            }
            strip
        });

        let task_row = (node.task.is_some() || tools_el.is_some()).then(|| {
            div()
                .w_full()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(6.))
                .when_some(node.task.clone(), |d, task| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .max_h(px(34.))
                            .overflow_hidden()
                            .text_size(px(12.5))
                            .line_height(px(17.))
                            .text_color(self.look.text)
                            .child(task),
                    )
                })
                .when_some(tools_el, |d, t| d.child(t))
        });

        let is_card_hovered = self.hovered_card.as_ref() == Some(&node.id);
        let inner_card = div()
            .w_full()
            .pt(px(9.))
            .px(px(10.))
            .pb(px(10.))
            .rounded(px(12.))
            .bg(self.look.card)
            .shadow(self.look.card_shadow.clone())
            .when(is_selected, |d| d.border_1().border_color(self.look.accent))
            .when(!is_selected && is_card_hovered, |d| {
                d.border_1().border_color(self.look.line)
            })
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(top_row)
            .when_some(task_row, |d, row| d.child(row));

        // Footer meta strip
        let rolled_cost = branch_cost(node);
        let cost_text =
            (rolled_cost > 0.0 || node.cost.is_some()).then(|| (self.format_cost)(rolled_cost));
        let dur_text = node.started.map(|start| {
            let end = node.ended.unwrap_or(self.now_ms);
            format_agent_elapsed(end.saturating_sub(start))
        });

        let mut meta_left = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .font(self.tnum_font.clone())
            .text_size(px(11.5))
            .line_height(px(16.))
            .overflow_hidden()
            .whitespace_nowrap();

        if let Some(c) = cost_text {
            meta_left = meta_left.child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(self.look.text)
                    .child(c),
            );
        }
        if let Some(d_str) = dur_text {
            if rolled_cost > 0.0 || node.cost.is_some() {
                meta_left = meta_left.child(div().text_color(self.look.faint).child("·"));
            }
            meta_left = meta_left.child(div().text_color(self.look.muted).child(d_str));
        }

        let has_children = !node.children.is_empty();
        let is_folded = has_children && self.collapsed_set.contains(&node.id);
        let fold_btn = has_children.then(|| {
            let fold_label = if is_folded {
                format!("+{}", descendant_count(node))
            } else {
                format!("{}", node.children.len())
            };
            let is_hov = self.hovered_fold.as_ref() == Some(&node.id);
            let st_h = self.state.clone();
            let st_c = self.state.clone();
            let nid_h = node.id.clone();
            let nid_c = node.id.clone();
            let col_list = self.collapsed_list.clone();
            let col_set = self.collapsed_set.clone();
            let ctrl_col = self.controlled_collapsed;
            let on_col = self.on_collapsed_change.clone();

            let aria = if is_folded {
                format!("Expand {}", node.name)
            } else {
                format!("Collapse {}", node.name)
            };

            div()
                .id(ElementId::from((
                    self.root_id.clone(),
                    format!("fold-{}", node.id),
                )))
                .role(Role::Button)
                .aria_label(aria)
                .test_support()
                .flex_none()
                .h(px(22.))
                .px(px(6.))
                .rounded(px(7.))
                .bg(if is_hov {
                    self.look.fold_hover
                } else {
                    Hsla::transparent_black()
                })
                .flex()
                .items_center()
                .gap(px(3.))
                .font(self.tnum_font.clone())
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(self.look.muted)
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |hovered, _, cx| {
                    st_h.update(cx, |s, cx| {
                        let next = if *hovered {
                            Some(nid_h.clone())
                        } else if s.hovered_fold.as_ref() == Some(&nid_h) {
                            None
                        } else {
                            s.hovered_fold.clone()
                        };
                        if s.hovered_fold != next {
                            s.hovered_fold = next;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let mut next = (*col_list).clone();
                    if col_set.contains(&nid_c) {
                        next.retain(|x| x != &nid_c);
                    } else {
                        next.push(nid_c.clone());
                    }
                    if !ctrl_col {
                        let inner = next.clone();
                        st_c.update(cx, |s, cx| {
                            s.collapsed = inner;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_col {
                        cb(&next, window, cx);
                    }
                })
                .child(fold_label)
                .child(chevron_icon(self.look.muted, is_folded))
        });

        let footer = div()
            .w_full()
            .min_h(px(30.))
            .pl(px(8.))
            .pr(px(4.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .child(meta_left)
            .when_some(fold_btn, |d, b| d.child(b));

        let bmap = self.bounds_map.clone();
        let probe_id = node.id.clone();
        let bounds_probe = canvas(
            move |bounds: Bounds<Pixels>, _, _| {
                bmap.borrow_mut().insert(probe_id.clone(), bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let st_h = self.state.clone();
        let st_c = self.state.clone();
        let nid_h = node.id.clone();
        let nid_c = node.id.clone();
        let node_click = node.clone();
        let ctrl_sel = self.controlled_selected;
        let on_sel = self.on_select.clone();

        div()
            .id(ElementId::from((
                self.root_id.clone(),
                format!("node-{}", node.id),
            )))
            .role(Role::Button)
            .aria_label(node.name.clone())
            .test_support()
            .relative()
            .flex_none()
            .w(width)
            .p(px(4.))
            .rounded(px(16.))
            .bg(self.look.tray)
            .opacity(opacity)
            .cursor(CursorStyle::PointingHand)
            .on_hover(move |hovered, _, cx| {
                st_h.update(cx, |s, cx| {
                    let next = if *hovered {
                        Some(nid_h.clone())
                    } else if s.hovered_card.as_ref() == Some(&nid_h) {
                        None
                    } else {
                        s.hovered_card.clone()
                    };
                    if s.hovered_card != next {
                        s.hovered_card = next;
                        cx.notify();
                    }
                });
            })
            .on_click(move |_, window, cx| {
                if !ctrl_sel {
                    st_c.update(cx, |s, cx| {
                        s.selected = if s.selected.as_ref() == Some(&nid_c) {
                            None
                        } else {
                            Some(nid_c.clone())
                        };
                        cx.notify();
                    });
                }
                if let Some(cb) = &on_sel {
                    cb(&node_click, window, cx);
                }
            })
            .flex()
            .flex_col()
            .child(bounds_probe)
            .child(inner_card)
            .child(footer)
            .into_any_element()
    }

    fn render_vertical_subtree(
        &self,
        node: &AgentNode,
        card_width: Pixels,
        indent_step: f32,
        fixed_card_w: bool,
        edges: &mut Vec<ConnectorEdge>,
    ) -> AnyElement {
        let mut col = div()
            .flex()
            .flex_col()
            .gap(px(STACK_GAP))
            .child(self.render_card(node, card_width));

        if !node.children.is_empty() && !self.collapsed_set.contains(&node.id) {
            let mut children_wrap = div()
                .pl(px(indent_step))
                .flex()
                .flex_col()
                .gap(px(STACK_GAP));
            let next_w = if fixed_card_w {
                card_width
            } else {
                (card_width - px(indent_step)).max(px(160.))
            };
            for child in &node.children {
                edges.push(ConnectorEdge::VerticalElbow {
                    parent: node.id.clone(),
                    child: child.id.clone(),
                    muted: child.status.is_dim_status(),
                    dimmed: self.is_dimmed(&child.id),
                });
                children_wrap = children_wrap.child(self.render_vertical_subtree(
                    child,
                    next_w,
                    indent_step,
                    fixed_card_w,
                    edges,
                ));
            }
            col = col.child(children_wrap);
        }

        col.into_any_element()
    }
}

fn render_dialog_popover(
    root_id: &ElementId,
    kind: AgentTreeDialogKind,
    items: &[&AgentNode],
    state: &Entity<TreeState>,
    look: &Look,
    on_resolve: &Option<AgentResolveHandler>,
) -> AnyElement {
    let title = match kind {
        AgentTreeDialogKind::Waiting => format!("{} waiting on you", items.len()),
        AgentTreeDialogKind::Failed => format!("{} failed", items.len()),
    };
    let st_close = state.clone();

    let mut list = div()
        .id(ElementId::from((root_id.clone(), "dlg-list")))
        .max_h(px(300.))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(8.));

    for agent in items {
        let detail = match kind {
            AgentTreeDialogKind::Waiting => agent
                .ask
                .clone()
                .or_else(|| agent.task.clone())
                .unwrap_or_else(|| "Waiting for approval".into()),
            AgentTreeDialogKind::Failed => agent
                .error
                .clone()
                .or_else(|| agent.task.clone())
                .unwrap_or_else(|| "Agent run failed".into()),
        };

        let (sec_lbl, sec_act, pri_lbl, pri_act) = match kind {
            AgentTreeDialogKind::Waiting => (
                "Reject",
                AgentResolveAction::Reject,
                "Approve",
                AgentResolveAction::Approve,
            ),
            AgentTreeDialogKind::Failed => (
                "Dismiss",
                AgentResolveAction::Dismiss,
                "Retry",
                AgentResolveAction::Retry,
            ),
        };

        let st_sec = state.clone();
        let st_pri = state.clone();
        let ag_sec = (*agent).clone();
        let ag_pri = (*agent).clone();
        let cb_sec = on_resolve.clone();
        let cb_pri = on_resolve.clone();

        let item = div()
            .flex_none()
            .w_full()
            .p(px(10.))
            .rounded(px(10.))
            .bg(look.tray)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(agent.name.clone()),
                    )
                    .when_some(agent.model.clone(), |d, m| {
                        d.child(div().text_size(px(11.5)).text_color(look.muted).child(m))
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .text_color(look.text)
                    .child(detail),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .pt(px(2.))
                    .child(
                        div()
                            .id(ElementId::from((
                                root_id.clone(),
                                format!("dlg-sec-{}", agent.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("{sec_lbl} {}", agent.name))
                            .test_support()
                            .h(px(26.))
                            .px(px(10.))
                            .rounded(px(7.))
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                st_sec.update(cx, |s, cx| {
                                    s.open_dialog = None;
                                    cx.notify();
                                });
                                if let Some(cb) = &cb_sec {
                                    cb(&ag_sec, sec_act, window, cx);
                                }
                            })
                            .child(sec_lbl),
                    )
                    .child(
                        div()
                            .id(ElementId::from((
                                root_id.clone(),
                                format!("dlg-pri-{}", agent.id),
                            )))
                            .role(Role::Button)
                            .aria_label(format!("{pri_lbl} {}", agent.name))
                            .test_support()
                            .h(px(26.))
                            .px(px(10.))
                            .rounded(px(7.))
                            .bg(look.primary_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.primary_fg)
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                st_pri.update(cx, |s, cx| {
                                    s.open_dialog = None;
                                    cx.notify();
                                });
                                if let Some(cb) = &cb_pri {
                                    cb(&ag_pri, pri_act, window, cx);
                                }
                            })
                            .child(pri_lbl),
                    ),
            );
        list = list.child(item);
    }

    div()
        .id(ElementId::from((root_id.clone(), "dialog")))
        .role(Role::Dialog)
        .aria_label(title.clone())
        .test_support()
        .w(POPOVER_W)
        .p(px(12.))
        .rounded(px(14.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .shadow(look.popover_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(10.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(title),
                )
                .child(
                    div()
                        .id(ElementId::from((root_id.clone(), "dlg-close")))
                        .role(Role::Button)
                        .aria_label("Close dialog")
                        .test_support()
                        .size(px(22.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            st_close.update(cx, |s, cx| {
                                s.open_dialog = None;
                                cx.notify();
                            });
                        })
                        .child(close_icon(look.muted)),
                ),
        )
        .child(list)
        .into_any_element()
}

impl RenderOnce for AgentTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                TreeState::new(cx)
            });

        state.update(cx, |s, _| {
            if !s.initialized {
                s.initialized = true;
                s.collapsed = self.default_collapsed.clone();
                s.selected = self.default_selected.clone();
            }
        });

        let controlled_collapsed = self.collapsed.is_some();
        let controlled_selected = self.selected.is_some();

        let (
            collapsed_list,
            selected,
            open_dialog_state,
            hovered_fold,
            hovered_card,
            measured_w,
            started,
            focus,
        ) = {
            let s = state.read(cx);
            let col = self
                .collapsed
                .clone()
                .unwrap_or_else(|| s.collapsed.clone());
            let sel = self.selected.clone().unwrap_or_else(|| s.selected.clone());
            (
                col,
                sel,
                s.open_dialog,
                s.hovered_fold.clone(),
                s.hovered_card.clone(),
                s.root_width.get().as_f32(),
                s.started,
                s.focus.clone(),
            )
        };

        let open_dialog = self.pin.open_dialog.or(open_dialog_state);
        let collapsed_set: HashSet<SharedString> = collapsed_list.iter().cloned().collect();
        let summary = collect_summary(&self.root, self.beside.as_ref());

        let spin_angle = if let Some(at) = self.pin.freeze {
            let period = 0.85_f64;
            ((at.as_secs_f64() % period) / period) as f32 * TAU
        } else if summary.running > 0 && !reduce_motion {
            window.request_animation_frame();
            let period = 0.85_f64;
            ((started.elapsed().as_secs_f64() % period) / period) as f32 * TAU
        } else {
            0.0
        };

        let mut selected_subtree = HashSet::new();
        if let Some(ref sel) = selected
            && sel != &self.root.id
        {
            collect_subtree_ids(&self.root, sel, &mut selected_subtree);
            if let Some(ref beside) = self.beside {
                collect_subtree_ids(beside, sel, &mut selected_subtree);
            }
        }

        let effective_w = self
            .width
            .map(f32::from)
            .or_else(|| (measured_w > 1.0).then_some(measured_w))
            .unwrap_or(760.0);
        let wide = is_wide_layout(
            effective_w,
            &self.root,
            self.beside.as_ref(),
            &collapsed_set,
        );
        let now_ms = self.now.unwrap_or_else(now_epoch_ms);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Top summary bar
        let agents_count_lbl = if summary.total == 1 {
            "1 agent".to_owned()
        } else {
            format!("{} agents", summary.total)
        };

        let waiting_pill = (!summary.waiting.is_empty()).then(|| {
            let is_open = open_dialog == Some(AgentTreeDialogKind::Waiting);
            let st_btn = state.clone();
            let label = format!("{} needs you", summary.waiting.len());
            let popover = is_open.then(|| {
                let pop = render_dialog_popover(
                    &self.id,
                    AgentTreeDialogKind::Waiting,
                    &summary.waiting,
                    &state,
                    &look,
                    &self.on_resolve,
                );
                deferred(div().absolute().top_full().mt(px(6.)).left_0().child(pop))
                    .with_priority(10)
            });

            div()
                .relative()
                .flex_none()
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "bar-waiting")))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .test_support()
                        .h(px(22.))
                        .px(px(8.))
                        .rounded_full()
                        .bg(look.warn_bg)
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.warn_fg)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            st_btn.update(cx, |s, cx| {
                                s.open_dialog =
                                    if s.open_dialog == Some(AgentTreeDialogKind::Waiting) {
                                        None
                                    } else {
                                        Some(AgentTreeDialogKind::Waiting)
                                    };
                                cx.notify();
                            });
                        })
                        .child(label)
                        .child(chevron_icon(look.warn_fg, false)),
                )
                .when_some(popover, |d, p| d.child(p))
        });

        let failed_pill = (!summary.failed.is_empty()).then(|| {
            let is_open = open_dialog == Some(AgentTreeDialogKind::Failed);
            let st_btn = state.clone();
            let label = format!("{} failed", summary.failed.len());
            let popover = is_open.then(|| {
                let pop = render_dialog_popover(
                    &self.id,
                    AgentTreeDialogKind::Failed,
                    &summary.failed,
                    &state,
                    &look,
                    &self.on_resolve,
                );
                deferred(div().absolute().top_full().mt(px(6.)).left_0().child(pop))
                    .with_priority(10)
            });

            div()
                .relative()
                .flex_none()
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "bar-failed")))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .test_support()
                        .h(px(22.))
                        .px(px(8.))
                        .rounded_full()
                        .bg(look.danger_bg)
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.danger_fg)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            st_btn.update(cx, |s, cx| {
                                s.open_dialog =
                                    if s.open_dialog == Some(AgentTreeDialogKind::Failed) {
                                        None
                                    } else {
                                        Some(AgentTreeDialogKind::Failed)
                                    };
                                cx.notify();
                            });
                        })
                        .child(label)
                        .child(chevron_icon(look.danger_fg, false)),
                )
                .when_some(popover, |d, p| d.child(p))
        });

        let total_cost_lbl = (self.format_cost)(summary.total_cost);
        let sep = || {
            div()
                .flex_none()
                .text_size(px(12.5))
                .text_color(look.faint)
                .child("·")
        };

        let bar = div()
            .w_full()
            .pb(px(14.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(sparkle_icon(look.accent))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(20.))
                            .text_color(look.ink)
                            .child(self.title),
                    ),
            )
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .text_color(look.muted)
                            .child(agents_count_lbl),
                    )
                    .when(summary.running > 0, |d| {
                        d.child(sep()).child(
                            div()
                                .font(tnum_font.clone())
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.brand_fg)
                                .child(format!("{} running", summary.running)),
                        )
                    })
                    .when_some(waiting_pill, |d, p| d.child(sep()).child(p))
                    .when_some(failed_pill, |d, p| d.child(sep()).child(p))
                    .child(sep())
                    .child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(total_cost_lbl),
                    ),
            );

        // Tree canvas
        let bounds_map: Rc<RefCell<HashMap<SharedString, Bounds<Pixels>>>> =
            Rc::new(RefCell::new(HashMap::new()));
        let rctx = RenderCtx {
            root_id: self.id.clone(),
            state: state.clone(),
            look: look.clone(),
            tnum_font: tnum_font.clone(),
            now_ms,
            spin_angle,
            collapsed_list: Rc::new(collapsed_list),
            collapsed_set: Rc::new(collapsed_set.clone()),
            selected,
            selected_subtree,
            root_node_id: self.root.id.clone(),
            hovered_fold,
            hovered_card,
            controlled_collapsed,
            controlled_selected,
            on_select: self.on_select,
            on_collapsed_change: self.on_collapsed_change,
            format_cost: self.format_cost,
            bounds_map: bounds_map.clone(),
        };

        let mut edges = Vec::new();
        let tree_body: AnyElement = if wide {
            let top_row: AnyElement = if let Some(ref beside) = self.beside {
                edges.push(ConnectorEdge::BesideDashed {
                    root: self.root.id.clone(),
                    beside: beside.id.clone(),
                });
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(BESIDE_GAP))
                    .child(rctx.render_card(&self.root, px(CARD_W)))
                    .child(rctx.render_card(beside, px(CARD_W)))
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(rctx.render_card(&self.root, px(CARD_W)))
                    .into_any_element()
            };

            let mut wide_wrap = div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .child(top_row);
            if !self.root.children.is_empty() && !collapsed_set.contains(&self.root.id) {
                let mut cols_row = div()
                    .mt(px(ROOT_ROW_GAP))
                    .flex()
                    .items_start()
                    .justify_center()
                    .gap(px(COL_GAP));
                for child in &self.root.children {
                    edges.push(ConnectorEdge::WideBranch {
                        parent: self.root.id.clone(),
                        child: child.id.clone(),
                        muted: child.status.is_dim_status(),
                        dimmed: rctx.is_dimmed(&child.id),
                    });
                    cols_row = cols_row.child(rctx.render_vertical_subtree(
                        child,
                        px(CARD_W),
                        INDENT,
                        true,
                        &mut edges,
                    ));
                }
                wide_wrap = wide_wrap.child(cols_row);
            }
            wide_wrap.into_any_element()
        } else {
            let max_depth = visible_max_rel_depth(&self.root, &collapsed_set);
            let step = narrow_indent_step(effective_w, max_depth);
            let mut stacked = div().w_full().flex().flex_col().gap(px(STACK_GAP)).child(
                rctx.render_vertical_subtree(&self.root, px(effective_w), step, false, &mut edges),
            );
            if let Some(ref beside) = self.beside {
                stacked = stacked.child(rctx.render_card(beside, px(effective_w)));
            }
            stacked.into_any_element()
        };

        let tree_canvas = ConnectorHost {
            content: tree_body,
            bounds_map,
            edges,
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

        let st_bg_click = state.clone();
        let st_key = state.clone();

        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label("Agent tree")
            .track_focus(&focus)
            .relative()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                st_bg_click.update(cx, |s, cx| {
                    if s.open_dialog.is_some() {
                        s.open_dialog = None;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    st_key.update(cx, |s, cx| {
                        if s.open_dialog.is_some() {
                            s.open_dialog = None;
                            cx.notify();
                        }
                    });
                }
            })
            .child(width_probe)
            .child(bar)
            .child(tree_canvas)
    }
}

//! riff-uiux `AgentFleet`: parallel agents side by side — each card summarizes
//! its sub-agents, clicking opens its tree to the right (wide) or underneath
//! (narrow) while dimming siblings, with curved connectors, joint dots, live
//! cost/elapsed totals, and sub-agent task/resolution popovers.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, CursorStyle, ElementId, Entity, FocusHandle,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, Pixels, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, TextRun, Window, canvas,
    deferred, div, font, point, prelude::FluentBuilder as _, px, relative, size, svg,
};

use crate::paint::tabular_figures;
use crate::theme::RiffTheme;
use style::{
    ANCHOR_Y, CARD_W, ConnectorEdge, ConnectorJoint, ConnectorKind, GAP, INDENT, Look, MAIN_GAP,
    MAIN_W, SHIMMER_PERIOD_MS, SPINNER_PERIOD_MS, SUB_GAP, format_step_took, initials,
    paint_connector_edges, paint_connector_joints, paint_progress_ring, paint_sparkle,
    paint_status_glyph, wide_threshold,
};
pub use style::{format_cost, format_elapsed};

fn shared_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Execution status of an agent or step in [`AgentFleet`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FleetStatus {
    #[default]
    Queued,
    Running,
    Waiting,
    Done,
    Failed,
    Stopped,
}

impl FleetStatus {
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

    pub fn is_muted_node(self) -> bool {
        matches!(self, Self::Queued | Self::Stopped)
    }

    pub fn is_settled(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Stopped)
    }
}

/// Action taken from a waiting or failed sub-agent popover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FleetResolveAction {
    Approve,
    Reject,
    Retry,
    Dismiss,
}

/// Icon rendered inside an agent avatar, tool tile, or step row.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FleetIcon {
    /// SVG asset path (e.g. `"icons/search.svg"`).
    Svg(SharedString),
    /// Short monogram / glyph fallback.
    Text(SharedString),
}

impl<T: gpui_kit::assets::IconNamed> From<T> for FleetIcon {
    fn from(icon: T) -> Self {
        Self::Svg(icon.path())
    }
}

impl FleetIcon {
    pub fn path(path: impl Into<SharedString>) -> Self {
        Self::Svg(path.into())
    }

    pub fn lucide(name: &str) -> Self {
        Self::Svg(format!("icons/{name}.svg").into())
    }

    pub fn text(label: impl Into<SharedString>) -> Self {
        Self::Text(label.into())
    }
}

/// One task step shown in a sub-agent's popover well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FleetStep {
    pub title: SharedString,
    pub status: FleetStatus,
    pub tool: Option<FleetIcon>,
    /// Elapsed milliseconds for completed steps.
    pub took: Option<u64>,
}

impl FleetStep {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            status: FleetStatus::Done,
            tool: None,
            took: None,
        }
    }

    pub fn status(mut self, status: FleetStatus) -> Self {
        self.status = status;
        self
    }

    pub fn tool(mut self, tool: impl Into<FleetIcon>) -> Self {
        self.tool = Some(tool.into());
        self
    }

    pub fn took(mut self, ms: u64) -> Self {
        self.took = Some(ms);
        self
    }
}

/// One top-level agent or nested sub-agent in [`AgentFleet`].
#[derive(Clone, Debug, PartialEq)]
pub struct FleetAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub task: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<FleetIcon>,
    pub tools: Vec<FleetIcon>,
    pub status: FleetStatus,
    pub steps: Vec<FleetStep>,
    /// Agent's own USD spend (main cards show recursive subtree sum).
    pub cost: Option<f64>,
    /// Epoch ms when started.
    pub started: Option<i64>,
    /// Epoch ms when ended.
    pub ended: Option<i64>,
    /// Prompt text for `FleetStatus::Waiting`.
    pub ask: Option<SharedString>,
    /// Error detail for `FleetStatus::Failed`.
    pub error: Option<SharedString>,
    pub children: Vec<FleetAgent>,
}

impl FleetAgent {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        task: impl Into<SharedString>,
        status: FleetStatus,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            task: task.into(),
            model: None,
            avatar: None,
            tools: Vec::new(),
            status,
            steps: Vec::new(),
            cost: None,
            started: None,
            ended: None,
            ask: None,
            error: None,
            children: Vec::new(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn avatar(mut self, avatar: impl Into<FleetIcon>) -> Self {
        self.avatar = Some(avatar.into());
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = FleetIcon>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = FleetStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        if cost.is_finite() {
            self.cost = Some(cost);
        }
        self
    }

    pub fn started(mut self, epoch_ms: i64) -> Self {
        self.started = Some(epoch_ms);
        self
    }

    pub fn ended(mut self, epoch_ms: i64) -> Self {
        self.ended = Some(epoch_ms);
        self
    }

    pub fn ask(mut self, ask: impl Into<SharedString>) -> Self {
        self.ask = Some(ask.into());
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = FleetAgent>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// Recursive cost sum of an agent and all its descendants.
pub fn subtree_cost(agent: &FleetAgent) -> f64 {
    let own = agent.cost.filter(|c| c.is_finite()).unwrap_or(0.0);
    own + agent.children.iter().map(subtree_cost).sum::<f64>()
}

fn subtree_has_cost(agent: &FleetAgent) -> bool {
    agent.cost.is_some() || agent.children.iter().any(subtree_has_cost)
}

fn agent_elapsed_ms(agent: &FleetAgent, now_ms: i64) -> Option<i64> {
    let started = agent.started?;
    let end = agent.ended.unwrap_or(
        if matches!(agent.status, FleetStatus::Running | FleetStatus::Waiting) {
            now_ms
        } else {
            started
        },
    );
    Some((end - started).max(0))
}

#[derive(Clone, Copy, Debug, Default)]
struct DescendantStats {
    total: usize,
    running: usize,
    waiting: usize,
    failed: usize,
    settled: usize,
}

fn collect_descendants(agent: &FleetAgent, out: &mut DescendantStats) {
    for child in &agent.children {
        out.total += 1;
        match child.status {
            FleetStatus::Running => out.running += 1,
            FleetStatus::Waiting => out.waiting += 1,
            FleetStatus::Failed => {
                out.failed += 1;
                out.settled += 1;
            }
            FleetStatus::Done | FleetStatus::Stopped => out.settled += 1,
            FleetStatus::Queued => {}
        }
        collect_descendants(child, out);
    }
}

fn subtree_max_depth(children: &[FleetAgent]) -> usize {
    if children.is_empty() {
        return 0;
    }
    1 + children
        .iter()
        .map(|c| subtree_max_depth(&c.children))
        .max()
        .unwrap_or(0)
}

fn max_fleet_depth(agents: &[FleetAgent]) -> usize {
    agents
        .iter()
        .map(|a| subtree_max_depth(&a.children))
        .max()
        .unwrap_or(1)
        .max(1)
}

fn has_any_running(agents: &[FleetAgent]) -> bool {
    agents.iter().any(|a| {
        a.status == FleetStatus::Running
            || a.steps.iter().any(|s| s.status == FleetStatus::Running)
            || has_any_running(&a.children)
    })
}

pub(crate) fn find_ancestor_path(agents: &[FleetAgent], target: &str) -> Option<Vec<SharedString>> {
    for agent in agents {
        if agent.id.as_ref() == target {
            return Some(vec![agent.id.clone()]);
        }
        if let Some(mut sub) = find_ancestor_path(&agent.children, target) {
            sub.insert(0, agent.id.clone());
            return Some(sub);
        }
    }
    None
}

fn sub_agent_say(stats: DescendantStats) -> String {
    if stats.total == 0 {
        return "No sub-agents".to_owned();
    }
    if stats.waiting > 0 {
        return format!("{} needs you", stats.waiting);
    }
    if stats.failed > 0 {
        return format!("{} failed", stats.failed);
    }
    if stats.running > 0 {
        return format!("{}/{} running", stats.running, stats.total);
    }
    if stats.settled == stats.total {
        if stats.total == 1 {
            return "Done".to_owned();
        }
        return format!("All {} done", stats.total);
    }
    if stats.total == 1 {
        "1 sub-agent".to_owned()
    } else {
        format!("{} sub-agents", stats.total)
    }
}

pub type OpenChangeHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;
pub type SelectHandler = Rc<dyn Fn(&FleetAgent, &mut Window, &mut App) + 'static>;
pub type ResolveHandler =
    Rc<dyn Fn(&FleetAgent, FleetResolveAction, &mut Window, &mut App) + 'static>;
pub type CostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct AgentFleetPin {
    /// Freeze spinner & shimmer animations at this elapsed duration.
    pub freeze: Option<Duration>,
    /// Force a sub-agent's popover open by matching its `id` or `name`.
    pub open_popover: Option<SharedString>,
    /// Force a main card into hovered opacity state.
    pub hovered_id: Option<SharedString>,
}

struct FleetState {
    open: Option<SharedString>,
    open_popover: Option<SharedString>,
    hovered_main: Option<SharedString>,
    measured_width: Cell<Pixels>,
    branch_offset_y: Cell<Pixels>,
    focus_handle: FocusHandle,
}

impl FleetState {
    fn new(default_open: Option<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            open: default_open,
            open_popover: None,
            hovered_main: None,
            measured_width: Cell::new(px(0.)),
            branch_offset_y: Cell::new(px(0.)),
            focus_handle: cx.focus_handle().tab_stop(false),
        }
    }
}

#[derive(Default)]
struct LayoutMeasure {
    body_top: Option<Pixels>,
    list_h: Option<Pixels>,
    branch_h: Option<Pixels>,
    cards: HashMap<SharedString, Bounds<Pixels>>,
}

/// Multi-agent fleet overview with expandable sub-agent tree, connectors, and
/// interactive task/approval popovers.
#[derive(IntoElement)]
pub struct AgentFleet {
    id: ElementId,
    agents: Vec<FleetAgent>,
    open: Option<Option<SharedString>>,
    default_open: Option<Option<SharedString>>,
    on_open_change: Option<OpenChangeHandler>,
    on_select: Option<SelectHandler>,
    on_resolve: Option<ResolveHandler>,
    format_cost: CostFormatter,
    title: SharedString,
    highlight: Option<SharedString>,
    now_ms: Option<i64>,
    width: Option<Pixels>,
    pin: Option<AgentFleetPin>,
}

impl AgentFleet {
    pub fn new(id: impl Into<ElementId>, agents: impl IntoIterator<Item = FleetAgent>) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            open: None,
            default_open: None,
            on_open_change: None,
            on_select: None,
            on_resolve: None,
            format_cost: Rc::new(format_cost),
            title: "Agents".into(),
            highlight: None,
            now_ms: None,
            width: None,
            pin: None,
        }
    }

    /// Controlled open main agent id (`None` folds all agents).
    pub fn open(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.open = Some(id.map(Into::into));
        self
    }

    /// Initial open main agent id when uncontrolled (defaults to the first agent).
    pub fn default_open(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.default_open = Some(id.map(Into::into));
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&FleetAgent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn on_resolve(
        mut self,
        handler: impl Fn(&FleetAgent, FleetResolveAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resolve = Some(Rc::new(handler));
        self
    }

    pub fn format_cost(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Rc::new(formatter);
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn highlight(mut self, id: impl Into<SharedString>) -> Self {
        self.highlight = Some(id.into());
        self
    }

    /// Fixed current timestamp in epoch ms (deterministic elapsed times).
    pub fn now(mut self, epoch_ms: i64) -> Self {
        self.now_ms = Some(epoch_ms);
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentFleetPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn render_icon(icon: &FleetIcon, size_px: Pixels, color: Hsla) -> AnyElement {
    match icon {
        FleetIcon::Svg(path) => svg()
            .path(path.clone())
            .size(size_px)
            .text_color(color)
            .into_any_element(),
        FleetIcon::Text(t) => div()
            .text_size(size_px * 0.72)
            .line_height(size_px)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(t.clone())
            .into_any_element(),
    }
}

fn render_tool_tile(icon: &FleetIcon, overlap: bool, look: &Look) -> AnyElement {
    div()
        .flex_none()
        .size(px(17.))
        .rounded(px(5.))
        .bg(look.card)
        .shadow(look.avatar_shadow.clone())
        .when(overlap, |d| d.ml(px(-5.)))
        .flex()
        .items_center()
        .justify_center()
        .child(render_icon(icon, px(10.), look.ink))
        .into_any_element()
}

fn render_tools_strip(tools: &[FleetIcon], look: &Look) -> Option<AnyElement> {
    if tools.is_empty() {
        return None;
    }
    let mut strip = div().flex_none().flex().items_center();
    if tools.len() > 4 {
        for (idx, icon) in tools.iter().take(3).enumerate() {
            strip = strip.child(render_tool_tile(icon, idx > 0, look));
        }
        strip = strip.child(
            div()
                .flex_none()
                .size(px(17.))
                .rounded(px(5.))
                .bg(look.chip)
                .shadow(look.avatar_shadow.clone())
                .ml(px(-5.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(9.))
                .line_height(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.muted)
                .child(format!("+{}", tools.len() - 3)),
        );
    } else {
        for (idx, icon) in tools.iter().enumerate() {
            strip = strip.child(render_tool_tile(icon, idx > 0, look));
        }
    }
    Some(strip.into_any_element())
}

#[allow(clippy::too_many_arguments)]
fn shimmer_text_el(
    text: SharedString,
    font_family: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    base_color: Hsla,
    shine_color: Hsla,
    shimmer_phase: Option<f32>,
    tabular: bool,
) -> AnyElement {
    let mut f = font(font_family);
    f.weight = weight;
    if tabular {
        f.features = tabular_figures();
    }
    let text_paint = text.clone();
    let f_paint = f.clone();

    div()
        .relative()
        .font(f)
        .text_size(font_size)
        .line_height(line_height)
        .font_weight(weight)
        .text_color(base_color)
        .whitespace_nowrap()
        .child(text)
        .when_some(shimmer_phase, |d, phase| {
            d.child(
                div().absolute().inset_0().child(
                    canvas(
                        move |_, window, _| {
                            let make = |alpha: f32| {
                                let c = Hsla {
                                    a: shine_color.a * alpha,
                                    ..shine_color
                                };
                                window.text_system().shape_line(
                                    text_paint.clone(),
                                    font_size,
                                    &[TextRun {
                                        len: text_paint.len(),
                                        font: f_paint.clone(),
                                        color: c,
                                        ..Default::default()
                                    }],
                                    None,
                                )
                            };
                            (make(0.35), make(0.75), make(1.0))
                        },
                        move |bounds: Bounds<Pixels>,
                              (soft, mid, core): (ShapedLine, ShapedLine, ShapedLine),
                              window: &mut Window,
                              cx| {
                            let w = bounds.size.width.as_f32().max(1.0);
                            let center = -0.4 * w + 1.8 * w * phase;
                            for (line, half) in
                                [(&soft, 0.30 * w), (&mid, 0.17 * w), (&core, 0.08 * w)]
                            {
                                let clip = Bounds::new(
                                    point(bounds.origin.x + px(center - half), bounds.origin.y),
                                    size(px(half * 2.0), bounds.size.height),
                                );
                                window.with_content_mask(
                                    Some(ContentMask { bounds: clip }),
                                    |window| {
                                        let _ = line.paint(
                                            bounds.origin,
                                            line_height,
                                            gpui_kit::TextAlign::Left,
                                            None,
                                            window,
                                            cx,
                                        );
                                    },
                                );
                            }
                        },
                    )
                    .size_full(),
                ),
            )
        })
        .into_any_element()
}

fn render_status_pill(status: FleetStatus, spin_angle: f32, look: &Look) -> AnyElement {
    let (bg, fg) = look.status_colors(status);
    div()
        .flex_none()
        .h(px(20.))
        .pl(px(5.))
        .pr(px(7.))
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .gap(px(3.))
        .child(
            div().flex_none().size(px(12.)).child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, cx| {
                        paint_status_glyph(status, bounds, fg, spin_angle, window, cx);
                    },
                )
                .size_full(),
            ),
        )
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .whitespace_nowrap()
                .child(status.label()),
        )
        .into_any_element()
}

fn render_card_inner(agent: &FleetAgent, spin_angle: f32, look: &Look) -> AnyElement {
    let avatar_inner: AnyElement = match &agent.avatar {
        Some(icon) => render_icon(icon, px(14.), look.ink),
        None => div()
            .text_size(px(10.))
            .line_height(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(look.ink)
            .child(initials(&agent.name))
            .into_any_element(),
    };

    let avatar = div()
        .flex_none()
        .size(px(24.))
        .rounded(px(8.))
        .bg(look.card)
        .shadow(look.avatar_shadow.clone())
        .flex()
        .items_center()
        .justify_center()
        .child(avatar_inner);

    let who = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.))
                .line_height(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.ink)
                .child(agent.name.clone()),
        )
        .when_some(agent.model.clone(), |d, model| {
            d.child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.5))
                    .line_height(px(15.))
                    .text_color(look.muted)
                    .child(model),
            )
        });

    let top_row = div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(avatar)
        .child(who)
        .child(render_status_pill(agent.status, spin_angle, look));

    let tools = render_tools_strip(&agent.tools, look);
    let task_row = div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .when_some(tools, |d, strip| d.child(strip))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.5))
                .line_height(px(17.))
                .text_color(look.text)
                .child(agent.task.clone()),
        );

    div()
        .w_full()
        .pt(px(9.))
        .px(px(10.))
        .pb(px(10.))
        .rounded(px(12.))
        .bg(look.card)
        .shadow(look.edge_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(top_row)
        .child(task_row)
        .into_any_element()
}

fn render_cost_elapsed(
    cost_str: Option<String>,
    elapsed_str: Option<String>,
    tnum_font: &gpui_kit::Font,
    look: &Look,
) -> AnyElement {
    let mut row = div()
        .flex_none()
        .flex()
        .items_center()
        .font(tnum_font.clone())
        .text_size(px(12.))
        .line_height(px(16.))
        .whitespace_nowrap();
    if let Some(cost) = &cost_str {
        row = row.child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.ink)
                .child(cost.clone()),
        );
    }
    if let Some(el) = &elapsed_str {
        let prefix = if cost_str.is_some() { " · " } else { "" };
        row = row.child(
            div()
                .font_weight(FontWeight::NORMAL)
                .text_color(look.muted)
                .child(format!("{prefix}{el}")),
        );
    }
    row.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_sub_popover(
    root_id: &ElementId,
    agent: &FleetAgent,
    state: &Entity<FleetState>,
    on_resolve: &Option<ResolveHandler>,
    font_family: &SharedString,
    tnum_font: &gpui_kit::Font,
    shimmer_phase: Option<f32>,
    look: &Look,
) -> AnyElement {
    let show_resolve =
        on_resolve.is_some() && matches!(agent.status, FleetStatus::Waiting | FleetStatus::Failed);
    let is_waiting = agent.status == FleetStatus::Waiting;

    let mut content = div()
        .id(ElementId::from((
            root_id.clone(),
            format!("pop-{}", agent.id),
        )))
        .role(Role::Dialog)
        .aria_label(SharedString::from(format!("{} details", agent.name)))
        .test_support()
        .w(px(320.))
        .p(px(6.))
        .rounded(px(16.))
        .bg(look.card)
        .shadow(look.pop_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(4.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    if show_resolve {
        let label = if is_waiting {
            "Needs your answer"
        } else {
            "Failed"
        };
        let label_color = if is_waiting {
            look.warn_fg
        } else {
            look.danger_fg
        };
        let copy = if is_waiting {
            agent
                .ask
                .clone()
                .unwrap_or_else(|| "Confirm before continuing.".into())
        } else {
            agent
                .error
                .clone()
                .unwrap_or_else(|| "The agent ran into an error.".into())
        };
        let (sec_label, sec_act, pri_label, pri_act) = if is_waiting {
            (
                "Reject",
                FleetResolveAction::Reject,
                "Approve",
                FleetResolveAction::Approve,
            )
        } else {
            (
                "Dismiss",
                FleetResolveAction::Dismiss,
                "Retry",
                FleetResolveAction::Retry,
            )
        };

        let make_btn =
            |suffix: &str, btn_label: &'static str, action: FleetResolveAction, primary: bool| {
                let st_c = state.clone();
                let cb = on_resolve.clone();
                let ag = agent.clone();
                div()
                    .id(ElementId::from((
                        root_id.clone(),
                        format!("res-{}-{suffix}", agent.id),
                    )))
                    .role(Role::Button)
                    .aria_label(btn_label)
                    .test_support()
                    .h(px(26.))
                    .px(px(11.))
                    .rounded_full()
                    .bg(if primary { look.ink } else { look.chip })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if primary { look.card } else { look.ink })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_c.update(cx, |s, cx| {
                            s.open_popover = None;
                            cx.notify();
                        });
                        if let Some(handler) = &cb {
                            handler(&ag, action, window, cx);
                        }
                    })
                    .child(btn_label)
            };

        content = content.child(
            div()
                .pt(px(6.))
                .px(px(8.))
                .pb(px(10.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(label_color)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.text)
                        .child(copy),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(6.))
                        .child(make_btn("sec", sec_label, sec_act, false))
                        .child(make_btn("pri", pri_label, pri_act, true)),
                ),
        );
    }

    if !agent.steps.is_empty() {
        let done_count = agent
            .steps
            .iter()
            .filter(|s| s.status == FleetStatus::Done)
            .count();

        let header = div()
            .px(px(8.))
            .py(px(4.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child("Tasks"),
            )
            .child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(format!("{done_count}/{} done", agent.steps.len())),
            );

        let mut well = div()
            .id(ElementId::from((
                root_id.clone(),
                format!("well-{}", agent.id),
            )))
            .w_full()
            .max_h(px(260.))
            .overflow_y_scroll()
            .rounded(px(12.))
            .bg(look.well)
            .p(px(3.))
            .flex()
            .flex_col()
            .gap(px(1.));

        for step in &agent.steps {
            let right_el: AnyElement = match step.status {
                FleetStatus::Running => shimmer_text_el(
                    "Running".into(),
                    font_family.clone(),
                    px(11.5),
                    px(16.),
                    FontWeight::MEDIUM,
                    look.text,
                    look.shine,
                    shimmer_phase,
                    false,
                ),
                FleetStatus::Stopped => div()
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child("Skipped")
                    .into_any_element(),
                FleetStatus::Waiting => div()
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.warn_fg)
                    .child("Needs you")
                    .into_any_element(),
                FleetStatus::Failed => div()
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.danger_fg)
                    .child("Failed")
                    .into_any_element(),
                FleetStatus::Queued => div()
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child("Queued")
                    .into_any_element(),
                FleetStatus::Done => div()
                    .font(tnum_font.clone())
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(
                        step.took
                            .map(format_step_took)
                            .unwrap_or_else(|| "Done".to_owned()),
                    )
                    .into_any_element(),
            };

            let row = div()
                .flex_none()
                .w_full()
                .min_h(px(30.))
                .px(px(7.))
                .rounded(px(9.))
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
                        .gap(px(7.))
                        .when_some(step.tool.as_ref(), |d, ic| {
                            d.child(render_tool_tile(ic, false, look))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.5))
                                .line_height(px(17.))
                                .text_color(if step.status == FleetStatus::Stopped {
                                    look.muted
                                } else {
                                    look.ink
                                })
                                .child(step.title.clone()),
                        ),
                )
                .child(div().flex_none().child(right_el));

            well = well.child(row);
        }

        content = content.child(header).child(well);
    }

    let st_out = state.clone();
    deferred(
        div()
            .absolute()
            .top(relative(1.0))
            .left_0()
            .mt(px(6.))
            .on_mouse_down_out(move |_, _, cx| {
                st_out.update(cx, |s, cx| {
                    if s.open_popover.is_some() {
                        s.open_popover = None;
                        cx.notify();
                    }
                });
            })
            .child(content),
    )
    .with_priority(3)
    .into_any_element()
}

struct SubTreeContext<'a> {
    root_id: &'a ElementId,
    state: &'a Entity<FleetState>,
    measure: &'a Rc<RefCell<LayoutMeasure>>,
    on_select: &'a Option<SelectHandler>,
    on_resolve: &'a Option<ResolveHandler>,
    format_cost: &'a CostFormatter,
    font_family: &'a SharedString,
    tnum_font: &'a gpui_kit::Font,
    now_ms: i64,
    spin_angle: f32,
    shimmer_phase: Option<f32>,
    wide: bool,
    open_popover: Option<&'a SharedString>,
    highlight_path: Option<&'a HashSet<SharedString>>,
    look: &'a Look,
}

fn render_sub_node(agent: &FleetAgent, ctx: &SubTreeContext<'_>) -> AnyElement {
    let has_resolve = ctx.on_resolve.is_some();
    let needs_action =
        has_resolve && matches!(agent.status, FleetStatus::Waiting | FleetStatus::Failed);
    let can_open_pop = !agent.steps.is_empty() || needs_action;
    let is_pop_open = can_open_pop
        && ctx
            .open_popover
            .is_some_and(|p| p == &agent.id || p == &agent.name);
    let is_faded = ctx
        .highlight_path
        .is_some_and(|set| !set.contains(&agent.id));
    let is_muted = agent.status.is_muted_node();

    let cost_str = agent.cost.map(|c| (ctx.format_cost)(c));
    let elapsed_str = agent_elapsed_ms(agent, ctx.now_ms).map(format_elapsed);

    let meta_right: Option<AnyElement> = if needs_action {
        let lbl = if agent.status == FleetStatus::Waiting {
            "Answer"
        } else {
            "Resolve"
        };
        let st_r = ctx.state.clone();
        let aid = agent.id.clone();
        let ag_sel = agent.clone();
        let on_sel = ctx.on_select.clone();
        Some(
            div()
                .id(ElementId::from((
                    ctx.root_id.clone(),
                    format!("rev-{}", agent.id),
                )))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{lbl} {}", agent.name)))
                .test_support()
                .flex_none()
                .h(px(22.))
                .px(px(9.))
                .rounded_full()
                .bg(ctx.look.card)
                .shadow(ctx.look.edge_shadow.clone())
                .flex()
                .items_center()
                .justify_center()
                .cursor(CursorStyle::PointingHand)
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ctx.look.ink)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    st_r.update(cx, |s, cx| {
                        s.open_popover = if s.open_popover.as_ref() == Some(&aid) {
                            None
                        } else {
                            Some(aid.clone())
                        };
                        cx.notify();
                    });
                    if let Some(cb) = &on_sel {
                        cb(&ag_sel, window, cx);
                    }
                })
                .child(lbl)
                .into_any_element(),
        )
    } else if !agent.steps.is_empty() {
        let n = agent.steps.len();
        let text = if n == 1 {
            "1 task".to_owned()
        } else {
            format!("{n} tasks")
        };
        Some(
            div()
                .flex_none()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(ctx.look.muted)
                .whitespace_nowrap()
                .child(text)
                .into_any_element(),
        )
    } else {
        None
    };

    let meta_row = div()
        .w_full()
        .min_h(px(30.))
        .pl(px(8.))
        .pr(px(4.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(render_cost_elapsed(
            cost_str,
            elapsed_str,
            ctx.tnum_font,
            ctx.look,
        ))
        .when_some(meta_right, |d, el| d.child(el));

    let body_content = div()
        .w_full()
        .flex()
        .flex_col()
        .when(is_muted, |d| d.opacity(0.6))
        .child(render_card_inner(agent, ctx.spin_angle, ctx.look))
        .child(meta_row);

    let measure_c = ctx.measure.clone();
    let aid_m = agent.id.clone();

    let st_c = ctx.state.clone();
    let aid_c = agent.id.clone();
    let ag_c = agent.clone();
    let on_sel_c = ctx.on_select.clone();

    let mut sub_card = div()
        .id(ElementId::from((
            ctx.root_id.clone(),
            format!("sub-{}", agent.id),
        )))
        .role(if can_open_pop {
            Role::Button
        } else {
            Role::ListItem
        })
        .aria_label(agent.name.clone())
        .test_support()
        .relative()
        .when(ctx.wide, |d| d.w(px(CARD_W)))
        .when(!ctx.wide, |d| d.w_full())
        .p(px(4.))
        .rounded(px(16.))
        .bg(ctx.look.tray)
        .when(is_faded, |d| d.opacity(ctx.look.dim))
        .when(can_open_pop, |d| d.cursor(CursorStyle::PointingHand))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            if can_open_pop {
                st_c.update(cx, |s, cx| {
                    s.open_popover = if s.open_popover.as_ref() == Some(&aid_c) {
                        None
                    } else {
                        Some(aid_c.clone())
                    };
                    cx.notify();
                });
            }
            if let Some(cb) = &on_sel_c {
                cb(&ag_c, window, cx);
            }
        })
        .child(body_content)
        .child(
            canvas(
                move |bounds: Bounds<Pixels>, _, _| {
                    measure_c.borrow_mut().cards.insert(aid_m.clone(), bounds);
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        );

    if is_pop_open {
        sub_card = sub_card.child(render_sub_popover(
            ctx.root_id,
            agent,
            ctx.state,
            ctx.on_resolve,
            ctx.font_family,
            ctx.tnum_font,
            ctx.shimmer_phase,
            ctx.look,
        ));
    }

    if agent.children.is_empty() {
        return sub_card.into_any_element();
    }

    let mut nested = div()
        .w_full()
        .pl(px(INDENT))
        .flex()
        .flex_col()
        .gap(px(SUB_GAP));
    for child in &agent.children {
        nested = nested.child(render_sub_node(child, ctx));
    }

    div()
        .flex()
        .flex_col()
        .gap(px(SUB_GAP))
        .child(sub_card)
        .child(nested)
        .into_any_element()
}

fn collect_tree_connectors(
    parent: &FleetAgent,
    is_wide_root: bool,
    cards: &HashMap<SharedString, Bounds<Pixels>>,
    highlight_path: Option<&HashSet<SharedString>>,
    edges: &mut Vec<ConnectorEdge>,
    joints: &mut Vec<ConnectorJoint>,
) {
    if parent.children.is_empty() {
        return;
    }
    let Some(&pb) = cards.get(&parent.id) else {
        return;
    };
    let anchor = if is_wide_root {
        point(pb.right(), pb.center().y)
    } else {
        point(pb.left() + px(ANCHOR_Y), pb.bottom())
    };
    let kind = if is_wide_root {
        ConnectorKind::WideRoot
    } else {
        ConnectorKind::TreeElbow
    };

    let mut any_active = false;
    let mut any_unfade = false;
    for child in &parent.children {
        let Some(&cb) = cards.get(&child.id) else {
            continue;
        };
        let muted = child.status.is_muted_node();
        let faded = highlight_path.is_some_and(|set| !set.contains(&child.id));
        if !muted {
            any_active = true;
        }
        if !faded {
            any_unfade = true;
        }
        edges.push(ConnectorEdge {
            kind,
            from: anchor,
            to: point(cb.left(), cb.top() + px(ANCHOR_Y)),
            muted,
            faded,
        });
        collect_tree_connectors(child, false, cards, highlight_path, edges, joints);
    }

    let parent_faded = highlight_path.is_some_and(|set| !set.contains(&parent.id));
    joints.push(ConnectorJoint {
        at: anchor,
        muted: !any_active,
        faded: parent_faded || !any_unfade,
    });
}

impl RenderOnce for AgentFleet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);

        let initial_open = match self.default_open.clone() {
            Some(opt) => opt,
            None => self.agents.first().map(|a| a.id.clone()),
        };

        let state: Entity<FleetState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                FleetState::new(initial_open, cx)
            });

        let (inner_open, inner_pop, hovered_main, measured_w, branch_offset_y, focus_handle) = {
            let s = state.read(cx);
            (
                s.open.clone(),
                s.open_popover.clone(),
                s.hovered_main.clone(),
                s.measured_width.get(),
                s.branch_offset_y.get(),
                s.focus_handle.clone(),
            )
        };

        let highlight_path: Option<Vec<SharedString>> = self
            .highlight
            .as_deref()
            .and_then(|target| find_ancestor_path(&self.agents, target));
        let highlight_set: Option<HashSet<SharedString>> = highlight_path
            .as_ref()
            .map(|path| path.iter().cloned().collect());

        let active_open: Option<SharedString> = if let Some(path) = &highlight_path {
            path.first().cloned()
        } else if let Some(controlled) = &self.open {
            controlled.clone()
        } else {
            inner_open
        };

        let open_popover: Option<SharedString> = pin
            .as_ref()
            .and_then(|p| p.open_popover.clone())
            .or(inner_pop);
        let effective_hover_main: Option<SharedString> = pin
            .as_ref()
            .and_then(|p| p.hovered_id.clone())
            .or(hovered_main);

        let now_ms = self.now_ms.unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0)
        });

        let any_running = has_any_running(&self.agents);
        let elapsed_anim_ms = if reduce_motion {
            0.0
        } else if let Some(at) = frozen {
            at.as_secs_f32() * 1000.0
        } else {
            if any_running {
                window.request_animation_frame();
            }
            shared_epoch().elapsed().as_secs_f32() * 1000.0
        };

        let spin_angle = ((elapsed_anim_ms % SPINNER_PERIOD_MS) / SPINNER_PERIOD_MS) * TAU;
        let shimmer_phase =
            (!reduce_motion).then_some((elapsed_anim_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS);

        let depth = max_fleet_depth(&self.agents);
        let threshold = wide_threshold(depth);
        let eff_width = self
            .width
            .map(|w| w.as_f32())
            .filter(|w| *w > 1.0)
            .or_else(|| {
                let mw = measured_w.as_f32();
                (mw > 1.0).then_some(mw)
            })
            .unwrap_or(threshold);
        let wide = eff_width >= threshold;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Fleet-wide stats for header bar
        let mut total_subs = 0usize;
        let mut total_running = 0usize;
        let mut total_waiting = 0usize;
        let mut total_cost = 0.0f64;
        let mut any_cost = false;
        for agent in &self.agents {
            let mut ds = DescendantStats::default();
            collect_descendants(agent, &mut ds);
            total_subs += ds.total;
            total_running += ds.running + usize::from(agent.status == FleetStatus::Running);
            total_waiting += ds.waiting + usize::from(agent.status == FleetStatus::Waiting);
            if subtree_has_cost(agent) {
                any_cost = true;
                total_cost += subtree_cost(agent);
            }
        }

        let main_count = self.agents.len();
        let count_phrase = if main_count == 0 {
            None
        } else if total_subs > 0 {
            Some(format!(
                "{main_count} {} / {total_subs} {}",
                if main_count == 1 { "agent" } else { "agents" },
                if total_subs == 1 {
                    "sub-agent"
                } else {
                    "sub-agents"
                },
            ))
        } else {
            Some(format!(
                "{main_count} {}",
                if main_count == 1 { "agent" } else { "agents" },
            ))
        };

        let accent = look.accent;
        let header = div()
            .mx(px(4.))
            .mb(px(18.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div().size(px(14.)).child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, (), window, _| {
                                            paint_sparkle(bounds, accent, window);
                                        },
                                    )
                                    .size_full(),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(self.title.clone()),
                    ),
            )
            .when(!self.agents.is_empty(), |d| {
                let mut summary = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(12.))
                    .gap_y(px(4.))
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted);
                if let Some(phrase) = count_phrase {
                    summary = summary.child(phrase);
                }
                if total_running > 0 {
                    summary = summary.child(format!("{total_running} running"));
                }
                if total_waiting > 0 {
                    summary = summary.child(format!("{total_waiting} needs you"));
                }
                if any_cost {
                    let cost_text = SharedString::from((self.format_cost)(total_cost));
                    let cost_el: AnyElement = if total_running > 0 {
                        shimmer_text_el(
                            cost_text,
                            theme.font_family.clone(),
                            px(12.5),
                            px(18.),
                            FontWeight::SEMIBOLD,
                            look.ink,
                            look.shine,
                            shimmer_phase,
                            true,
                        )
                    } else {
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(cost_text)
                            .into_any_element()
                    };
                    summary =
                        summary.child(div().min_w(px(46.)).flex().justify_end().child(cost_el));
                }
                d.child(summary)
            });

        // Empty fleet
        if self.agents.is_empty() {
            let st_w = state.clone();
            return div()
                .id(self.id)
                .role(Role::Region)
                .aria_label(self.title)
                .test_support()
                .relative()
                .font_family(theme.font_family)
                .when_some(self.width, |d, w| d.w(w))
                .when(self.width.is_none(), |d| d.w_full())
                .child(header)
                .child(
                    div()
                        .w_full()
                        .py(px(28.))
                        .px(px(12.))
                        .rounded(px(16.))
                        .bg(look.tray)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child("No agents at work"),
                )
                .child(
                    canvas(
                        move |bounds: Bounds<Pixels>, window, cx| {
                            let w = bounds.size.width;
                            let s = st_w.read(cx);
                            if (s.measured_width.get() - w).abs() > px(1.) {
                                s.measured_width.set(w);
                                let st_n = st_w.clone();
                                window.on_next_frame(move |_, cx| {
                                    st_n.update(cx, |_, cx| cx.notify());
                                });
                            }
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .into_any_element();
        }

        let measure = Rc::new(RefCell::new(LayoutMeasure::default()));
        let controlled_open = self.open.is_some();
        let open_agent = active_open
            .as_ref()
            .and_then(|id| self.agents.iter().find(|a| &a.id == id));

        let sub_ctx = SubTreeContext {
            root_id: &self.id,
            state: &state,
            measure: &measure,
            on_select: &self.on_select,
            on_resolve: &self.on_resolve,
            format_cost: &self.format_cost,
            font_family: &theme.font_family,
            tnum_font: &tnum_font,
            now_ms,
            spin_angle,
            shimmer_phase,
            wide,
            open_popover: open_popover.as_ref(),
            highlight_path: highlight_set.as_ref(),
            look: &look,
        };

        let render_branch = |parent: &FleetAgent, is_wide: bool| -> AnyElement {
            if parent.children.is_empty() {
                return div()
                    .when(is_wide, |d| d.w(px(CARD_W)))
                    .when(!is_wide, |d| d.w_full())
                    .py(px(18.))
                    .px(px(12.))
                    .rounded(px(16.))
                    .bg(look.tray)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .line_height(px(17.))
                    .text_color(look.muted)
                    .child("No sub-agents yet")
                    .into_any_element();
            }
            let mut col = div().flex().flex_col().gap(px(SUB_GAP));
            for child in &parent.children {
                col = col.child(render_sub_node(child, &sub_ctx));
            }
            col.into_any_element()
        };

        let picked_any = open_agent.is_some();
        let mut main_col = div()
            .relative()
            .when(wide, |d| d.flex_none().w(px(MAIN_W)))
            .when(!wide, |d| d.w_full())
            .flex()
            .flex_col()
            .gap(px(MAIN_GAP));

        for agent in &self.agents {
            let is_open = open_agent.is_some_and(|o| o.id == agent.id);
            let is_hov = effective_hover_main.as_ref() == Some(&agent.id);
            let card_opacity = if let Some(set) = &highlight_set {
                if set.contains(&agent.id) {
                    1.0
                } else {
                    look.dim
                }
            } else if picked_any && !is_open {
                if is_hov { 0.85 } else { look.dim }
            } else {
                1.0
            };

            let mut stats = DescendantStats::default();
            collect_descendants(agent, &mut stats);
            let say_text = sub_agent_say(stats);
            let progress_ring = (stats.total > 0).then(|| {
                let frac = stats.settled as f32 / stats.total as f32;
                let ring_col = look.muted;
                div().flex_none().size(px(10.)).child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            paint_progress_ring(frac, bounds, ring_col, window);
                        },
                    )
                    .size_full(),
                )
            });

            let cost_str = subtree_has_cost(agent).then(|| (self.format_cost)(subtree_cost(agent)));
            let elapsed_str = agent_elapsed_ms(agent, now_ms).map(format_elapsed);

            let foot = div()
                .w_full()
                .min_h(px(30.))
                .pl(px(8.))
                .pr(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .when_some(progress_ring, |d, el| d.child(el))
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child(say_text),
                        ),
                )
                .child(render_cost_elapsed(
                    cost_str,
                    elapsed_str,
                    &tnum_font,
                    &look,
                ));

            let st_h = state.clone();
            let st_c = state.clone();
            let aid_h = agent.id.clone();
            let aid_c = agent.id.clone();
            let aid_m = agent.id.clone();
            let ag_sel = agent.clone();
            let on_open_c = self.on_open_change.clone();
            let on_sel_c = self.on_select.clone();
            let measure_c = measure.clone();

            let main_card = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("main-{}", agent.id),
                )))
                .role(Role::Button)
                .aria_label(agent.name.clone())
                .test_support()
                .relative()
                .w_full()
                .p(px(4.))
                .rounded(px(16.))
                .bg(look.tray)
                .opacity(card_opacity)
                .cursor(CursorStyle::PointingHand)
                .flex()
                .flex_col()
                .on_hover(move |hovered, _, cx| {
                    st_h.update(cx, |s, cx| {
                        let next = if *hovered {
                            Some(aid_h.clone())
                        } else if s.hovered_main.as_ref() == Some(&aid_h) {
                            None
                        } else {
                            s.hovered_main.clone()
                        };
                        if s.hovered_main != next {
                            s.hovered_main = next;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let next = if is_open { None } else { Some(aid_c.clone()) };
                    if !controlled_open {
                        st_c.update(cx, |s, cx| {
                            s.open = next.clone();
                            s.open_popover = None;
                            cx.notify();
                        });
                    } else {
                        st_c.update(cx, |s, cx| {
                            s.open_popover = None;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_open_c {
                        cb(next.as_deref(), window, cx);
                    }
                    if let Some(cb) = &on_sel_c {
                        cb(&ag_sel, window, cx);
                    }
                })
                .child(render_card_inner(agent, spin_angle, &look))
                .child(foot)
                .child(
                    canvas(
                        move |bounds: Bounds<Pixels>, _, _| {
                            measure_c.borrow_mut().cards.insert(aid_m.clone(), bounds);
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );

            if !wide && is_open {
                let branch = div()
                    .w_full()
                    .pl(px(INDENT))
                    .child(render_branch(agent, false));
                main_col = main_col.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(SUB_GAP))
                        .child(main_card)
                        .child(branch),
                );
            } else {
                main_col = main_col.child(main_card);
            }
        }

        // Measure main column height for right-branch vertical centering
        let measure_list = measure.clone();
        main_col = main_col.child(
            canvas(
                move |bounds: Bounds<Pixels>, _, _| {
                    measure_list.borrow_mut().list_h = Some(bounds.size.height);
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        );

        let right_branch = if wide {
            open_agent.map(|parent| {
                let measure_b = measure.clone();
                div()
                    .relative()
                    .flex_none()
                    .mt(branch_offset_y)
                    .child(render_branch(parent, true))
                    .child(
                        canvas(
                            move |bounds: Bounds<Pixels>, _, _| {
                                measure_b.borrow_mut().branch_h = Some(bounds.size.height);
                            },
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
            })
        } else {
            None
        };

        // Prepaint + paint connector layers
        let open_clone = open_agent.cloned();
        let highlight_clone = highlight_set.clone();
        let measure_edges = measure.clone();
        let look_edges = look.clone();
        let st_center = state.clone();
        let open_id_center = open_agent.map(|a| a.id.clone());

        let connector_underlay = canvas(
            move |bounds: Bounds<Pixels>, window, cx| {
                let mut m = measure_edges.borrow_mut();
                m.body_top = Some(bounds.top());
                if wide
                    && let (Some(oid), Some(list_h), Some(branch_h)) =
                        (&open_id_center, m.list_h, m.branch_h)
                    && let Some(&ob) = m.cards.get(oid)
                {
                    let rel_cy = ob.center().y - bounds.top();
                    let max_off = (list_h - branch_h).max(px(0.));
                    let desired = (rel_cy - branch_h * 0.5).clamp(px(0.), max_off);
                    let cur = st_center.read(cx).branch_offset_y.get();
                    if (cur - desired).abs() > px(0.5) {
                        st_center.read(cx).branch_offset_y.set(desired);
                        let st_n = st_center.clone();
                        window.on_next_frame(move |_, cx| {
                            st_n.update(cx, |_, cx| cx.notify());
                        });
                    }
                } else if !wide || open_id_center.is_none() {
                    st_center.read(cx).branch_offset_y.set(px(0.));
                }
            },
            {
                let measure_p = measure.clone();
                let open_p = open_clone.clone();
                let hl_p = highlight_clone.clone();
                move |_, (), window, _| {
                    let Some(parent) = &open_p else {
                        return;
                    };
                    let m = measure_p.borrow();
                    let mut edges = Vec::new();
                    let mut joints = Vec::new();
                    collect_tree_connectors(
                        parent,
                        wide,
                        &m.cards,
                        hl_p.as_ref(),
                        &mut edges,
                        &mut joints,
                    );
                    paint_connector_edges(&edges, &look_edges, window);
                }
            },
        )
        .absolute()
        .inset_0();

        let connector_joints = canvas(|_, _, _| {}, {
            let measure_j = measure.clone();
            let open_j = open_clone;
            let hl_j = highlight_clone;
            let look_j = look.clone();
            move |_, (), window, _| {
                let Some(parent) = &open_j else {
                    return;
                };
                let m = measure_j.borrow();
                let mut edges = Vec::new();
                let mut joints = Vec::new();
                collect_tree_connectors(
                    parent,
                    wide,
                    &m.cards,
                    hl_j.as_ref(),
                    &mut edges,
                    &mut joints,
                );
                paint_connector_joints(&joints, &look_j, window);
            }
        })
        .absolute()
        .inset_0();

        let body = div()
            .relative()
            .w_full()
            .flex()
            .when(wide, |d| d.flex_row().items_start().gap(px(GAP)))
            .when(!wide, |d| d.flex_col())
            .child(connector_underlay)
            .child(main_col)
            .when_some(right_branch, |d, branch| d.child(branch))
            .child(connector_joints);

        let st_w = state.clone();
        let st_key = state.clone();

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .test_support()
            .track_focus(&focus_handle)
            .relative()
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when(wide, |d| d.max_w(px(threshold)))
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    st_key.update(cx, |s, cx| {
                        if s.open_popover.is_some() {
                            s.open_popover = None;
                            cx.notify();
                        }
                    });
                }
            })
            .child(header)
            .child(body)
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.measured_width.get() - w).abs() > px(1.) {
                            s.measured_width.set(w);
                            let st_n = st_w.clone();
                            window.on_next_frame(move |_, cx| {
                                st_n.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .into_any_element()
    }
}

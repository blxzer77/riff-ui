//! riff-uiux `ToolAccessMap`: hub-and-spoke tool map centering the active agent
//! card with orthogonal rounded Bezier connectors to two tool columns, multi-agent
//! tabs, live glint shimmer on running calls, blocked grayscale state, and inline
//! Calls history/detail overlay with edit-and-replay support.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FontWeight, Hsla, ImageSource, InteractiveElement as _, IntoElement, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription,
    TestSupportExt as _, Window, canvas, div, font, img, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{paint_circle, tabular_figures, tracked_text_el};
use crate::theme::RiffTheme;
use style::{
    AGENT_W, CORNER_R, GLINT_PERIOD_MS, Look, NARROW_BP, SPIN_PERIOD_MS, TOOL_GAP, TOOL_H, TOOL_W,
    avatar_image, tool_icon_image,
};
pub use style::{AgentAvatar, ToolIcon};

/// Lifecycle status of a [`MapAgent`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapAgentStatus {
    Queued,
    Running,
    Waiting,
    #[default]
    Done,
    Failed,
}

impl MapAgentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Waiting => "Waiting",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }
}

/// Lifecycle status of a [`ToolCall`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolCallStatus {
    Running,
    #[default]
    Done,
    Failed,
}

/// Derived visual state of a tool for the active agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolAccessState {
    Blocked,
    Running,
    Idle,
    Failed,
    Used,
}

/// One invocation recorded for a tool on an agent.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: SharedString,
    pub status: ToolCallStatus,
    pub input: SharedString,
    pub output: Option<SharedString>,
    pub error: Option<SharedString>,
    /// Elapsed timestamp in milliseconds.
    pub at: Option<f64>,
    /// Execution duration in milliseconds.
    pub duration: Option<f64>,
    pub replay: bool,
}

impl ToolCall {
    pub fn new(
        id: impl Into<SharedString>,
        status: ToolCallStatus,
        input: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            status,
            input: input.into(),
            output: None,
            error: None,
            at: None,
            duration: None,
            replay: false,
        }
    }

    pub fn output(mut self, output: impl Into<SharedString>) -> Self {
        self.output = Some(output.into());
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    pub fn at(mut self, ms: f64) -> Self {
        self.at = Some(ms);
        self
    }

    pub fn duration(mut self, ms: f64) -> Self {
        self.duration = Some(ms);
        self
    }

    pub fn replay(mut self, replay: bool) -> Self {
        self.replay = replay;
        self
    }
}

/// One tool granted to an agent, along with its call history.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentToolGrant {
    pub id: SharedString,
    pub name: Option<SharedString>,
    pub icon: Option<ToolIcon>,
    pub description: Option<SharedString>,
    pub calls: Vec<ToolCall>,
}

impl AgentToolGrant {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: None,
            icon: None,
            description: None,
            calls: Vec::new(),
        }
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn icon(mut self, icon: ToolIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn calls(mut self, calls: impl IntoIterator<Item = ToolCall>) -> Self {
        self.calls = calls.into_iter().collect();
        self
    }

    pub fn call(mut self, call: ToolCall) -> Self {
        self.calls.push(call);
        self
    }
}

/// One tool in the global catalog rendered around the agent card.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessTool {
    pub id: SharedString,
    pub name: SharedString,
    pub icon: Option<ToolIcon>,
    pub description: Option<SharedString>,
}

impl AccessTool {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon: None,
            description: None,
        }
    }

    pub fn icon(mut self, icon: ToolIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// One agent selectable in [`ToolAccessMap`].
#[derive(Clone, Debug, PartialEq)]
pub struct MapAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<AgentAvatar>,
    pub status: MapAgentStatus,
    pub task: Option<SharedString>,
    pub tools: Vec<AgentToolGrant>,
}

impl MapAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
            status: MapAgentStatus::Done,
            task: None,
            tools: Vec::new(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn avatar(mut self, avatar: AgentAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn status(mut self, status: MapAgentStatus) -> Self {
        self.status = status;
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = AgentToolGrant>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn tool(mut self, tool: AgentToolGrant) -> Self {
        self.tools.push(tool);
        self
    }
}

/// Formats elapsed milliseconds as `m:ss` or `h:mm:ss`.
pub fn format_time(ms: f64) -> String {
    let clamped = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
    let t = (clamped / 1000.0).round() as u64;
    if t >= 3600 {
        let h = t / 3600;
        let m = (t % 3600) / 60;
        let s = t % 60;
        format!("{h}:{m:02}:{s:02}")
    } else {
        let m = t / 60;
        let s = t % 60;
        format!("{m}:{s:02}")
    }
}

/// Formats a call duration in milliseconds (`420ms`, `1.4s`, `18s`, `2m 04s`).
pub fn format_duration(ms: f64) -> String {
    let ms = if ms.is_finite() { ms.max(0.0) } else { 0.0 };
    if ms < 1000.0 {
        format!("{}ms", ms.round() as u64)
    } else if ms < 10_000.0 {
        format!("{:.1}s", (ms / 100.0).round() / 10.0)
    } else if ms < 60_000.0 {
        format!("{}s", (ms / 1000.0).round() as u64)
    } else {
        let total_s = (ms / 1000.0).floor() as u64;
        format!("{}m {:02}s", total_s / 60, total_s % 60)
    }
}

/// Derives the tool list: explicit `tools` if non-empty, else union of all agent tools in order.
pub fn resolve_tools(agents: &[MapAgent], explicit: &[AccessTool]) -> Vec<AccessTool> {
    if !explicit.is_empty() {
        return explicit.to_vec();
    }
    let mut out: Vec<AccessTool> = Vec::new();
    for ag in agents {
        for grant in &ag.tools {
            if !out.iter().any(|t| t.id == grant.id) {
                out.push(AccessTool {
                    id: grant.id.clone(),
                    name: grant.name.clone().unwrap_or_else(|| grant.id.clone()),
                    icon: grant.icon.clone(),
                    description: grant.description.clone(),
                });
            }
        }
    }
    out
}

/// Derives a tool's access/execution state for a given agent grant.
pub fn derive_tool_state(grant: Option<&AgentToolGrant>) -> ToolAccessState {
    let Some(g) = grant else {
        return ToolAccessState::Blocked;
    };
    if g.calls.iter().any(|c| c.status == ToolCallStatus::Running) {
        return ToolAccessState::Running;
    }
    let Some(last) = g.calls.last() else {
        return ToolAccessState::Idle;
    };
    if last.status == ToolCallStatus::Failed {
        ToolAccessState::Failed
    } else {
        ToolAccessState::Used
    }
}

pub(crate) fn summarize_input(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(120));
    let mut prev_ws = false;
    for ch in input.trim().chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WideStageGeom {
    pub left_count: usize,
    pub right_count: usize,
    pub map_h: f32,
    pub left_tops: Vec<f32>,
    pub right_tops: Vec<f32>,
}

pub(crate) fn wide_stage_geometry(tool_count: usize) -> WideStageGeom {
    let left_count = tool_count.div_ceil(2);
    let right_count = tool_count - left_count;
    let max_side = left_count.max(right_count);
    let map_h =
        ((max_side as f32) * TOOL_H + (max_side.saturating_sub(1) as f32) * TOOL_GAP + 28.0)
            .max(148.0);

    let side_tops = |len: usize| -> Vec<f32> {
        if len == 0 {
            return Vec::new();
        }
        let col_h = (len as f32) * TOOL_H + ((len - 1) as f32) * TOOL_GAP;
        let y0 = (map_h - col_h) * 0.5;
        (0..len)
            .map(|i| y0 + (i as f32) * (TOOL_H + TOOL_GAP))
            .collect()
    };

    WideStageGeom {
        left_count,
        right_count,
        map_h,
        left_tops: side_tops(left_count),
        right_tops: side_tops(right_count),
    }
}

/// Builds a sampled orthogonal rounded Bezier polyline `(x, y, arc_len)` from
/// `(d, p)` on the tool inner edge to `(f, cy)` on the agent card edge.
pub(crate) fn build_connector_polyline(d: f32, p: f32, f: f32, cy: f32) -> Vec<(f32, f32, f32)> {
    let mut raw: Vec<(f32, f32)> = Vec::with_capacity(24);
    let dy = cy - p;
    if dy.abs() < 0.5 {
        raw.push((d, p));
        raw.push((f, cy));
    } else {
        let m = ((d + f) * 0.5).round();
        let dx_sign = if f >= d { 1.0 } else { -1.0 };
        let dy_sign = if dy >= 0.0 { 1.0 } else { -1.0 };
        let r = CORNER_R.min(dy.abs() * 0.5).min((m - d).abs());

        let c1_start = (m - dx_sign * r, p);
        let c1_ctrl = (m, p);
        let c1_end = (m, p + dy_sign * r);

        let c2_start = (m, cy - dy_sign * r);
        let c2_ctrl = (m, cy);
        let c2_end = (m + dx_sign * r, cy);

        raw.push((d, p));
        raw.push(c1_start);
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            let u = 1.0 - t;
            let x = u * u * c1_start.0 + 2.0 * u * t * c1_ctrl.0 + t * t * c1_end.0;
            let y = u * u * c1_start.1 + 2.0 * u * t * c1_ctrl.1 + t * t * c1_end.1;
            raw.push((x, y));
        }
        raw.push(c2_start);
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            let u = 1.0 - t;
            let x = u * u * c2_start.0 + 2.0 * u * t * c2_ctrl.0 + t * t * c2_end.0;
            let y = u * u * c2_start.1 + 2.0 * u * t * c2_ctrl.1 + t * t * c2_end.1;
            raw.push((x, y));
        }
        raw.push((f, cy));
    }

    let mut out = Vec::with_capacity(raw.len());
    let mut acc = 0.0f32;
    for (i, &(x, y)) in raw.iter().enumerate() {
        if i > 0 {
            let (px, py) = raw[i - 1];
            acc += ((x - px).powi(2) + (y - py).powi(2)).sqrt();
        }
        out.push((x, y, acc));
    }
    out
}

/// Extracts the sub-polyline covering arc-length interval `[s0, s1]`.
pub(crate) fn slice_polyline(pts: &[(f32, f32, f32)], s0: f32, s1: f32) -> Vec<(f32, f32)> {
    if pts.len() < 2 || s1 <= s0 {
        return Vec::new();
    }
    let total = pts.last().map_or(0.0, |p| p.2);
    let a = s0.clamp(0.0, total);
    let b = s1.clamp(0.0, total);
    if b - a < 0.25 {
        return Vec::new();
    }

    let sample_at = |target: f32| -> (f32, f32) {
        for win in pts.windows(2) {
            let (x0, y0, l0) = win[0];
            let (x1, y1, l1) = win[1];
            if target <= l1 || (l1 - total).abs() < 1e-4 {
                let span = (l1 - l0).max(1e-5);
                let t = ((target - l0) / span).clamp(0.0, 1.0);
                return (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            }
        }
        let last = pts[pts.len() - 1];
        (last.0, last.1)
    };

    let mut seg = Vec::new();
    seg.push(sample_at(a));
    for &(x, y, l) in pts {
        if l > a && l < b {
            seg.push((x, y));
        }
    }
    seg.push(sample_at(b));
    seg
}

fn shared_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

fn initials_from_name(name: &str) -> String {
    let mut out: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if out.is_empty() {
        out.push('?');
    }
    out
}

pub type AgentChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type ReplayHandler =
    Rc<dyn Fn(&ToolCall, &str, &AccessTool, &MapAgent, &mut Window, &mut App) + 'static>;
pub type TimeFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Deterministic visual/state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct ToolAccessMapPin {
    pub open_tool: Option<SharedString>,
    pub selected_call: Option<SharedString>,
    pub freeze: Option<Duration>,
}

struct ToolMapState {
    active_agent: Option<SharedString>,
    open_tool: Option<SharedString>,
    selected_call: Option<SharedString>,
    editing: bool,
    draft_input: SharedString,
    editor: Entity<TextareaState>,
    suppress_change: Rc<Cell<bool>>,
    measured_width: Cell<Pixels>,
    _sub: Subscription,
}

impl ToolMapState {
    fn new(
        default_agent: Option<SharedString>,
        init_w: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .soft_wrap(true)
                .auto_grow(2, 6);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some(SharedString::from("Call input")))
                    .with_value_exposed(true),
            );
            s
        });
        let suppress_change = Rc::new(Cell::new(false));
        let suppress = suppress_change.clone();
        let sub = cx.subscribe_in(
            &editor,
            window,
            move |this, inp, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) && !suppress.get() {
                    let val = inp.read(cx).value();
                    if this.draft_input != val {
                        this.draft_input = val;
                        cx.notify();
                    }
                }
            },
        );
        Self {
            active_agent: default_agent,
            open_tool: None,
            selected_call: None,
            editing: false,
            draft_input: SharedString::default(),
            editor,
            suppress_change,
            measured_width: Cell::new(init_w),
            _sub: sub,
        }
    }

    fn seed_editor(&mut self, val: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.draft_input = val.clone();
        self.suppress_change.set(true);
        self.editor.update(cx, |s, cx| s.set_value(val, window, cx));
        self.suppress_change.set(false);
    }
}

/// Radial hub-and-spoke tool access map with multi-agent tabs, orthogonal
/// rounded connectors, running glint shimmer, and inline Calls detail overlay.
#[derive(IntoElement)]
pub struct ToolAccessMap {
    id: ElementId,
    agents: Vec<MapAgent>,
    tools: Vec<AccessTool>,
    agent: Option<SharedString>,
    default_agent: Option<SharedString>,
    title: SharedString,
    width: Option<Pixels>,
    on_agent_change: Option<AgentChangeHandler>,
    on_replay: Option<ReplayHandler>,
    format_time: Option<TimeFormatter>,
    pin: ToolAccessMapPin,
}

impl ToolAccessMap {
    pub fn new(id: impl Into<ElementId>, agents: impl IntoIterator<Item = MapAgent>) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            tools: Vec::new(),
            agent: None,
            default_agent: None,
            title: "Tool access".into(),
            width: None,
            on_agent_change: None,
            on_replay: None,
            format_time: None,
            pin: ToolAccessMapPin::default(),
        }
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = AccessTool>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn agent(mut self, agent_id: impl Into<SharedString>) -> Self {
        self.agent = Some(agent_id.into());
        self
    }

    pub fn default_agent(mut self, agent_id: impl Into<SharedString>) -> Self {
        self.default_agent = Some(agent_id.into());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_agent_change(
        mut self,
        handler: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_agent_change = Some(Rc::new(handler));
        self
    }

    pub fn on_replay(
        mut self,
        handler: impl Fn(&ToolCall, &str, &AccessTool, &MapAgent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_replay = Some(Rc::new(handler));
        self
    }

    pub fn format_time(mut self, fmt: impl Fn(f64) -> String + 'static) -> Self {
        self.format_time = Some(Rc::new(fmt));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ToolAccessMapPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for ToolAccessMap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_w = self.width.unwrap_or(px(640.));
        let fallback_agent = self
            .default_agent
            .clone()
            .or_else(|| self.agents.first().map(|a| a.id.clone()));

        let state: Entity<ToolMapState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| ToolMapState::new(fallback_agent.clone(), init_w, window, cx),
        );

        state.update(cx, |s, cx| {
            s.editor.update(cx, |inp, _| {
                inp.set_editor_paddings(Edges::all(px(0.)));
                inp.set_editor_style(InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.muted,
                    caret: look.ink,
                    selection: look.accent.opacity(0.22),
                    ..Default::default()
                });
            });
        });

        let (
            state_agent,
            state_open_tool,
            state_sel_call,
            editing,
            draft_input,
            editor_ent,
            measured_w,
        ) = {
            let s = state.read(cx);
            (
                s.active_agent.clone(),
                s.open_tool.clone(),
                s.selected_call.clone(),
                s.editing,
                s.draft_input.clone(),
                s.editor.clone(),
                self.width.unwrap_or_else(|| s.measured_width.get()),
            )
        };

        let active_id = self.agent.clone().or(state_agent).or(fallback_agent);
        let active_agent = active_id
            .as_ref()
            .and_then(|aid| self.agents.iter().find(|a| &a.id == aid))
            .or_else(|| self.agents.first());

        let catalog = resolve_tools(&self.agents, &self.tools);
        let open_tool_id = self.pin.open_tool.clone().or(state_open_tool);
        let narrow = f32::from(measured_w) < NARROW_BP;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let fmt_time = |ms: f64| -> String {
            if let Some(f) = &self.format_time {
                f(ms)
            } else {
                format_time(ms)
            }
        };

        // Compute per-tool grants, states, running count, accessible count, total calls
        let tool_entries: Vec<(&AccessTool, Option<&AgentToolGrant>, ToolAccessState)> = catalog
            .iter()
            .map(|tool| {
                let grant = active_agent.and_then(|ag| ag.tools.iter().find(|gt| gt.id == tool.id));
                let st = derive_tool_state(grant);
                (tool, grant, st)
            })
            .collect();

        let accessible_count = tool_entries
            .iter()
            .filter(|(_, _, st)| *st != ToolAccessState::Blocked)
            .count();
        let total_calls: usize = tool_entries
            .iter()
            .filter_map(|(_, g, _)| g.map(|gr| gr.calls.len()))
            .sum();
        let running_calls: usize = tool_entries
            .iter()
            .filter_map(|(_, g, _)| *g)
            .flat_map(|gr| &gr.calls)
            .filter(|c| c.status == ToolCallStatus::Running)
            .count();
        let any_motion =
            running_calls > 0 || active_agent.is_some_and(|a| a.status == MapAgentStatus::Running);

        let reduce_motion = cx.reduce_motion();
        let is_frozen = reduce_motion || self.pin.freeze.is_some();
        let anim_ms = if reduce_motion {
            0.0
        } else if let Some(d) = self.pin.freeze {
            d.as_secs_f32() * 1000.0
        } else {
            if any_motion {
                window.request_animation_frame();
            }
            shared_epoch().elapsed().as_secs_f32() * 1000.0
        };
        let spin_angle = if any_motion && !is_frozen {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        } else {
            0.0
        };
        let glint_phase = if running_calls > 0 && !reduce_motion {
            if self.pin.freeze == Some(Duration::ZERO) {
                None
            } else {
                Some(((anim_ms % GLINT_PERIOD_MS) / GLINT_PERIOD_MS).clamp(0.0, 1.0))
            }
        } else {
            None
        };

        // --- Header ---
        let calls_word = if total_calls == 1 {
            "1 call".to_owned()
        } else {
            format!("{total_calls} calls")
        };
        let summary_text = format!("{accessible_count}/{} tools · {calls_word}", catalog.len());

        let head_el = div()
            .w_full()
            .pt(px(8.))
            .px(px(10.))
            .pb(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon_hub_mark(look.accent))
            .child(
                div()
                    .flex_none()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .whitespace_nowrap()
                    .child(self.title.clone()),
            )
            .when(running_calls > 0, |d| {
                d.child(
                    div()
                        .flex_none()
                        .h(px(20.))
                        .px(px(7.))
                        .rounded_full()
                        .bg(look.brand_bg)
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .font(tnum_font.clone())
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.brand_fg)
                        .child(icon_spinner(px(10.), look.brand_fg, spin_angle))
                        .child(format!("{running_calls} running")),
                )
            })
            .child(
                div()
                    .ml_auto()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(summary_text),
            );

        // --- Agent tabs (only when agents.len() > 1) ---
        let is_controlled_agent = self.agent.is_some();
        let tabs_el = (self.agents.len() > 1).then(|| {
            let mut row = div()
                .id(ElementId::from((self.id.clone(), "agent-tabs")))
                .role(Role::TabList)
                .aria_label("Agents")
                .w_full()
                .pb(px(4.))
                .px(px(4.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.));

            for (idx, ag) in self.agents.iter().enumerate() {
                let selected = active_agent.is_some_and(|a| a.id == ag.id);
                let st_tab = state.clone();
                let on_ac = self.on_agent_change.clone();
                let aid = ag.id.clone();

                let tab = div()
                    .id(ElementId::from((self.id.clone(), format!("tab-{idx}"))))
                    .role(Role::Tab)
                    .aria_label(ag.name.clone())
                    .test_support()
                    .h(px(30.))
                    .pl(px(5.))
                    .pr(px(12.))
                    .rounded_full()
                    .when(selected, |d| {
                        d.bg(look.card)
                            .shadow(look.tab_shadow.clone())
                            .text_color(look.strong)
                    })
                    .when(!selected, |d| d.bg(look.fill).text_color(look.text))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_tab.update(cx, |s, cx| {
                            if !is_controlled_agent {
                                s.active_agent = Some(aid.clone());
                            }
                            s.open_tool = None;
                            s.selected_call = None;
                            s.editing = false;
                            cx.notify();
                        });
                        if let Some(cb) = &on_ac {
                            cb(aid.as_ref(), window, cx);
                        }
                    })
                    .child(render_agent_avatar(ag, px(20.), px(10.), &look))
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_nowrap()
                            .child(ag.name.clone()),
                    );
                row = row.child(tab);
            }
            row
        });

        // --- Center Agent card ---
        let agent_card_el: AnyElement = if let Some(ag) = active_agent {
            let (st_bg, st_fg) = match ag.status {
                MapAgentStatus::Queued => (look.fill, look.muted),
                MapAgentStatus::Running => (look.brand_bg, look.brand_fg),
                MapAgentStatus::Waiting => (look.warn_bg, look.warn_fg),
                MapAgentStatus::Done => (look.ok_bg, look.ok_fg),
                MapAgentStatus::Failed => (look.danger_bg, look.danger_fg),
            };

            div()
                .when(!narrow, |d| d.w(px(AGENT_W)))
                .when(narrow, |d| d.w_full())
                .pt(px(10.))
                .px(px(10.))
                .pb(px(9.))
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.agent_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(7.))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(render_agent_avatar(ag, px(22.), px(6.), &look))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(14.))
                                        .line_height(px(17.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.strong)
                                        .child(ag.name.clone()),
                                )
                                .when_some(ag.model.clone(), |d, model| {
                                    d.child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_size(px(11.))
                                            .line_height(px(14.))
                                            .text_color(look.muted)
                                            .child(model),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex_none()
                                .h(px(20.))
                                .px(px(7.))
                                .rounded_full()
                                .bg(st_bg)
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .text_size(px(11.))
                                .line_height(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(st_fg)
                                .when(ag.status == MapAgentStatus::Running, |d| {
                                    d.child(icon_spinner(px(9.), st_fg, spin_angle))
                                })
                                .child(ag.status.label()),
                        ),
                )
                .when_some(ag.task.clone(), |d, task| {
                    d.child(
                        div()
                            .w_full()
                            .max_h(px(32.))
                            .overflow_hidden()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.text)
                            .child(task),
                    )
                })
                .into_any_element()
        } else {
            div()
                .w(px(AGENT_W))
                .p(px(12.))
                .rounded(px(12.))
                .bg(look.well)
                .text_size(px(12.))
                .text_color(look.muted)
                .child("No agents")
                .into_any_element()
        };

        // --- Tool card builder ---
        let build_tool_card = |idx: usize,
                               tool: &AccessTool,
                               grant: Option<&AgentToolGrant>,
                               st: ToolAccessState,
                               wide_fixed: bool|
         -> AnyElement {
            let blocked = st == ToolAccessState::Blocked;
            let call_count = grant.map_or(0, |g| g.calls.len());
            let resolved_icon = tool
                .icon
                .clone()
                .or_else(|| grant.and_then(|g| g.icon.clone()))
                .unwrap_or_else(|| {
                    ToolIcon::Initial(initials_from_name(tool.name.as_ref()).into())
                });

            let meta_el: AnyElement = match st {
                ToolAccessState::Running => div()
                    .flex_none()
                    .h(px(15.))
                    .px(px(5.))
                    .rounded_full()
                    .bg(look.brand_bg)
                    .flex()
                    .items_center()
                    .text_size(px(10.5))
                    .line_height(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.brand_fg)
                    .child("Running")
                    .into_any_element(),
                ToolAccessState::Failed => div()
                    .flex_none()
                    .h(px(15.))
                    .px(px(5.))
                    .rounded_full()
                    .bg(look.danger_bg)
                    .flex()
                    .items_center()
                    .text_size(px(10.5))
                    .line_height(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.danger_fg)
                    .child("Failed")
                    .into_any_element(),
                ToolAccessState::Used => {
                    let dur_text = grant
                        .and_then(|g| g.calls.last())
                        .and_then(|c| c.duration)
                        .map(|ms| format!("Last call {}", format_duration(ms)))
                        .unwrap_or_else(|| "Used".to_owned());
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font(tnum_font.clone())
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(look.muted)
                        .child(dur_text)
                        .into_any_element()
                }
                ToolAccessState::Blocked => div()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(look.muted)
                    .child("No access")
                    .into_any_element(),
                ToolAccessState::Idle => div()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(look.muted)
                    .child("Not used yet")
                    .into_any_element(),
            };

            let inner = div()
                .w_full()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(2.))
                .when(blocked, |d| d.opacity(0.45))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(render_tool_icon(&resolved_icon, blocked, &look))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(tool.name.clone()),
                        )
                        .when(call_count > 0, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .text_color(look.muted)
                                    .child(format!("{call_count}×")),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .pl(px(22.))
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .min_w_0()
                        .child(meta_el),
                );

            let st_open = state.clone();
            let tid = tool.id.clone();

            div()
                .id(ElementId::from((self.id.clone(), format!("tool-{idx}"))))
                .role(Role::Button)
                .aria_label(tool.name.clone())
                .test_support()
                .when(wide_fixed, |d| d.w(px(TOOL_W)))
                .when(!wide_fixed, |d| d.flex_1().min_w_0())
                .h(px(TOOL_H))
                .pl(px(8.))
                .pr(px(10.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .when(blocked, |d| {
                    d.bg(look.well).border_1().border_color(look.line)
                })
                .when(!blocked, |d| {
                    d.bg(look.card)
                        .shadow(look.tool_shadow.clone())
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_open.update(cx, |s, cx| {
                                s.open_tool = Some(tid.clone());
                                s.selected_call = None;
                                s.editing = false;
                                cx.notify();
                            });
                        })
                })
                .child(inner)
                .into_any_element()
        };

        // --- Calls overlay panel (when open_tool_id is Some) ---
        let panel_el: Option<AnyElement> = open_tool_id.as_ref().and_then(|open_id| {
            let ag = active_agent?;
            let (tool, grant, st) = tool_entries.iter().find(|(t, _, _)| &t.id == open_id)?;
            if *st == ToolAccessState::Blocked {
                return None;
            }
            let grant = (*grant)?;
            let calls_rev: Vec<&ToolCall> = grant.calls.iter().rev().collect();
            let resolved_icon = tool
                .icon
                .clone()
                .or_else(|| grant.icon.clone())
                .unwrap_or_else(|| {
                    ToolIcon::Initial(initials_from_name(tool.name.as_ref()).into())
                });
            let desc = tool
                .description
                .clone()
                .or_else(|| grant.description.clone());
            let count_text = if grant.calls.len() == 1 {
                "1 call".to_owned()
            } else {
                format!("{} calls", grant.calls.len())
            };

            let st_back = state.clone();
            let panel_head = div()
                .flex_none()
                .w_full()
                .h(px(36.))
                .pb(px(4.))
                .border_b_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "panel-back")))
                        .role(Role::Button)
                        .aria_label("Back to map")
                        .test_support()
                        .flex_none()
                        .size(px(24.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .hover({
                            let fill = look.fill;
                            move |s| s.bg(fill)
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_back.update(cx, |s, cx| {
                                s.open_tool = None;
                                s.selected_call = None;
                                s.editing = false;
                                cx.notify();
                            });
                        })
                        .child(icon_chevron_left(look.ink)),
                )
                .child(render_tool_icon(&resolved_icon, false, &look))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(13.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .whitespace_nowrap()
                        .child(tool.name.clone()),
                )
                .when_some(desc, |d, desc_text| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child(desc_text),
                    )
                })
                .child(
                    div()
                        .ml_auto()
                        .flex_none()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(count_text),
                );

            let panel_body: AnyElement = if calls_rev.is_empty() {
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(format!("{} hasn't called it yet", ag.name))
                    .into_any_element()
            } else {
                let wanted_call_id = self.pin.selected_call.as_ref().or(state_sel_call.as_ref());
                let selected_call = wanted_call_id
                    .and_then(|cid| calls_rev.iter().copied().find(|c| &c.id == cid))
                    .unwrap_or(calls_rev[0]);

                // Left call list (all direct children inside overflow_y_scroll have flex_none)
                let mut calls_list = div()
                    .id(ElementId::from((self.id.clone(), "calls-list")))
                    .when(!narrow, |d| d.w(px(230.)).flex_none().h_full())
                    .when(narrow, |d| d.w_full().max_h(px(120.)).flex_none())
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(3.));

                for (ci, call) in calls_rev.iter().enumerate() {
                    let is_sel = call.id == selected_call.id;
                    let st_call = state.clone();
                    let cid = call.id.clone();
                    let summary = summarize_input(call.input.as_ref());
                    let right_meta = call
                        .duration
                        .map(format_duration)
                        .or_else(|| call.at.map(fmt_time))
                        .unwrap_or_default();

                    let status_glyph: AnyElement = match call.status {
                        ToolCallStatus::Running => icon_spinner(px(10.), look.brand_fg, spin_angle),
                        ToolCallStatus::Done => icon_check(look.ok_fg),
                        ToolCallStatus::Failed => icon_cross(look.danger_fg),
                    };

                    calls_list = calls_list.child(
                        div()
                            .id(ElementId::from((self.id.clone(), format!("call-{ci}"))))
                            .role(Role::Button)
                            .aria_label(format!("Call {}", call.id))
                            .test_support()
                            .flex_none()
                            .w_full()
                            .h(px(30.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .when(is_sel, |d| d.bg(look.fill))
                            .when(!is_sel, |d| {
                                let well = look.well;
                                d.hover(move |s| s.bg(well))
                            })
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_call.update(cx, |s, cx| {
                                    s.selected_call = Some(cid.clone());
                                    s.editing = false;
                                    cx.notify();
                                });
                            })
                            .child(status_glyph)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(theme.font_mono.clone())
                                    .text_size(px(11.5))
                                    .line_height(px(16.))
                                    .text_color(look.ink)
                                    .child(summary),
                            )
                            .when(call.replay, |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .h(px(16.))
                                        .px(px(5.))
                                        .rounded_full()
                                        .bg(look.brand_bg)
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.brand_fg)
                                        .child("Replay"),
                                )
                            })
                            .when(!right_meta.is_empty(), |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .font(tnum_font.clone())
                                        .text_size(px(11.))
                                        .line_height(px(14.))
                                        .text_color(look.muted)
                                        .child(right_meta),
                                )
                            }),
                    );
                }

                // Right detail panes
                let input_label = tracked_text_el(
                    "INPUT",
                    theme.font_family.clone(),
                    px(10.5),
                    px(14.),
                    FontWeight::MEDIUM,
                    px(0.4),
                    look.muted,
                    window,
                );
                let is_err =
                    selected_call.status == ToolCallStatus::Failed || selected_call.error.is_some();
                let output_label = tracked_text_el(
                    if is_err { "ERROR" } else { "OUTPUT" },
                    theme.font_family.clone(),
                    px(10.5),
                    px(14.),
                    FontWeight::MEDIUM,
                    px(0.4),
                    if is_err { look.danger_fg } else { look.muted },
                    window,
                );

                let input_box: AnyElement = if editing {
                    div()
                        .w_full()
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(look.well)
                        .border_1()
                        .border_color(look.accent)
                        .font_family(theme.font_mono.clone())
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .text_color(look.ink)
                        .child(Textarea::new(&editor_ent))
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(look.well)
                        .border_1()
                        .border_color(look.line)
                        .font_family(theme.font_mono.clone())
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .text_color(look.ink)
                        .child(selected_call.input.clone())
                        .into_any_element()
                };

                let output_box = div()
                    .w_full()
                    .p(px(8.))
                    .rounded(px(8.))
                    .when(is_err, |d| {
                        d.bg(look.danger_bg)
                            .border_1()
                            .border_color(look.danger_fg.opacity(0.25))
                    })
                    .when(!is_err, |d| {
                        d.bg(look.well).border_1().border_color(look.line)
                    })
                    .child(if selected_call.status == ToolCallStatus::Running {
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child("Waiting for the result")
                    } else if let Some(err) = &selected_call.error {
                        div()
                            .font_family(theme.font_mono.clone())
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.danger_fg)
                            .child(err.clone())
                    } else if let Some(out) = &selected_call.output {
                        div()
                            .font_family(theme.font_mono.clone())
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.ink)
                            .child(out.clone())
                    } else {
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.faint)
                            .child("No output")
                    });

                let detail_scroll = div()
                    .id(ElementId::from((self.id.clone(), "detail-scroll")))
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(input_label)
                                    .when_some(selected_call.at, |d, at| {
                                        d.child(
                                            div()
                                                .font(tnum_font.clone())
                                                .text_size(px(11.))
                                                .line_height(px(14.))
                                                .text_color(look.faint)
                                                .child(fmt_time(at)),
                                        )
                                    }),
                            )
                            .child(input_box),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(output_label)
                                    .when_some(selected_call.duration, |d, dur| {
                                        d.child(
                                            div()
                                                .font(tnum_font.clone())
                                                .text_size(px(11.))
                                                .line_height(px(14.))
                                                .text_color(look.faint)
                                                .child(format_duration(dur)),
                                        )
                                    }),
                            )
                            .child(output_box),
                    );

                let actions_row = self.on_replay.clone().map(|on_rep| {
                    let st_edit = state.clone();
                    let seed_val = selected_call.input.clone();
                    let st_run = state.clone();
                    let call_run = selected_call.clone();
                    let tool_run = (*tool).clone();
                    let agent_run = ag.clone();
                    let run_input = if editing {
                        draft_input.clone()
                    } else {
                        selected_call.input.clone()
                    };

                    div()
                        .flex_none()
                        .w_full()
                        .pt(px(4.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(6.))
                        .child(
                            div()
                                .id(ElementId::from((self.id.clone(), "edit-toggle")))
                                .role(Role::Button)
                                .aria_label(if editing { "Cancel" } else { "Edit input" })
                                .test_support()
                                .h(px(26.))
                                .px(px(10.))
                                .rounded(px(7.))
                                .bg(look.fill)
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    st_edit.update(cx, |s, cx| {
                                        if s.editing {
                                            s.editing = false;
                                        } else {
                                            s.editing = true;
                                            s.seed_editor(seed_val.clone(), window, cx);
                                        }
                                        cx.notify();
                                    });
                                })
                                .child(if editing { "Cancel" } else { "Edit input" }),
                        )
                        .child(
                            div()
                                .id(ElementId::from((self.id.clone(), "replay-run")))
                                .role(Role::Button)
                                .aria_label(if editing { "Run" } else { "Replay" })
                                .test_support()
                                .h(px(26.))
                                .px(px(10.))
                                .rounded(px(7.))
                                .bg(look.solid)
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.on_solid)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    let val = if editing {
                                        st_run.update(cx, |s, cx| {
                                            s.editing = false;
                                            cx.notify();
                                            s.draft_input.clone()
                                        })
                                    } else {
                                        run_input.clone()
                                    };
                                    on_rep(
                                        &call_run,
                                        val.as_ref(),
                                        &tool_run,
                                        &agent_run,
                                        window,
                                        cx,
                                    );
                                })
                                .child(icon_replay(look.on_solid))
                                .child(if editing { "Run" } else { "Replay" }),
                        )
                });

                let detail_col = div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(detail_scroll)
                    .when_some(actions_row, |d, a| d.child(a));

                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .when(!narrow, |d| d.flex_row().gap(px(12.)))
                    .when(narrow, |d| d.flex_col().gap(px(10.)))
                    .child(calls_list)
                    .child(detail_col)
                    .into_any_element()
            };

            Some(
                div()
                    .id(ElementId::from((self.id.clone(), "calls-panel")))
                    .role(Role::Region)
                    .aria_label(format!("{} calls", tool.name))
                    .test_support()
                    .absolute()
                    .top(px(8.))
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .pt(px(4.))
                    .px(px(12.))
                    .pb(px(12.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .shadow(look.panel_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(panel_head)
                    .child(panel_body)
                    .into_any_element(),
            )
        });

        // --- Map stage ---
        let stage_el: AnyElement = if !narrow {
            let geom = wide_stage_geometry(catalog.len());
            let stage_h = if panel_el.is_some() {
                geom.map_h.max(320.0)
            } else {
                geom.map_h
            };

            #[derive(Clone, Copy)]
            struct ConnDesc {
                left: bool,
                top: f32,
                state: ToolAccessState,
            }
            let mut conns = Vec::with_capacity(catalog.len());
            for (i, (_, _, st)) in tool_entries.iter().enumerate() {
                if i < geom.left_count {
                    conns.push(ConnDesc {
                        left: true,
                        top: geom.left_tops[i],
                        state: *st,
                    });
                } else {
                    conns.push(ConnDesc {
                        left: false,
                        top: geom.right_tops[i - geom.left_count],
                        state: *st,
                    });
                }
            }

            let map_h = geom.map_h;
            let left_count = geom.left_count;
            let right_count = geom.right_count;
            let off_col = look.off;
            let used_col = look.used;
            let glint_col = look.glint;
            let card_col = look.card;

            let connectors_canvas = div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(map_h))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                            let w = f32::from(b.size.width).max(AGENT_W + 2.0 * TOOL_W + 20.0);
                            let cx_f = w * 0.5;
                            let cy_f = map_h * 0.5;

                            let stroke_seg =
                                |pts: &[(f32, f32)], col: Hsla, width: f32, window: &mut Window| {
                                    if pts.len() < 2 {
                                        return;
                                    }
                                    let mut pb = PathBuilder::stroke(px(width));
                                    pb.move_to(point(
                                        b.origin.x + px(pts[0].0),
                                        b.origin.y + px(pts[0].1),
                                    ));
                                    for &(x, y) in &pts[1..] {
                                        pb.line_to(point(b.origin.x + px(x), b.origin.y + px(y)));
                                    }
                                    if let Ok(path) = pb.build() {
                                        window.paint_path(path, col);
                                    }
                                };

                            // 1. Base dashed layer for every connector
                            for conn in &conns {
                                let d = if conn.left { TOOL_W } else { w - TOOL_W };
                                let f = if conn.left {
                                    cx_f - AGENT_W * 0.5
                                } else {
                                    cx_f + AGENT_W * 0.5
                                };
                                let p = conn.top + TOOL_H * 0.5;
                                let poly = build_connector_polyline(d, p, f, cy_f);
                                let total = poly.last().map_or(0.0, |pt| pt.2);
                                let mut s = 0.0f32;
                                while s < total {
                                    let dash = slice_polyline(&poly, s, (s + 4.0).min(total));
                                    stroke_seg(&dash, off_col, 1.5, window);
                                    s += 8.0;
                                }
                            }

                            // 2. Solid accessible layer + optional running glint shimmer
                            for conn in &conns {
                                if conn.state == ToolAccessState::Blocked {
                                    continue;
                                }
                                let d = if conn.left { TOOL_W } else { w - TOOL_W };
                                let f = if conn.left {
                                    cx_f - AGENT_W * 0.5
                                } else {
                                    cx_f + AGENT_W * 0.5
                                };
                                let p = conn.top + TOOL_H * 0.5;
                                let poly = build_connector_polyline(d, p, f, cy_f);
                                let raw_pts: Vec<(f32, f32)> =
                                    poly.iter().map(|&(x, y, _)| (x, y)).collect();
                                stroke_seg(&raw_pts, used_col, 1.5, window);
                                paint_circle(
                                    point(b.origin.x + px(d), b.origin.y + px(p)),
                                    px(0.75),
                                    used_col,
                                    window,
                                );

                                if conn.state == ToolAccessState::Running
                                    && let Some(phase) = glint_phase
                                {
                                    let total = poly.last().map_or(0.0, |pt| pt.2);
                                    let head = (phase * 1.4 - 0.2) * total;
                                    let seg = slice_polyline(&poly, head - total * 0.28, head);
                                    stroke_seg(&seg, glint_col, 2.2, window);
                                }
                            }

                            // 3. Joint circles on left & right sides of agent card
                            if left_count > 0 {
                                let any_left = conns
                                    .iter()
                                    .any(|c| c.left && c.state != ToolAccessState::Blocked);
                                let jcol = if any_left { used_col } else { off_col };
                                let center = point(
                                    b.origin.x + px(cx_f - AGENT_W * 0.5),
                                    b.origin.y + px(cy_f),
                                );
                                paint_circle(center, px(3.75), jcol, window);
                                paint_circle(center, px(2.25), card_col, window);
                            }
                            if right_count > 0 {
                                let any_right = conns
                                    .iter()
                                    .any(|c| !c.left && c.state != ToolAccessState::Blocked);
                                let jcol = if any_right { used_col } else { off_col };
                                let center = point(
                                    b.origin.x + px(cx_f + AGENT_W * 0.5),
                                    b.origin.y + px(cy_f),
                                );
                                paint_circle(center, px(3.75), jcol, window);
                                paint_circle(center, px(2.25), card_col, window);
                            }
                        },
                    )
                    .size_full(),
                );

            let stage_inner_w = (f32::from(measured_w) - 20.0).max(AGENT_W + 2.0 * TOOL_W);
            let agent_left = ((stage_inner_w - AGENT_W) * 0.5).max(0.0);

            let mut stage = div()
                .relative()
                .w_full()
                .h(px(stage_h))
                .child(connectors_canvas)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(agent_left))
                        .w(px(AGENT_W))
                        .h(px(map_h))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(agent_card_el),
                );

            for (i, (tool, grant, st)) in tool_entries.iter().enumerate() {
                let card = build_tool_card(i, tool, *grant, *st, true);
                if i < geom.left_count {
                    stage = stage.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(geom.left_tops[i]))
                            .child(card),
                    );
                } else {
                    stage = stage.child(
                        div()
                            .absolute()
                            .right_0()
                            .top(px(geom.right_tops[i - geom.left_count]))
                            .child(card),
                    );
                }
            }

            stage
                .when_some(panel_el, |d, p| d.child(p))
                .into_any_element()
        } else {
            // Narrow (< 540px): agent card stacked above auto-fill tool grid
            let stage_inner_w = (f32::from(measured_w) - 20.0).max(TOOL_W);
            let cols = (((stage_inner_w + 8.0) / (TOOL_W + 8.0)).floor() as usize).max(1);

            let mut grid = div().w_full().flex().flex_col().gap(px(8.));
            let mut idx = 0usize;
            while idx < tool_entries.len() {
                let mut row = div().w_full().flex().items_center().gap(px(8.));
                for col in 0..cols {
                    if let Some((tool, grant, st)) = tool_entries.get(idx + col) {
                        row = row.child(build_tool_card(idx + col, tool, *grant, *st, false));
                    } else {
                        row = row.child(div().flex_1().min_w_0());
                    }
                }
                grid = grid.child(row);
                idx += cols;
            }

            div()
                .relative()
                .w_full()
                .when(panel_el.is_some(), |d| d.min_h(px(460.)))
                .p(px(4.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(agent_card_el)
                .child(grid)
                .when_some(panel_el, |d, p| d.child(p))
                .into_any_element()
        };

        let body_el = div()
            .w_full()
            .pt(px(10.))
            .px(px(6.))
            .pb(px(6.))
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .gap(px(4.))
            .when_some(tabs_el, |d, t| d.child(t))
            .child(stage_el);

        let st_measure = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .test_support()
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(16.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_measure.update(cx, |s, _| s.measured_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(head_el)
            .child(body_el)
    }
}

fn render_agent_avatar(ag: &MapAgent, dim: Pixels, radius: Pixels, look: &Look) -> AnyElement {
    let avatar = ag
        .avatar
        .clone()
        .unwrap_or_else(|| AgentAvatar::Initials(initials_from_name(ag.name.as_ref()).into()));

    if let Some(image) = avatar_image(&avatar, look.dark) {
        div()
            .flex_none()
            .size(dim)
            .rounded(radius)
            .bg(look.fill)
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(ImageSource::Render(image))
                    .flex_none()
                    .size(dim * 0.68)
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element()
    } else {
        let ch = match avatar {
            AgentAvatar::Initials(s) => s,
            _ => initials_from_name(ag.name.as_ref()).into(),
        };
        div()
            .flex_none()
            .size(dim)
            .rounded(radius)
            .bg(look.fill)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(look.text)
            .child(ch)
            .into_any_element()
    }
}

fn render_tool_icon(icon: &ToolIcon, grayscale: bool, look: &Look) -> AnyElement {
    if let Some(image) = tool_icon_image(icon, look.dark, grayscale) {
        div()
            .flex_none()
            .size(px(16.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(ImageSource::Render(image))
                    .flex_none()
                    .size(px(13.))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element()
    } else {
        let ch = match icon {
            ToolIcon::Initial(s) => s.clone(),
            _ => "?".into(),
        };
        div()
            .flex_none()
            .size(px(16.))
            .rounded(px(4.))
            .bg(look.fill)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(look.text)
            .child(ch)
            .into_any_element()
    }
}

fn p_box(b: Bounds<Pixels>, x: f32, y: f32, vb: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / vb),
        b.origin.y + b.size.height * (y / vb),
    )
}

/// 16×16 hub-and-spoke icon for the header.
fn icon_hub_mark(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 16.0);
                    let spoke_col = Hsla {
                        a: color.a * 0.45,
                        ..color
                    };
                    let sw = b.size.width * (1.3 / 16.0);
                    for &(x, y) in &[(3.2, 4.2), (3.2, 11.8), (12.8, 4.2), (12.8, 11.8)] {
                        let mut pb = PathBuilder::stroke(sw);
                        pb.move_to(pt(8.0, 8.0));
                        pb.line_to(pt(x, y));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, spoke_col);
                        }
                        paint_circle(pt(x, y), b.size.width * (1.5 / 16.0), color, window);
                    }
                    paint_circle(pt(8.0, 8.0), b.size.width * (2.3 / 16.0), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_spinner(dim: Pixels, color: Hsla, angle: f32) -> AnyElement {
    div()
        .flex_none()
        .size(dim)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let cx = b.center().x;
                    let cy = b.center().y;
                    let r = b.size.width * 0.38;
                    let sw = b.size.width * 0.16;
                    let track_col = Hsla {
                        a: color.a * 0.25,
                        ..color
                    };
                    let steps = 20;
                    let mut track = PathBuilder::stroke(sw);
                    for i in 0..=steps {
                        let a = TAU * (i as f32 / steps as f32);
                        let p = point(cx + r * a.cos(), cy + r * a.sin());
                        if i == 0 {
                            track.move_to(p);
                        } else {
                            track.line_to(p);
                        }
                    }
                    if let Ok(p) = track.build() {
                        window.paint_path(p, track_col);
                    }
                    let mut arc = PathBuilder::stroke(sw);
                    let arc_steps = 12;
                    let a0 = angle - FRAC_PI_2;
                    let a1 = a0 + TAU * 0.32;
                    for i in 0..=arc_steps {
                        let a = a0 + (a1 - a0) * (i as f32 / arc_steps as f32);
                        let p = point(cx + r * a.cos(), cy + r * a.sin());
                        if i == 0 {
                            arc.move_to(p);
                        } else {
                            arc.line_to(p);
                        }
                    }
                    if let Ok(p) = arc.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_chevron_left(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 12.0));
                    pb.move_to(pt(7.6, 2.6));
                    pb.line_to(pt(4.2, 6.0));
                    pb.line_to(pt(7.6, 9.4));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 12.0));
                    pb.move_to(pt(2.6, 6.2));
                    pb.line_to(pt(5.0, 8.6));
                    pb.line_to(pt(9.5, 3.6));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_cross(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.4 / 12.0);
                    let mut a = PathBuilder::stroke(sw);
                    a.move_to(pt(3.2, 3.2));
                    a.line_to(pt(8.8, 8.8));
                    if let Ok(p) = a.build() {
                        window.paint_path(p, color);
                    }
                    let mut c = PathBuilder::stroke(sw);
                    c.move_to(pt(8.8, 3.2));
                    c.line_to(pt(3.2, 8.8));
                    if let Ok(p) = c.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_replay(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(11.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.35 / 12.0);
                    let mut arc = PathBuilder::stroke(sw);
                    let steps = 18;
                    let a0 = -2.2_f32;
                    let a1 = 2.4_f32;
                    for i in 0..=steps {
                        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
                        let p = pt(6.2 + 3.5 * a.cos(), 6.0 + 3.5 * a.sin());
                        if i == 0 {
                            arc.move_to(p);
                        } else {
                            arc.line_to(p);
                        }
                    }
                    if let Ok(p) = arc.build() {
                        window.paint_path(p, color);
                    }
                    let mut arrow = PathBuilder::stroke(sw);
                    arrow.move_to(pt(2.4, 2.2));
                    arrow.line_to(pt(2.4, 4.9));
                    arrow.line_to(pt(5.1, 4.9));
                    if let Ok(p) = arrow.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

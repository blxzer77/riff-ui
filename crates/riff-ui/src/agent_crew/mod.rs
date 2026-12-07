//! riff-uiux `AgentCrew`: multi-agent crew tree with header title or project
//! switcher popover, deterministic 3×3 pixel-grid avatars, branch-colored
//! orthogonal rounded connectors with junction dots, context meters, tool
//! badge trays, last handoffs, and interactive steering details popovers.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, BoxShadow, Context, CursorStyle, Element, ElementId,
    Entity, FocusHandle, Focusable as _, FontWeight, GlobalElementId, Hsla, ImageSource,
    InspectorElementId, InteractiveElement as _, IntoElement, KeyDownEvent, LayoutId, MouseButton,
    ObjectFit, ParentElement as _, PathBuilder, Pixels, Point, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription,
    TestSupportExt as _, Window, canvas, deferred, div, font, img, point, px, relative, size,
};

use crate::paint::{format_grouped, hex, paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    CARD_W, COL_GAP, DOT_RADIUS, ELBOW_RADIUS, ELBOW_RAIL_X, ELBOW_TARGET_Y, INDENT, LEVEL_TOP_GAP,
    Look, PROJ_POPOVER_W, STACK_GAP, STROKE_W, branch_color, brand_icon_spec, connector_stroke,
    rasterize_svg_icon,
};

/// Lifecycle state of an agent inside [`AgentCrew`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AgentCrewStatus {
    Active,
    Waiting,
    Paused,
    Done,
    Failed,
    #[default]
    Idle,
}

impl AgentCrewStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Working",
            Self::Waiting => "Needs you",
            Self::Paused => "Paused",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Idle => "Idle",
        }
    }

    pub fn from_str_id(id: &str) -> Option<Self> {
        match id {
            "active" => Some(Self::Active),
            "waiting" => Some(Self::Waiting),
            "paused" => Some(Self::Paused),
            "done" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            "idle" => Some(Self::Idle),
            _ => None,
        }
    }

    pub fn is_resting(self) -> bool {
        matches!(self, Self::Idle | Self::Done | Self::Paused)
    }
}

/// Visual tone for an agent's context window meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextTone {
    Normal,
    Warn,
    Danger,
}

/// Icon rendered inside a [`CrewTool`] tile or details chip.
#[derive(Clone, Debug, PartialEq)]
pub enum CrewToolIcon {
    Brand(SharedString),
    SvgPath {
        path: SharedString,
        color: Option<Hsla>,
    },
}

/// Tool attached to an agent node.
#[derive(Clone, Debug, PartialEq)]
pub struct CrewTool {
    pub name: SharedString,
    pub icon: Option<CrewToolIcon>,
}

impl CrewTool {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            icon: None,
        }
    }

    pub fn brand(name: impl Into<SharedString>, slug: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            icon: Some(CrewToolIcon::Brand(slug.into())),
        }
    }

    pub fn svg_path(
        name: impl Into<SharedString>,
        path: impl Into<SharedString>,
        color: Option<Hsla>,
    ) -> Self {
        Self {
            name: name.into(),
            icon: Some(CrewToolIcon::SvgPath {
                path: path.into(),
                color,
            }),
        }
    }
}

/// Optional custom avatar logo for an agent (falls back to deterministic 3×3 pixel grid).
#[derive(Clone)]
pub enum CrewAgentLogo {
    Brand(SharedString),
    SvgPath {
        path: SharedString,
        color: Option<Hsla>,
    },
    Image(ImageSource),
}

impl CrewAgentLogo {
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

/// Most recent handoff message received by an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrewHandoff {
    pub from: SharedString,
    pub text: SharedString,
}

impl CrewHandoff {
    pub fn new(from: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            from: from.into(),
            text: text.into(),
        }
    }
}

/// One agent node in [`AgentCrew`].
#[derive(Clone)]
pub struct CrewAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub status: AgentCrewStatus,
    pub activity: Option<SharedString>,
    pub task: Option<SharedString>,
    /// Context window utilization percentage (`0..=100`).
    pub context: Option<f32>,
    /// Context window capacity in tokens (e.g. `200_000`).
    pub context_limit: Option<u64>,
    pub cost: Option<f64>,
    pub tokens: Option<u64>,
    /// Start timestamp in epoch milliseconds.
    pub started: Option<i64>,
    /// End timestamp in epoch milliseconds.
    pub ended: Option<i64>,
    pub logo: Option<CrewAgentLogo>,
    pub tools: Vec<CrewTool>,
    pub handoff: Option<CrewHandoff>,
    pub children: Vec<CrewAgent>,
}

impl CrewAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            status: AgentCrewStatus::Idle,
            activity: None,
            task: None,
            context: None,
            context_limit: None,
            cost: None,
            tokens: None,
            started: None,
            ended: None,
            logo: None,
            tools: Vec::new(),
            handoff: None,
            children: Vec::new(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn status(mut self, status: AgentCrewStatus) -> Self {
        self.status = status;
        self
    }

    pub fn activity(mut self, activity: impl Into<SharedString>) -> Self {
        let a = activity.into();
        self.activity = (!a.is_empty()).then_some(a);
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        let t = task.into();
        self.task = (!t.is_empty()).then_some(t);
        self
    }

    pub fn context(mut self, pct: f32) -> Self {
        self.context = pct.is_finite().then_some(pct);
        self
    }

    pub fn context_limit(mut self, tokens: u64) -> Self {
        self.context_limit = (tokens > 0).then_some(tokens);
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = cost.is_finite().then_some(cost.max(0.0));
        self
    }

    pub fn tokens(mut self, tokens: u64) -> Self {
        self.tokens = Some(tokens);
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

    pub fn logo(mut self, logo: CrewAgentLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = CrewTool>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn handoff(mut self, handoff: CrewHandoff) -> Self {
        self.handoff = Some(handoff);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = CrewAgent>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    pub fn child(mut self, child: CrewAgent) -> Self {
        self.children.push(child);
        self
    }
}

/// One selectable project entry in the [`AgentCrew`] header switcher.
#[derive(Clone)]
pub struct AgentCrewProject {
    pub id: SharedString,
    pub name: SharedString,
    pub lead: CrewAgent,
}

impl AgentCrewProject {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        lead: CrewAgent,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            lead,
        }
    }
}

/// Steering command dispatched from an agent's details popover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CrewSteerAction {
    Pause,
    Resume,
    Stop,
    Approve,
    Decline,
    Retry,
    Message(String),
}

/// Deterministic overrides for stories and visual regression tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentCrewPin {
    pub open_agent: Option<SharedString>,
    pub open_projects: bool,
    pub freeze: Option<Duration>,
}

pub type CrewSteerHandler =
    Rc<dyn Fn(&CrewAgent, CrewSteerAction, &mut Window, &mut App) + 'static>;
pub type CrewProjectChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Formats USD cost matching upstream `agent-crew`:
/// `0 < c < 0.005 -> "<$0.01"`, `< 10 -> "$0.52"`, else grouped `"$15"` / `"$1,250"`.
pub fn format_cost(cost: f64) -> String {
    if !cost.is_finite() || cost <= 0.0 {
        return "$0.00".to_owned();
    }
    if cost < 0.005 {
        return "<$0.01".to_owned();
    }
    if cost < 10.0 {
        return format!("${cost:.2}");
    }
    format!("${}", format_grouped(cost.round() as u64))
}

/// Formats elapsed milliseconds matching upstream `agent-crew`:
/// `<60s -> "42s"`, `<60m -> "2m 05s"`, `<24h -> "1h 04m"`, `>=24h -> "3d 0h"`.
pub fn format_duration(ms: i64) -> String {
    let secs = (ms.max(0) as u64) / 1000;
    if secs < 60 {
        return format!("{secs}s");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m {:02}s", secs % 60);
    }
    let hours = mins / 60;
    if hours < 24 {
        format!("{hours}h {:02}m", mins % 60)
    } else {
        format!("{}d {}h", hours / 24, hours % 24)
    }
}

/// Formats token counts matching upstream `agent-crew`:
/// `>=1e6 -> "1.2M"` (trim `.0`), `>=1e3 -> "136k"`, else `"450"`.
pub fn format_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        let m = tokens as f64 / 1_000_000.0;
        let s = format!("{m:.1}");
        let trimmed = s.strip_suffix(".0").unwrap_or(&s);
        format!("{trimmed}M")
    } else if tokens >= 1_000 {
        format!("{}k", (tokens as f64 / 1_000.0).round() as u64)
    } else {
        tokens.to_string()
    }
}

/// Deterministic horizontally symmetric 3×3 pixel grid hash matching upstream `g(id)`.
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
        // Match JS float64 `(t * 1103515245 + 12345) >>> 0`.
        t = ((f64::from(t) * 1_103_515_245.0 + 12_345.0) as u64) as u32;
    }
    [true, false, true, false, true, false, true, false, true]
}

/// Clamps raw context percentage into `[0.0, 100.0]`, mapping non-finite values to `0.0`.
pub fn clamp_context_pct(pct: f32) -> f32 {
    if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

/// Classifies clamped context utilization into normal / orange (`>=80%`) / red (`>=95%`).
pub fn context_tone(pct: f32) -> ContextTone {
    let pct = clamp_context_pct(pct);
    if pct >= 95.0 {
        ContextTone::Danger
    } else if pct >= 80.0 {
        ContextTone::Warn
    } else {
        ContextTone::Normal
    }
}

/// Formats the context meter text (`"136k / 200k"` if `limit` is set, else `"38%"`).
pub fn format_context_label(pct: f32, limit: Option<u64>) -> String {
    let pct = clamp_context_pct(pct);
    if let Some(lim) = limit
        && lim > 0
    {
        let used = (lim as f64 * (f64::from(pct) / 100.0)).round() as u64;
        format!("{} / {}", format_tokens(used), format_tokens(lim))
    } else {
        format!("{}%", pct.round() as u32)
    }
}

pub(crate) fn subtree_depth(agent: &CrewAgent) -> usize {
    if agent.children.is_empty() {
        0
    } else {
        1 + agent.children.iter().map(subtree_depth).max().unwrap_or(0)
    }
}

pub(crate) fn wide_column_width(child: &CrewAgent) -> f32 {
    CARD_W + INDENT * (subtree_depth(child).max(1) as f32)
}

pub(crate) fn wide_min_width(lead: &CrewAgent) -> f32 {
    if lead.children.is_empty() {
        return CARD_W;
    }
    let sum: f32 = lead.children.iter().map(wide_column_width).sum();
    let gaps = (lead.children.len().saturating_sub(1) as f32) * COL_GAP;
    sum + gaps
}

pub(crate) fn is_wide_layout(container_w: f32, lead: &CrewAgent) -> bool {
    container_w >= wide_min_width(lead)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WideElbowGeom {
    pub start: (f32, f32),
    pub end: (f32, f32),
    pub mid_y: f32,
    pub radius: f32,
    pub straight: bool,
}

pub(crate) fn compute_wide_elbow(parent: Bounds<Pixels>, child: Bounds<Pixels>) -> WideElbowGeom {
    let px_c = parent.center().x.as_f32();
    let py_b = parent.bottom().as_f32();
    let cx_c = child.center().x.as_f32();
    let cy_t = child.top().as_f32();
    let mid_y = py_b + (cy_t - py_b) * 0.5;
    let dx = cx_c - px_c;
    if dx.abs() < 1.0 {
        return WideElbowGeom {
            start: (px_c, py_b),
            end: (cx_c, cy_t),
            mid_y,
            radius: 0.0,
            straight: true,
        };
    }
    let radius = ELBOW_RADIUS
        .min(dx.abs() * 0.5)
        .min((mid_y - py_b).max(0.0))
        .min((cy_t - mid_y).max(0.0));
    WideElbowGeom {
        start: (px_c, py_b),
        end: (cx_c, cy_t),
        mid_y,
        radius,
        straight: false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct IndentedElbowGeom {
    pub start: (f32, f32),
    pub end: (f32, f32),
    pub radius: f32,
}

pub(crate) fn compute_indented_elbow(
    parent: Bounds<Pixels>,
    child: Bounds<Pixels>,
) -> IndentedElbowGeom {
    let start_x = parent.left().as_f32() + ELBOW_RAIL_X;
    let start_y = parent.bottom().as_f32();
    let end_x = child.left().as_f32();
    let end_y = child.top().as_f32() + ELBOW_TARGET_Y;
    let dx = (end_x - start_x).max(0.0);
    let dy = (end_y - start_y).max(0.0);
    let radius = ELBOW_RADIUS.min(dx).min(dy);
    IndentedElbowGeom {
        start: (start_x, start_y),
        end: (end_x, end_y),
        radius,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CrewSummary {
    pub total: usize,
    pub working: usize,
    pub waiting: usize,
}

pub(crate) fn collect_summary(lead: &CrewAgent) -> CrewSummary {
    fn walk(node: &CrewAgent, out: &mut CrewSummary) {
        out.total += 1;
        match node.status {
            AgentCrewStatus::Active => out.working += 1,
            AgentCrewStatus::Waiting => out.waiting += 1,
            _ => {}
        }
        for child in &node.children {
            walk(child, out);
        }
    }
    let mut out = CrewSummary::default();
    walk(lead, &mut out);
    out
}

fn collect_dfs_ids(node: &CrewAgent, out: &mut Vec<SharedString>) {
    out.push(node.id.clone());
    for child in &node.children {
        collect_dfs_ids(child, out);
    }
}

fn find_agent<'a>(node: &'a CrewAgent, id: &str) -> Option<&'a CrewAgent> {
    if node.id.as_ref() == id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_agent(child, id) {
            return Some(found);
        }
    }
    None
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct IconCacheKey {
    path_hash: u64,
    color_rgba: u32,
    size_px: u32,
}

struct CrewState {
    initialized: bool,
    active_project: Option<SharedString>,
    proj_menu_open: bool,
    open_agent: Option<SharedString>,
    focused_agent: Option<SharedString>,
    messaging: bool,
    msg_input: Entity<InputState>,
    last_msg_placeholder: SharedString,
    on_steer: Option<CrewSteerHandler>,
    open_agent_snapshot: Option<CrewAgent>,
    card_bounds: RefCell<HashMap<SharedString, Bounds<Pixels>>>,
    icon_cache: HashMap<IconCacheKey, Arc<RenderImage>>,
    root_width: Cell<Pixels>,
    started: Instant,
    focus: FocusHandle,
    _msg_sub: Subscription,
}

impl CrewState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let msg_input = cx.new(|cx| {
            let mut inp = InputState::new(window, cx);
            inp.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some(SharedString::from("Message agent")))
                    .with_value_exposed(true),
            );
            inp
        });

        let _msg_sub = cx.subscribe_in(
            &msg_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.submit_message(window, cx);
                }
            },
        );

        Self {
            initialized: false,
            active_project: None,
            proj_menu_open: false,
            open_agent: None,
            focused_agent: None,
            messaging: false,
            msg_input,
            last_msg_placeholder: SharedString::default(),
            on_steer: None,
            open_agent_snapshot: None,
            card_bounds: RefCell::new(HashMap::new()),
            icon_cache: HashMap::new(),
            root_width: Cell::new(px(0.)),
            started: Instant::now(),
            focus: cx.focus_handle().tab_stop(true),
            _msg_sub,
        }
    }

    fn submit_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.msg_input.read(cx).value();
        let trimmed = raw.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        self.msg_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.messaging = false;
        self.open_agent = None;
        let agent = self.open_agent_snapshot.clone();
        let cb = self.on_steer.clone();
        self.focus.focus(window, cx);
        cx.notify();
        if let (Some(agent), Some(cb)) = (agent, cb) {
            cb(&agent, CrewSteerAction::Message(trimmed), window, cx);
        }
    }
}

/// Multi-agent crew hierarchy matching riff-uiux `AgentCrew`.
#[derive(IntoElement)]
pub struct AgentCrew {
    id: ElementId,
    lead: Option<CrewAgent>,
    projects: Vec<AgentCrewProject>,
    project: Option<SharedString>,
    default_project: Option<SharedString>,
    title: Option<SharedString>,
    now: Option<i64>,
    width: Option<Pixels>,
    on_steer: Option<CrewSteerHandler>,
    on_project_change: Option<CrewProjectChangeHandler>,
    pin: AgentCrewPin,
}

impl AgentCrew {
    pub fn new(id: impl Into<ElementId>, lead: CrewAgent) -> Self {
        Self {
            id: id.into(),
            lead: Some(lead),
            projects: Vec::new(),
            project: None,
            default_project: None,
            title: None,
            now: None,
            width: None,
            on_steer: None,
            on_project_change: None,
            pin: AgentCrewPin::default(),
        }
    }

    pub fn from_projects(
        id: impl Into<ElementId>,
        projects: impl IntoIterator<Item = AgentCrewProject>,
    ) -> Self {
        Self {
            id: id.into(),
            lead: None,
            projects: projects.into_iter().collect(),
            project: None,
            default_project: None,
            title: None,
            now: None,
            width: None,
            on_steer: None,
            on_project_change: None,
            pin: AgentCrewPin::default(),
        }
    }

    pub fn projects(mut self, projects: impl IntoIterator<Item = AgentCrewProject>) -> Self {
        self.projects = projects.into_iter().collect();
        self
    }

    pub fn project(mut self, project_id: impl Into<SharedString>) -> Self {
        self.project = Some(project_id.into());
        self
    }

    pub fn default_project(mut self, project_id: impl Into<SharedString>) -> Self {
        self.default_project = Some(project_id.into());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        self.title = (!t.is_empty()).then_some(t);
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

    pub fn on_steer(
        mut self,
        handler: impl Fn(&CrewAgent, CrewSteerAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_steer = Some(Rc::new(handler));
        self
    }

    pub fn on_project_change(
        mut self,
        handler: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_project_change = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: AgentCrewPin) -> Self {
        self.pin = pin;
        self
    }
}

#[derive(Clone)]
enum ConnectorEdge {
    WideBranch {
        parent: SharedString,
        child: SharedString,
        child_branch: usize,
        resting: bool,
    },
    IndentedElbow {
        parent: SharedString,
        child: SharedString,
        parent_branch: Option<usize>,
        child_branch: usize,
        resting: bool,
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
            paint_junction_dots(&map, &self.edges, &self.look, window);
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

fn paint_connectors(
    map: &HashMap<SharedString, Bounds<Pixels>>,
    edges: &[ConnectorEdge],
    look: &Look,
    window: &mut Window,
) {
    // Draw resting edges first so active strokes stay crisp over shared stems.
    for pass_active in [false, true] {
        for edge in edges {
            match edge {
                ConnectorEdge::WideBranch {
                    parent,
                    child,
                    child_branch,
                    resting,
                } => {
                    if (*resting) == pass_active {
                        continue;
                    }
                    let (Some(pb_rect), Some(cb_rect)) = (map.get(parent), map.get(child)) else {
                        continue;
                    };
                    let col = connector_stroke(
                        branch_color(Some(*child_branch), look),
                        look.card,
                        *resting,
                    );
                    let geom = compute_wide_elbow(*pb_rect, *cb_rect);
                    let mut path = PathBuilder::stroke(px(STROKE_W));
                    path.move_to(point(px(geom.start.0), px(geom.start.1)));
                    if geom.straight {
                        path.line_to(point(px(geom.end.0), px(geom.end.1)));
                    } else {
                        let r = geom.radius;
                        let dir = (geom.end.0 - geom.start.0).signum();
                        path.line_to(point(px(geom.start.0), px(geom.mid_y - r)));
                        if dir > 0.0 {
                            push_quarter_arc(
                                &mut path,
                                point(px(geom.start.0 + r), px(geom.mid_y - r)),
                                r,
                                PI,
                                FRAC_PI_2,
                            );
                            path.line_to(point(px(geom.end.0 - r), px(geom.mid_y)));
                            push_quarter_arc(
                                &mut path,
                                point(px(geom.end.0 - r), px(geom.mid_y + r)),
                                r,
                                -FRAC_PI_2,
                                0.0,
                            );
                        } else {
                            push_quarter_arc(
                                &mut path,
                                point(px(geom.start.0 - r), px(geom.mid_y - r)),
                                r,
                                0.0,
                                FRAC_PI_2,
                            );
                            path.line_to(point(px(geom.end.0 + r), px(geom.mid_y)));
                            push_quarter_arc(
                                &mut path,
                                point(px(geom.end.0 + r), px(geom.mid_y + r)),
                                r,
                                -FRAC_PI_2,
                                -PI,
                            );
                        }
                        path.line_to(point(px(geom.end.0), px(geom.end.1)));
                    }
                    if let Ok(built) = path.build() {
                        window.paint_path(built, col);
                    }
                }
                ConnectorEdge::IndentedElbow {
                    parent,
                    child,
                    child_branch,
                    resting,
                    ..
                } => {
                    if (*resting) == pass_active {
                        continue;
                    }
                    let (Some(pb_rect), Some(cb_rect)) = (map.get(parent), map.get(child)) else {
                        continue;
                    };
                    let col = connector_stroke(
                        branch_color(Some(*child_branch), look),
                        look.card,
                        *resting,
                    );
                    let geom = compute_indented_elbow(*pb_rect, *cb_rect);
                    let mut path = PathBuilder::stroke(px(STROKE_W));
                    path.move_to(point(px(geom.start.0), px(geom.start.1)));
                    path.line_to(point(px(geom.start.0), px(geom.end.1 - geom.radius)));
                    if geom.radius > 0.5 {
                        push_quarter_arc(
                            &mut path,
                            point(px(geom.start.0 + geom.radius), px(geom.end.1 - geom.radius)),
                            geom.radius,
                            PI,
                            FRAC_PI_2,
                        );
                    }
                    path.line_to(point(px(geom.end.0), px(geom.end.1)));
                    if let Ok(built) = path.build() {
                        window.paint_path(built, col);
                    }
                }
            }
        }
    }
}

fn paint_dot(center: Point<Pixels>, stroke: Hsla, fill: Hsla, window: &mut Window) {
    paint_circle(center, px(DOT_RADIUS + STROKE_W * 0.5), stroke, window);
    paint_circle(
        center,
        px((DOT_RADIUS - STROKE_W * 0.5).max(1.2)),
        fill,
        window,
    );
}

fn paint_junction_dots(
    map: &HashMap<SharedString, Bounds<Pixels>>,
    edges: &[ConnectorEdge],
    look: &Look,
    window: &mut Window,
) {
    // Deduplicate parent departure dots: key -> (point, branch_index, any_active)
    type ParentDotMap = HashMap<(SharedString, bool), (Point<Pixels>, Option<usize>, bool)>;
    let mut parent_dots: ParentDotMap = HashMap::new();
    let mut child_dots: Vec<(Point<Pixels>, Hsla)> = Vec::with_capacity(edges.len());

    for edge in edges {
        match edge {
            ConnectorEdge::WideBranch {
                parent,
                child,
                child_branch,
                resting,
            } => {
                if let Some(pb) = map.get(parent) {
                    let pt = point(pb.center().x, pb.bottom());
                    let entry = parent_dots
                        .entry((parent.clone(), true))
                        .or_insert((pt, None, false));
                    if !*resting {
                        entry.2 = true;
                    }
                }
                if let Some(cb) = map.get(child) {
                    let stroke = connector_stroke(
                        branch_color(Some(*child_branch), look),
                        look.card,
                        *resting,
                    );
                    child_dots.push((point(cb.center().x, cb.top()), stroke));
                }
            }
            ConnectorEdge::IndentedElbow {
                parent,
                child,
                parent_branch,
                child_branch,
                resting,
            } => {
                if let Some(pb) = map.get(parent) {
                    let pt = point(pb.left() + px(ELBOW_RAIL_X), pb.bottom());
                    let entry = parent_dots.entry((parent.clone(), false)).or_insert((
                        pt,
                        *parent_branch,
                        false,
                    ));
                    if !*resting {
                        entry.2 = true;
                    }
                }
                if let Some(cb) = map.get(child) {
                    let stroke = connector_stroke(
                        branch_color(Some(*child_branch), look),
                        look.card,
                        *resting,
                    );
                    child_dots.push((point(cb.left(), cb.top() + px(ELBOW_TARGET_Y)), stroke));
                }
            }
        }
    }

    for (center, branch_idx, any_active) in parent_dots.into_values() {
        let stroke = connector_stroke(branch_color(branch_idx, look), look.card, !any_active);
        paint_dot(center, stroke, look.dot, window);
    }
    for (center, stroke) in child_dots {
        paint_dot(center, stroke, look.dot, window);
    }
}

fn folder_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(pt(2.0, 4.5));
                    pb.line_to(pt(6.2, 4.5));
                    pb.line_to(pt(7.6, 6.2));
                    pb.line_to(pt(14.0, 6.2));
                    pb.line_to(pt(14.0, 12.8));
                    pb.line_to(pt(2.0, 12.8));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn chevron_icon(color: Hsla, open: bool) -> AnyElement {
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
                    let mut pb = PathBuilder::stroke(px(1.5));
                    if open {
                        pb.move_to(pt(3.0, 7.5));
                        pb.line_to(pt(6.0, 4.5));
                        pb.line_to(pt(9.0, 7.5));
                    } else {
                        pb.move_to(pt(3.0, 4.5));
                        pb.line_to(pt(6.0, 7.5));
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

fn check_icon(color: Hsla, size_px: Pixels) -> AnyElement {
    div()
        .flex_none()
        .size(size_px)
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
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(pt(2.4, 6.2));
                    pb.line_to(pt(4.9, 8.8));
                    pb.line_to(pt(9.6, 3.4));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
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

fn handoff_icon(color: Hsla) -> AnyElement {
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
                    let mut stem = PathBuilder::stroke(px(1.3));
                    stem.move_to(pt(9.5, 3.2));
                    stem.line_to(pt(9.5, 6.8));
                    stem.line_to(pt(2.8, 6.8));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, color);
                    }
                    let mut head = PathBuilder::stroke(px(1.3));
                    head.move_to(pt(5.0, 4.6));
                    head.line_to(pt(2.8, 6.8));
                    head.line_to(pt(5.0, 9.0));
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn send_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(13.))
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
                    let mut stem = PathBuilder::stroke(px(1.6));
                    stem.move_to(pt(6.0, 9.5));
                    stem.line_to(pt(6.0, 2.8));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, color);
                    }
                    let mut head = PathBuilder::stroke(px(1.6));
                    head.move_to(pt(3.2, 5.4));
                    head.line_to(pt(6.0, 2.6));
                    head.line_to(pt(8.8, 5.4));
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn status_glyph(status: AgentCrewStatus, color: Hsla, spin_angle: f32) -> AnyElement {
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
                        AgentCrewStatus::Active => {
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
                        AgentCrewStatus::Waiting => {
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
                        AgentCrewStatus::Done => {
                            let mut pb = PathBuilder::stroke(px(1.6 * s));
                            pb.move_to(pt(2.5, 6.3));
                            pb.line_to(pt(5.0, 8.8));
                            pb.line_to(pt(9.6, 3.6));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        AgentCrewStatus::Failed => {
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
                        AgentCrewStatus::Paused => {
                            let mut b1 = PathBuilder::stroke(px(1.7 * s));
                            b1.move_to(pt(4.3, 3.0));
                            b1.line_to(pt(4.3, 9.0));
                            if let Ok(p) = b1.build() {
                                window.paint_path(p, color);
                            }
                            let mut b2 = PathBuilder::stroke(px(1.7 * s));
                            b2.move_to(pt(7.7, 3.0));
                            b2.line_to(pt(7.7, 9.0));
                            if let Ok(p) = b2.build() {
                                window.paint_path(p, color);
                            }
                        }
                        AgentCrewStatus::Idle => {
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
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn pixel_grid_avatar(id: &str, color: Hsla) -> AnyElement {
    let grid = pixel_pattern(id);
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let dot = 3.0f32;
                    let step = 4.5f32; // 3px dot + 1.5px gap
                    for row in 0..3 {
                        for col in 0..3 {
                            if grid[row * 3 + col] {
                                let rect = Bounds::new(
                                    point(
                                        b.origin.x + px(col as f32 * step),
                                        b.origin.y + px(row as f32 * step),
                                    ),
                                    size(px(dot), px(dot)),
                                );
                                paint_rounded(rect, px(0.75), color, window);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn monogram_initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "T".to_owned())
}

struct RenderCtx {
    root_id: ElementId,
    state: Entity<CrewState>,
    focus: FocusHandle,
    look: Look,
    tnum_font: gpui_kit::Font,
    now_ms: i64,
    spin_angle: f32,
    scale_factor: f32,
    viewport_h: Pixels,
    open_agent: Option<SharedString>,
    focused_agent: Option<SharedString>,
    root_focused: bool,
    messaging: bool,
    msg_input: Entity<InputState>,
    msg_draft_non_empty: bool,
    msg_input_focused: bool,
    on_steer: Option<CrewSteerHandler>,
    bounds_map: Rc<RefCell<HashMap<SharedString, Bounds<Pixels>>>>,
}

impl RenderCtx {
    fn status_colors(&self, status: AgentCrewStatus) -> (Hsla, Hsla) {
        match status {
            AgentCrewStatus::Active => (self.look.brand_bg, self.look.brand_fg),
            AgentCrewStatus::Waiting => (self.look.warn_bg, self.look.warn_fg),
            AgentCrewStatus::Done => (self.look.ok_bg, self.look.ok_fg),
            AgentCrewStatus::Failed => (self.look.danger_bg, self.look.danger_fg),
            AgentCrewStatus::Paused | AgentCrewStatus::Idle => (self.look.fill, self.look.muted),
        }
    }

    fn cached_svg_icon(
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

    fn resolve_brand_image(
        &self,
        slug: &str,
        logical_px: f32,
        cx: &mut App,
    ) -> Option<Arc<RenderImage>> {
        let spec = brand_icon_spec(slug)?;
        let col = if self.look.dark {
            spec.dark_color.map(hex).unwrap_or(self.look.ink)
        } else {
            spec.light_color.map(hex).unwrap_or(self.look.ink)
        };
        self.cached_svg_icon(spec.path, col, logical_px, cx)
    }

    fn render_tool_glyph(&self, tool: &CrewTool, size_px: f32, cx: &mut App) -> AnyElement {
        let image = match &tool.icon {
            Some(CrewToolIcon::Brand(slug)) => self.resolve_brand_image(slug, size_px, cx),
            Some(CrewToolIcon::SvgPath { path, color }) => {
                self.cached_svg_icon(path, color.unwrap_or(self.look.ink), size_px, cx)
            }
            None => None,
        };
        if let Some(im) = image {
            img(im)
                .flex_none()
                .size(px(size_px))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else {
            div()
                .flex_none()
                .text_size(px((size_px - 1.0).max(8.5)))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(self.look.text)
                .child(monogram_initial(&tool.name))
                .into_any_element()
        }
    }

    fn render_avatar(&self, agent: &CrewAgent, accent: Hsla, cx: &mut App) -> AnyElement {
        let inner: AnyElement = match &agent.logo {
            Some(CrewAgentLogo::Image(src)) => img(src.clone())
                .flex_none()
                .size(px(16.))
                .rounded(px(4.))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            Some(CrewAgentLogo::Brand(slug)) => self
                .resolve_brand_image(slug, 14.0, cx)
                .map(|im| {
                    img(im)
                        .flex_none()
                        .size(px(14.))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element()
                })
                .unwrap_or_else(|| pixel_grid_avatar(&agent.id, accent)),
            Some(CrewAgentLogo::SvgPath { path, color }) => self
                .cached_svg_icon(path, color.unwrap_or(accent), 14.0, cx)
                .map(|im| {
                    img(im)
                        .flex_none()
                        .size(px(14.))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element()
                })
                .unwrap_or_else(|| pixel_grid_avatar(&agent.id, accent)),
            None => pixel_grid_avatar(&agent.id, accent),
        };

        div()
            .flex_none()
            .size(px(24.))
            .rounded(px(8.))
            .bg(self.look.card)
            .border_1()
            .border_color(self.look.line)
            .shadow(self.look.avatar_shadow.clone())
            .flex()
            .items_center()
            .justify_center()
            .child(inner)
            .into_any_element()
    }

    fn render_details_popover(&self, agent: &CrewAgent, cx: &mut App) -> AnyElement {
        let st_close = self.state.clone();
        let focus_close = self.focus.clone();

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
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.5))
                    .line_height(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.look.ink)
                    .child(agent.name.clone()),
            )
            .child(
                div()
                    .id(ElementId::from((
                        self.root_id.clone(),
                        format!("close-{}", agent.id),
                    )))
                    .role(Role::Button)
                    .aria_label("Close details")
                    .test_support()
                    .flex_none()
                    .size(px(22.))
                    .rounded(px(6.))
                    .hover({
                        let fill = self.look.fill;
                        move |s| s.bg(fill)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        st_close.update(cx, |s, cx| {
                            s.open_agent = None;
                            s.messaging = false;
                            cx.notify();
                        });
                        focus_close.focus(window, cx);
                    })
                    .child(close_icon(self.look.muted)),
            );

        let task_text = agent.task.clone().or_else(|| agent.activity.clone());
        let task_el = task_text.map(|t| {
            div()
                .w_full()
                .max_h(px(51.))
                .overflow_hidden()
                .text_size(px(12.5))
                .line_height(px(17.))
                .text_color(self.look.text)
                .child(t)
        });

        let model_chip = agent.model.clone().map(|m| {
            div().w_full().flex().items_center().child(
                div()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded_full()
                    .bg(self.look.tag)
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(self.look.text)
                    .whitespace_nowrap()
                    .child(m),
            )
        });

        let has_usage = agent.started.is_some() || agent.cost.is_some() || agent.tokens.is_some();
        let usage_dl = has_usage.then(|| {
            let time_label = if agent.status == AgentCrewStatus::Active && agent.ended.is_none() {
                "Running"
            } else {
                "Time"
            };
            let time_val = agent
                .started
                .map(|s| {
                    let end = agent.ended.unwrap_or(self.now_ms);
                    format_duration(end.saturating_sub(s))
                })
                .unwrap_or_else(|| "—".to_owned());
            let cost_val = agent
                .cost
                .map(format_cost)
                .unwrap_or_else(|| "—".to_owned());
            let tokens_val = agent
                .tokens
                .map(format_tokens)
                .unwrap_or_else(|| "—".to_owned());

            let col = |dt: &'static str, dd: String| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(self.look.muted)
                            .child(dt),
                    )
                    .child(
                        div()
                            .font(self.tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(self.look.ink)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(dd),
                    )
            };

            div()
                .w_full()
                .py(px(8.))
                .border_t_1()
                .border_b_1()
                .border_color(self.look.line)
                .flex()
                .items_start()
                .gap(px(8.))
                .child(col(time_label, time_val))
                .child(col("Cost", cost_val))
                .child(col("Tokens", tokens_val))
        });

        let tools_chips = (!agent.tools.is_empty()).then(|| {
            let mut wrap = div().w_full().flex().flex_wrap().gap(px(4.));
            for tool in &agent.tools {
                wrap = wrap.child(
                    div()
                        .h(px(22.))
                        .px(px(6.))
                        .rounded(px(6.))
                        .bg(self.look.tag)
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(self.render_tool_glyph(tool, 11.0, cx))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .text_color(self.look.text)
                                .whitespace_nowrap()
                                .child(tool.name.clone()),
                        ),
                );
            }
            wrap
        });

        let handoff_el = agent.handoff.as_ref().map(|h| {
            div()
                .w_full()
                .p(px(8.))
                .rounded(px(6.))
                .bg(self.look.tag)
                .flex()
                .items_start()
                .gap(px(6.))
                .child(
                    div()
                        .mt(px(2.))
                        .flex_none()
                        .child(handoff_icon(self.look.muted)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(self.look.ink)
                                .child(h.from.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .text_color(self.look.text)
                                .child(h.text.clone()),
                        ),
                )
        });

        let actions_el: AnyElement = if self.messaging {
            let st_esc = self.state.clone();
            let st_send = self.state.clone();
            let focus_esc = self.focus.clone();
            let inp_focus = self.msg_input.clone();
            let can_send = self.msg_draft_non_empty;

            div()
                .w_full()
                .pt(px(2.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(28.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .bg(self.look.card)
                        .border_1()
                        .border_color(if self.msg_input_focused {
                            self.look.focus
                        } else {
                            self.look.line
                        })
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(self.look.ink)
                        .cursor_text()
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            cx.stop_propagation();
                            inp_focus.update(cx, |inp, cx| inp.focus(window, cx));
                        })
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.key == "escape" && !ev.keystroke.modifiers.modified() {
                                cx.stop_propagation();
                                st_esc.update(cx, |s, cx| {
                                    s.messaging = false;
                                    cx.notify();
                                });
                                focus_esc.focus(window, cx);
                            }
                        })
                        .child(Input::new(&self.msg_input)),
                )
                .child(
                    div()
                        .id(ElementId::from((
                            self.root_id.clone(),
                            format!("act-send-{}", agent.id),
                        )))
                        .role(Role::Button)
                        .aria_label(format!("Send message to {}", agent.name))
                        .test_support()
                        .flex_none()
                        .size(px(28.))
                        .rounded(px(6.))
                        .bg(self.look.primary_bg)
                        .opacity(if can_send { 1.0 } else { 0.45 })
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(if can_send {
                            CursorStyle::PointingHand
                        } else {
                            CursorStyle::Arrow
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            st_send.update(cx, |s, cx| s.submit_message(window, cx));
                        })
                        .child(send_icon(self.look.primary_fg)),
                )
                .into_any_element()
        } else {
            let st_msg = self.state.clone();
            let msg_inp = self.msg_input.clone();
            let fill_hov = self.look.fill;

            let msg_btn = div()
                .id(ElementId::from((
                    self.root_id.clone(),
                    format!("act-msg-{}", agent.id),
                )))
                .role(Role::Button)
                .aria_label(format!("Message {}", agent.name))
                .test_support()
                .h(px(26.))
                .px(px(8.))
                .rounded(px(6.))
                .bg(self.look.card)
                .border_1()
                .border_color(self.look.line)
                .hover(move |s| s.bg(fill_hov))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(self.look.ink)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    st_msg.update(cx, |s, cx| {
                        s.messaging = true;
                        cx.notify();
                    });
                    msg_inp.update(cx, |inp, cx| {
                        inp.set_value("", window, cx);
                        inp.focus(window, cx);
                    });
                })
                .child("Message");

            let steer_btn = |key_suffix: &'static str,
                             label: &'static str,
                             action: CrewSteerAction,
                             primary: bool| {
                let st_act = self.state.clone();
                let focus_act = self.focus.clone();
                let ag_clone = agent.clone();
                let cb = self.on_steer.clone();
                let fill_hov = self.look.fill;

                div()
                    .id(ElementId::from((
                        self.root_id.clone(),
                        format!("act-{key_suffix}-{}", agent.id),
                    )))
                    .role(Role::Button)
                    .aria_label(label)
                    .test_support()
                    .h(px(26.))
                    .px(px(if primary { 9. } else { 8. }))
                    .rounded(px(6.))
                    .when(primary, |d| {
                        d.bg(self.look.primary_bg).text_color(self.look.primary_fg)
                    })
                    .when(!primary, |d| {
                        d.bg(self.look.card)
                            .border_1()
                            .border_color(self.look.line)
                            .hover(move |s| s.bg(fill_hov))
                            .text_color(self.look.ink)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        st_act.update(cx, |s, cx| {
                            s.open_agent = None;
                            s.messaging = false;
                            cx.notify();
                        });
                        focus_act.focus(window, cx);
                        if let Some(f) = &cb {
                            f(&ag_clone, action.clone(), window, cx);
                        }
                    })
                    .child(label)
            };

            let mut right_group = div().ml_auto().flex().items_center().gap(px(6.));
            match agent.status {
                AgentCrewStatus::Active => {
                    right_group = right_group
                        .child(steer_btn("pause", "Pause", CrewSteerAction::Pause, false))
                        .child(steer_btn("stop", "Stop", CrewSteerAction::Stop, false));
                }
                AgentCrewStatus::Paused => {
                    right_group = right_group
                        .child(steer_btn("stop", "Stop", CrewSteerAction::Stop, false))
                        .child(steer_btn("resume", "Resume", CrewSteerAction::Resume, true));
                }
                AgentCrewStatus::Waiting => {
                    right_group = right_group
                        .child(steer_btn(
                            "decline",
                            "Decline",
                            CrewSteerAction::Decline,
                            false,
                        ))
                        .child(steer_btn(
                            "approve",
                            "Approve",
                            CrewSteerAction::Approve,
                            true,
                        ));
                }
                AgentCrewStatus::Failed => {
                    right_group = right_group.child(steer_btn(
                        "retry",
                        "Retry",
                        CrewSteerAction::Retry,
                        true,
                    ));
                }
                AgentCrewStatus::Done | AgentCrewStatus::Idle => {}
            }

            div()
                .w_full()
                .pt(px(2.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .child(msg_btn)
                .child(right_group)
                .into_any_element()
        };

        div()
            .id(ElementId::from((
                self.root_id.clone(),
                format!("details-{}", agent.id),
            )))
            .role(Role::Dialog)
            .aria_label(format!("{} details", agent.name))
            .test_support()
            .w_full()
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
            .when_some(task_el, |d, el| d.child(el))
            .when_some(model_chip, |d, el| d.child(el))
            .when_some(usage_dl, |d, el| d.child(el))
            .when_some(tools_chips, |d, el| d.child(el))
            .when_some(handoff_el, |d, el| d.child(el))
            .child(actions_el)
            .into_any_element()
    }

    fn render_node(
        &self,
        agent: &CrewAgent,
        depth: usize,
        branch_index: Option<usize>,
        fixed_width: Option<Pixels>,
        cx: &mut App,
    ) -> AnyElement {
        let is_small = depth >= 2;
        let accent = branch_color(branch_index, &self.look);
        let is_open = self.open_agent.as_ref() == Some(&agent.id);
        let is_kb_focused = self.root_focused && self.focused_agent.as_ref() == Some(&agent.id);

        let (pill_bg, pill_fg) = self.status_colors(agent.status);
        let status_pill: AnyElement = if is_small {
            div()
                .flex_none()
                .size(px(20.))
                .rounded_full()
                .bg(pill_bg)
                .flex()
                .items_center()
                .justify_center()
                .child(status_glyph(agent.status, pill_fg, self.spin_angle))
                .into_any_element()
        } else {
            div()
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
                .child(status_glyph(agent.status, pill_fg, self.spin_angle))
                .child(agent.status.label())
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
                    .line_height(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.look.ink)
                    .child(agent.name.clone()),
            )
            .when(!is_small, |d| {
                d.when_some(agent.model.clone(), |d, model| {
                    d.child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .text_color(self.look.muted)
                            .child(model),
                    )
                })
            });

        let top_row = div()
            .w_full()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(self.render_avatar(agent, accent, cx))
            .child(name_col)
            .child(status_pill);

        let activity_el = agent.activity.clone().map(|act| {
            let act_color = match agent.status {
                AgentCrewStatus::Waiting => self.look.warn_fg,
                AgentCrewStatus::Failed => self.look.danger_fg,
                _ => self.look.text,
            };
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.5))
                .line_height(px(17.))
                .text_color(act_color)
                .child(act)
        });

        let context_el = agent.context.map(|raw_pct| {
            let pct = clamp_context_pct(raw_pct);
            let tone = context_tone(pct);
            let bar_color = match tone {
                ContextTone::Normal => accent,
                ContextTone::Warn => self.look.orange,
                ContextTone::Danger => self.look.red,
            };
            let label_color = match tone {
                ContextTone::Normal => self.look.muted,
                ContextTone::Warn | ContextTone::Danger => self.look.warn_fg,
            };
            let label = format_context_label(pct, agent.context_limit);
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .h(px(3.))
                        .rounded(px(2.))
                        .bg(self.look.fill)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(pct / 100.0))
                                .rounded(px(2.))
                                .bg(bar_color),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .font(self.tnum_font.clone())
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(label_color)
                        .whitespace_nowrap()
                        .child(label),
                )
        });

        let mut card_shadows = self.look.card_shadow.clone();
        if is_open {
            card_shadows.push(BoxShadow {
                color: accent,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.5),
                inset: false,
            });
        } else if is_kb_focused {
            card_shadows.push(BoxShadow {
                color: self.look.focus,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.0),
                inset: false,
            });
        }

        let inner_card = div()
            .w_full()
            .pt(px(9.))
            .px(px(10.))
            .pb(px(10.))
            .rounded((self.look.radius_lg - px(4.)).max(px(4.)))
            .bg(self.look.card)
            .shadow(card_shadows)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(top_row)
            .when_some(activity_el, |d, el| d.child(el))
            .when_some(context_el, |d, el| d.child(el));

        let show_footer = !is_small && (!agent.tools.is_empty() || agent.handoff.is_some());
        let footer_el = show_footer.then(|| {
            let tools_strip = (!agent.tools.is_empty()).then(|| {
                let total = agent.tools.len();
                let show = if total > 4 { 3 } else { total };
                let overflow = total.saturating_sub(show);
                let mut strip = div().flex_none().flex().items_center();
                for (i, tool) in agent.tools.iter().take(show).enumerate() {
                    strip = strip.child(
                        div()
                            .flex_none()
                            .size(px(17.))
                            .rounded(px(5.))
                            .bg(self.look.card)
                            .border_1()
                            .border_color(self.look.line)
                            .when(i > 0, |d| d.ml(px(-5.)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.render_tool_glyph(tool, 10.0, cx)),
                    );
                }
                if overflow > 0 {
                    strip = strip.child(
                        div()
                            .flex_none()
                            .h(px(17.))
                            .px(px(4.))
                            .rounded(px(5.))
                            .bg(self.look.card)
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

            let handoff_strip = agent.handoff.as_ref().map(|h| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .overflow_hidden()
                    .child(handoff_icon(self.look.muted))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(self.look.ink)
                            .whitespace_nowrap()
                            .child(h.from.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .text_color(self.look.muted)
                            .child(h.text.clone()),
                    )
            });

            div()
                .w_full()
                .h(px(28.))
                .pt(px(2.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .overflow_hidden()
                .when_some(tools_strip, |d, el| d.child(el))
                .when_some(handoff_strip, |d, el| d.child(el))
        });

        let popover_el = is_open.then(|| {
            let place_above = self
                .state
                .read(cx)
                .card_bounds
                .borrow()
                .get(&agent.id)
                .is_some_and(|b| b.bottom() + px(260.) > self.viewport_h && b.top() > px(260.));
            let pop = self.render_details_popover(agent, cx);
            let positioned = if place_above {
                div()
                    .absolute()
                    .bottom_full()
                    .mb(px(6.))
                    .left_0()
                    .w_full()
                    .child(pop)
            } else {
                div()
                    .absolute()
                    .top_full()
                    .mt(px(6.))
                    .left_0()
                    .w_full()
                    .child(pop)
            };
            deferred(positioned).with_priority(30)
        });

        let bmap = self.bounds_map.clone();
        let st_bounds = self.state.clone();
        let probe_id = agent.id.clone();
        let bounds_probe = canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                bmap.borrow_mut().insert(probe_id.clone(), bounds);
                st_bounds
                    .read(cx)
                    .card_bounds
                    .borrow_mut()
                    .insert(probe_id.clone(), bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let st_click = self.state.clone();
        let focus_click = self.focus.clone();
        let aid_click = agent.id.clone();
        let msg_inp_reset = self.msg_input.clone();

        div()
            .id(ElementId::from((
                self.root_id.clone(),
                format!("node-{}", agent.id),
            )))
            .role(Role::TreeItem)
            .aria_label(agent.name.clone())
            .test_support()
            .relative()
            .when_some(fixed_width, |d, w| d.flex_none().w(w))
            .when(fixed_width.is_none(), |d| d.w_full())
            .p(px(4.))
            .rounded(self.look.radius_lg)
            .bg(self.look.tray)
            .cursor(CursorStyle::PointingHand)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                st_click.update(cx, |s, cx| {
                    s.proj_menu_open = false;
                    s.focused_agent = Some(aid_click.clone());
                    if s.open_agent.as_ref() == Some(&aid_click) {
                        s.open_agent = None;
                        s.messaging = false;
                    } else {
                        s.open_agent = Some(aid_click.clone());
                        s.messaging = false;
                    }
                    cx.notify();
                });
                msg_inp_reset.update(cx, |inp, cx| inp.set_value("", window, cx));
                focus_click.focus(window, cx);
            })
            .child(bounds_probe)
            .child(inner_card)
            .when_some(footer_el, |d, el| d.child(el))
            .when_some(popover_el, |d, el| d.child(el))
            .into_any_element()
    }

    fn render_indented_subtree(
        &self,
        agent: &CrewAgent,
        depth: usize,
        branch_index: Option<usize>,
        fixed_card_w: Option<Pixels>,
        edges: &mut Vec<ConnectorEdge>,
        cx: &mut App,
    ) -> AnyElement {
        let mut col = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(STACK_GAP))
            .child(self.render_node(agent, depth, branch_index, fixed_card_w, cx));

        if !agent.children.is_empty() {
            let mut wrap = div()
                .w_full()
                .pl(px(INDENT))
                .flex()
                .flex_col()
                .gap(px(STACK_GAP));
            for (idx, child) in agent.children.iter().enumerate() {
                let child_branch = branch_index.unwrap_or(idx);
                edges.push(ConnectorEdge::IndentedElbow {
                    parent: agent.id.clone(),
                    child: child.id.clone(),
                    parent_branch: branch_index,
                    child_branch,
                    resting: child.status.is_resting(),
                });
                wrap = wrap.child(self.render_indented_subtree(
                    child,
                    depth + 1,
                    Some(child_branch),
                    fixed_card_w,
                    edges,
                    cx,
                ));
            }
            col = col.child(wrap);
        }

        col.into_any_element()
    }
}

impl RenderOnce for AgentCrew {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let projects = self.projects;
        let fallback_lead = self.lead;
        let controlled_project = self.project;
        let default_project = self.default_project;
        let title = self.title;
        let now_opt = self.now;
        let explicit_width = self.width;
        let on_steer = self.on_steer;
        let on_project_change = self.on_project_change;
        let pin = self.pin;

        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();

        let state =
            window.use_keyed_state(ElementId::from((id.clone(), "state")), cx, CrewState::new);

        state.update(cx, |s, _| {
            if !s.initialized {
                s.initialized = true;
                s.active_project = default_project
                    .clone()
                    .or_else(|| projects.first().map(|p| p.id.clone()));
            }
        });

        let active_proj_id = if !projects.is_empty() {
            let chosen = controlled_project
                .clone()
                .or_else(|| state.read(cx).active_project.clone());
            chosen
                .filter(|cid| projects.iter().any(|p| &p.id == cid))
                .or_else(|| projects.first().map(|p| p.id.clone()))
        } else {
            None
        };

        let active_project = active_proj_id
            .as_ref()
            .and_then(|cid| projects.iter().find(|p| &p.id == cid));
        let active_lead: Option<&CrewAgent> =
            active_project.map(|p| &p.lead).or(fallback_lead.as_ref());

        let (
            proj_menu_open_state,
            open_agent_state,
            focused_agent,
            messaging,
            msg_input,
            measured_w,
            started,
            focus,
        ) = {
            let s = state.read(cx);
            (
                s.proj_menu_open,
                s.open_agent.clone(),
                s.focused_agent.clone(),
                s.messaging,
                s.msg_input.clone(),
                s.root_width.get().as_f32(),
                s.started,
                s.focus.clone(),
            )
        };

        let proj_menu_open = pin.open_projects || proj_menu_open_state;
        let open_agent = pin.open_agent.clone().or(open_agent_state);
        let open_agent_obj = open_agent
            .as_deref()
            .and_then(|aid| active_lead.and_then(|l| find_agent(l, aid)));

        // Sync frame callbacks, open agent snapshot, and inline message input styling.
        let placeholder: SharedString = open_agent_obj
            .map(|a| SharedString::from(format!("Message {}…", a.name)))
            .unwrap_or_else(|| SharedString::from("Message agent…"));
        let editor_style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: look.muted,
            caret: look.ink,
            selection: look.focus.opacity(0.28),
            ..Default::default()
        };
        state.update(cx, |s, cx| {
            s.on_steer = on_steer.clone();
            s.open_agent_snapshot = open_agent_obj.cloned();
            let ph_changed = s.last_msg_placeholder != placeholder;
            s.last_msg_placeholder = placeholder.clone();
            s.msg_input.update(cx, |inp, cx| {
                if ph_changed {
                    inp.set_placeholder(placeholder.clone(), window, cx);
                }
                inp.set_editor_style(editor_style);
            });
        });

        let msg_draft_non_empty = !msg_input.read(cx).value().trim().is_empty();
        let msg_input_focused = msg_input.focus_handle(cx).is_focused(window);
        let root_focused = focus.is_focused(window);

        let summary = active_lead.map(collect_summary).unwrap_or_default();
        let spin_angle = if let Some(at) = pin.freeze {
            let period = 0.85_f64;
            ((at.as_secs_f64() % period) / period) as f32 * TAU
        } else if summary.working > 0 && !reduce_motion {
            window.request_animation_frame();
            let period = 0.85_f64;
            ((started.elapsed().as_secs_f64() % period) / period) as f32 * TAU
        } else {
            0.0
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header bar: title or project switcher on left, status summary on right.
        let left_head: AnyElement = if let Some(cur_proj) = active_project {
            let st_trig = state.clone();
            let focus_trig = focus.clone();
            let fill_hov = look.fill;
            let controlled_proj = controlled_project.is_some();

            let proj_popover = proj_menu_open.then(|| {
                let mut listbox = div()
                    .id(ElementId::from((id.clone(), "proj-listbox")))
                    .role(Role::ListBox)
                    .aria_label("Projects")
                    .test_support()
                    .w(PROJ_POPOVER_W)
                    .p(px(4.))
                    .rounded(look.radius_lg)
                    .bg(look.overlay)
                    .border_1()
                    .border_color(look.line)
                    .shadow(look.popover_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

                for proj in &projects {
                    let is_sel = proj.id == cur_proj.id;
                    let ps = collect_summary(&proj.lead);
                    let (hint_text, hint_color, hint_weight) = if ps.waiting > 0 {
                        (
                            format!("{} needs you", ps.waiting),
                            look.warn_fg,
                            FontWeight::MEDIUM,
                        )
                    } else if ps.working > 0 {
                        (
                            format!("{} working", ps.working),
                            look.muted,
                            FontWeight::NORMAL,
                        )
                    } else {
                        let lbl = if ps.total == 1 {
                            "1 agent".to_owned()
                        } else {
                            format!("{} agents", ps.total)
                        };
                        (lbl, look.muted, FontWeight::NORMAL)
                    };

                    let st_opt = state.clone();
                    let focus_opt = focus.clone();
                    let pid = proj.id.clone();
                    let cb_proj = on_project_change.clone();

                    listbox = listbox.child(
                        div()
                            .id(ElementId::from((
                                id.clone(),
                                format!("proj-opt-{}", proj.id),
                            )))
                            .role(Role::ListBoxOption)
                            .aria_label(proj.name.clone())
                            .test_support()
                            .w_full()
                            .min_h(px(34.))
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(px(6.))
                            .bg(if is_sel {
                                look.fill
                            } else {
                                Hsla::transparent_black()
                            })
                            .hover(move |s| s.bg(fill_hov))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                st_opt.update(cx, |s, cx| {
                                    if !controlled_proj {
                                        s.active_project = Some(pid.clone());
                                    }
                                    s.proj_menu_open = false;
                                    s.open_agent = None;
                                    s.messaging = false;
                                    cx.notify();
                                });
                                focus_opt.focus(window, cx);
                                if let Some(cb) = &cb_proj {
                                    cb(pid.as_ref(), window, cx);
                                }
                            })
                            .child(folder_icon(if is_sel { look.ink } else { look.muted }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(proj.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(11.5))
                                    .font_weight(hint_weight)
                                    .text_color(hint_color)
                                    .whitespace_nowrap()
                                    .child(hint_text),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(14.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(is_sel, |d| d.child(check_icon(look.ink, px(13.)))),
                            ),
                    );
                }

                deferred(
                    div()
                        .absolute()
                        .top_full()
                        .mt(px(6.))
                        .left_0()
                        .child(listbox),
                )
                .with_priority(20)
            });

            div()
                .relative()
                .flex_none()
                .child(
                    div()
                        .id(ElementId::from((id.clone(), "proj-btn")))
                        .role(Role::Button)
                        .aria_label(format!("Switch project: {}", cur_proj.name))
                        .test_support()
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(look.radius)
                        .bg(if proj_menu_open {
                            look.fill
                        } else {
                            Hsla::transparent_black()
                        })
                        .hover(move |s| s.bg(fill_hov))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            st_trig.update(cx, |s, cx| {
                                s.proj_menu_open = !s.proj_menu_open;
                                if s.proj_menu_open {
                                    s.open_agent = None;
                                    s.messaging = false;
                                }
                                cx.notify();
                            });
                            focus_trig.focus(window, cx);
                        })
                        .child(folder_icon(look.muted))
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child(cur_proj.name.clone()),
                        )
                        .child(chevron_icon(look.muted, proj_menu_open)),
                )
                .when_some(proj_popover, |d, pop| d.child(pop))
                .into_any_element()
        } else if let Some(ref title_text) = title {
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.ink)
                .child(title_text.clone())
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let agents_lbl = if summary.total == 1 {
            "1 agent".to_owned()
        } else {
            format!("{} agents", summary.total)
        };
        let summary_row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .font(tnum_font.clone())
            .text_size(px(12.5))
            .line_height(px(18.))
            .when(summary.working > 0, |d| {
                d.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.brand_fg)
                        .whitespace_nowrap()
                        .child(format!("{} working", summary.working)),
                )
            })
            .when(summary.waiting > 0, |d| {
                d.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.warn_fg)
                        .whitespace_nowrap()
                        .child(format!("{} needs you", summary.waiting)),
                )
            })
            .child(
                div()
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(agents_lbl),
            );

        let bar = div()
            .w_full()
            .pb(px(14.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(left_head)
            .child(summary_row);

        let effective_w = explicit_width
            .map(f32::from)
            .or_else(|| (measured_w > 1.0).then_some(measured_w))
            .unwrap_or(760.0);
        let now_ms = now_opt.unwrap_or_else(now_epoch_ms);
        let bounds_map: Rc<RefCell<HashMap<SharedString, Bounds<Pixels>>>> =
            Rc::new(RefCell::new(HashMap::new()));

        let mut dfs_ids = Vec::new();
        if let Some(lead) = active_lead {
            collect_dfs_ids(lead, &mut dfs_ids);
        }

        let tree_section: AnyElement = if let Some(lead) = active_lead {
            let wide = is_wide_layout(effective_w, lead);
            let rctx = RenderCtx {
                root_id: id.clone(),
                state: state.clone(),
                focus: focus.clone(),
                look: look.clone(),
                tnum_font: tnum_font.clone(),
                now_ms,
                spin_angle,
                scale_factor: window.scale_factor().clamp(1.0, 2.0),
                viewport_h: window.viewport_size().height,
                open_agent: open_agent.clone(),
                focused_agent,
                root_focused,
                messaging,
                msg_input,
                msg_draft_non_empty,
                msg_input_focused,
                on_steer,
                bounds_map: bounds_map.clone(),
            };

            let mut edges = Vec::new();
            let tree_body: AnyElement = if wide {
                let top_row = div().w_full().flex().justify_center().child(
                    div()
                        .when(!lead.children.is_empty(), |d| d.mr(px(INDENT)))
                        .child(rctx.render_node(lead, 0, None, Some(px(CARD_W)), cx)),
                );

                let mut wide_wrap = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(top_row);

                if !lead.children.is_empty() {
                    let mut level = div()
                        .mt(px(LEVEL_TOP_GAP))
                        .flex()
                        .items_start()
                        .justify_center()
                        .gap(px(COL_GAP));
                    for (branch_idx, child) in lead.children.iter().enumerate() {
                        let col_w = wide_column_width(child);
                        edges.push(ConnectorEdge::WideBranch {
                            parent: lead.id.clone(),
                            child: child.id.clone(),
                            child_branch: branch_idx,
                            resting: child.status.is_resting(),
                        });
                        level = level.child(div().flex_none().w(px(col_w)).child(
                            rctx.render_indented_subtree(
                                child,
                                1,
                                Some(branch_idx),
                                Some(px(CARD_W)),
                                &mut edges,
                                cx,
                            ),
                        ));
                    }
                    wide_wrap = wide_wrap.child(level);
                }
                wide_wrap.into_any_element()
            } else {
                rctx.render_indented_subtree(lead, 0, None, None, &mut edges, cx)
            };

            div()
                .id(ElementId::from((id.clone(), "tree")))
                .role(Role::Tree)
                .aria_label("Agent hierarchy")
                .w_full()
                .child(ConnectorHost {
                    content: tree_body,
                    bounds_map,
                    edges,
                    look: look.clone(),
                })
                .into_any_element()
        } else {
            div().w_full().into_any_element()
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
        let region_label = active_project
            .map(|p| p.name.clone())
            .or(title)
            .unwrap_or_else(|| SharedString::from("Agent crew"));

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
                    if s.proj_menu_open || s.open_agent.is_some() || s.messaging {
                        s.proj_menu_open = false;
                        s.open_agent = None;
                        s.messaging = false;
                        cx.notify();
                    }
                });
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.modifiers.modified() {
                    return;
                }
                if st_key.read(cx).messaging {
                    return;
                }
                let key = ev.keystroke.key.as_str();
                match key {
                    "escape" => {
                        st_key.update(cx, |s, cx| {
                            if s.open_agent.is_some() {
                                s.open_agent = None;
                                cx.stop_propagation();
                                cx.notify();
                            } else if s.proj_menu_open {
                                s.proj_menu_open = false;
                                cx.stop_propagation();
                                cx.notify();
                            }
                        });
                    }
                    "down" | "right" => {
                        if !dfs_ids.is_empty() {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                let next_idx = s
                                    .focused_agent
                                    .as_ref()
                                    .and_then(|cur| dfs_ids.iter().position(|x| x == cur))
                                    .map(|i| (i + 1) % dfs_ids.len())
                                    .unwrap_or(0);
                                s.focused_agent = Some(dfs_ids[next_idx].clone());
                                cx.notify();
                            });
                        }
                    }
                    "up" | "left" => {
                        if !dfs_ids.is_empty() {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                let next_idx = s
                                    .focused_agent
                                    .as_ref()
                                    .and_then(|cur| dfs_ids.iter().position(|x| x == cur))
                                    .map(|i| (i + dfs_ids.len() - 1) % dfs_ids.len())
                                    .unwrap_or(dfs_ids.len() - 1);
                                s.focused_agent = Some(dfs_ids[next_idx].clone());
                                cx.notify();
                            });
                        }
                    }
                    "home" => {
                        if let Some(first) = dfs_ids.first() {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.focused_agent = Some(first.clone());
                                cx.notify();
                            });
                        }
                    }
                    "end" => {
                        if let Some(last) = dfs_ids.last() {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.focused_agent = Some(last.clone());
                                cx.notify();
                            });
                        }
                    }
                    "enter" | "space" if !dfs_ids.is_empty() => {
                        cx.stop_propagation();
                        st_key.update(cx, |s, cx| {
                            let target =
                                s.focused_agent.clone().or_else(|| dfs_ids.first().cloned());
                            if let Some(tid) = target {
                                s.focused_agent = Some(tid.clone());
                                if s.open_agent.as_ref() == Some(&tid) {
                                    s.open_agent = None;
                                } else {
                                    s.open_agent = Some(tid);
                                }
                                s.messaging = false;
                                s.proj_menu_open = false;
                                cx.notify();
                            }
                        });
                    }
                    _ => {}
                }
            })
            .child(width_probe)
            .child(bar)
            .child(tree_section)
    }
}

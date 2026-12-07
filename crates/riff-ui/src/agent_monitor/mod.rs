//! riff-uiux `AgentMonitor`: collapsible live agent run monitor showing agent
//! identity, elapsed clock and cost, live status well, proportional step time
//! strip with interactive step inspection card, recent finished steps, action
//! footer, and compact folded status bar.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::base::Easing;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, CursorStyle, ElementId, Entity, FocusHandle,
    Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div, font,
    point, px, svg,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_VISIBLE_STEPS, PANEL_WIDTH, STEP_ROW_H};

const PULSE_PERIOD_MS: f32 = 1600.0;

pub type MonitorHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Overall lifecycle state of [`AgentMonitor`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentMonitorState {
    #[default]
    Idle,
    Running,
    Waiting,
    Paused,
    Finished,
    Failed,
    Cancelled,
}

impl AgentMonitorState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Running => "Running",
            Self::Waiting => "Needs you",
            Self::Paused => "Paused",
            Self::Finished => "Finished",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }
}

/// Built-in category of an [`AgentRunStep`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentStepKind {
    Read,
    Search,
    Edit,
    Run,
    Think,
    Web,
}

impl AgentStepKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::Search => "Search",
            Self::Edit => "Edit",
            Self::Run => "Terminal",
            Self::Think => "Thinking",
            Self::Web => "Web",
        }
    }
}

/// Lifecycle state of an individual [`AgentRunStep`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentStepState {
    #[default]
    Queued,
    Running,
    Done,
    Failed,
}

impl AgentStepState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }
}

/// Icon source for an agent mark, step tile, current action, or waiting ask.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MonitorIcon {
    /// Bundled SVG asset path (e.g. `"icons/terminal.svg"`).
    Svg(SharedString),
}

/// Identity of the agent shown in the header and folded pill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentIdentity {
    pub name: SharedString,
    pub role: Option<SharedString>,
    pub mark: Option<MonitorIcon>,
}

impl Default for AgentIdentity {
    fn default() -> Self {
        Self::new("Agent")
    }
}

impl AgentIdentity {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            role: None,
            mark: None,
        }
    }

    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        let r = role.into();
        self.role = (!r.is_empty()).then_some(r);
        self
    }

    pub fn mark_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.mark = Some(MonitorIcon::Svg(path.into()));
        self
    }

    fn initial(&self) -> String {
        self.name
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "A".to_owned())
    }
}

/// One step in an [`AgentMonitor`] run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRunStep {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: Option<AgentStepKind>,
    pub icon: Option<MonitorIcon>,
    pub tool: Option<SharedString>,
    pub detail: Option<SharedString>,
    pub output: Option<SharedString>,
    pub state: AgentStepState,
    pub since: Option<u64>,
    pub took: Option<u64>,
}

impl AgentRunStep {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        state: AgentStepState,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: None,
            icon: None,
            tool: None,
            detail: None,
            output: None,
            state,
            since: None,
            took: None,
        }
    }

    pub fn kind(mut self, kind: AgentStepKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn icon_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(MonitorIcon::Svg(path.into()));
        self
    }

    pub fn tool(mut self, tool: impl Into<SharedString>) -> Self {
        let t = tool.into();
        self.tool = (!t.is_empty()).then_some(t);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn output(mut self, output: impl Into<SharedString>) -> Self {
        let o = output.into();
        self.output = (!o.is_empty()).then_some(o);
        self
    }

    pub fn since(mut self, epoch_ms: u64) -> Self {
        self.since = Some(epoch_ms);
        self
    }

    pub fn took(mut self, duration_ms: u64) -> Self {
        self.took = Some(duration_ms);
        self
    }
}

/// Explicit override for the currently running action shown in the well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentCurrent {
    pub label: SharedString,
    pub kind: Option<AgentStepKind>,
    pub icon: Option<MonitorIcon>,
}

impl AgentCurrent {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            kind: None,
            icon: None,
        }
    }

    pub fn kind(mut self, kind: AgentStepKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn icon_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(MonitorIcon::Svg(path.into()));
        self
    }
}

/// Approval prompt rendered in the well during [`AgentMonitorState::Waiting`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentAsk {
    pub title: SharedString,
    pub command: Option<SharedString>,
    pub icon: Option<MonitorIcon>,
}

impl AgentAsk {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            command: None,
            icon: None,
        }
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        let c = command.into();
        self.command = (!c.is_empty()).then_some(c);
        self
    }

    pub fn icon_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(MonitorIcon::Svg(path.into()));
        self
    }
}

/// Summary outcome displayed in the well during [`AgentMonitorState::Finished`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentOutcome {
    pub added: Option<u64>,
    pub removed: Option<u64>,
    pub files: Option<u64>,
    pub note: Option<SharedString>,
}

impl AgentOutcome {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn added(mut self, n: u64) -> Self {
        self.added = Some(n);
        self
    }

    pub fn removed(mut self, n: u64) -> Self {
        self.removed = Some(n);
        self
    }

    pub fn files(mut self, n: u64) -> Self {
        self.files = Some(n);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let s = note.into();
        self.note = (!s.is_empty()).then_some(s);
        self
    }
}

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct AgentMonitorPin {
    pub freeze: Option<Duration>,
    pub now_ms: Option<u64>,
    pub selected_step: Option<SharedString>,
    pub hovered_step: Option<SharedString>,
}

/// Formats elapsed milliseconds as `M:SS` or `H:MM:SS` matching upstream `h(ms)`.
pub fn format_clock(ms: u64) -> String {
    let total_s = ms / 1000;
    if total_s >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            total_s / 3600,
            (total_s % 3600) / 60,
            total_s % 60
        )
    } else {
        format!("{}:{:02}", total_s / 60, total_s % 60)
    }
}

/// Formats coarse duration as `"{s}s"` or `"{m}m {ss:02}s"` matching upstream `g(ms)`.
pub fn format_coarse(ms: u64) -> String {
    let total_s = ms / 1000;
    if total_s < 60 {
        format!("{total_s}s")
    } else {
        format!("{}m {:02}s", total_s / 60, total_s % 60)
    }
}

/// Formats a single step duration matching upstream `_(ms)`:
/// `< 10s` -> `"{:.1}s"`, else [`format_coarse`].
pub fn format_step_time(ms: u64) -> String {
    if ms < 10_000 {
        let tenths = (ms as f64 / 100.0).round() / 10.0;
        format!("{tenths:.1}s")
    } else {
        format_coarse(ms)
    }
}

/// Formats USD run cost matching upstream (`<$0.001`, `$0.042`, `$1.25`).
pub fn format_cost(cost: f64) -> String {
    let c = if cost.is_finite() { cost.max(0.0) } else { 0.0 };
    if c > 0.0 && c < 0.001 {
        "<$0.001".to_owned()
    } else if c < 1.0 {
        format!("${c:.3}")
    } else {
        format!("${c:.2}")
    }
}

/// Computes elapsed milliseconds from `since`, optional `until`, `now`, and `paused_for`.
pub fn compute_elapsed(since: Option<u64>, until: Option<u64>, now: u64, paused_for: u64) -> u64 {
    match since {
        Some(start) => until
            .unwrap_or(now)
            .saturating_sub(start)
            .saturating_sub(paused_for),
        None => 0,
    }
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn step_duration_ms(step: &AgentRunStep, clock_end: u64) -> u64 {
    if let Some(took) = step.took {
        took
    } else if step.state == AgentStepState::Running
        && let Some(since) = step.since
    {
        clock_end.saturating_sub(since)
    } else {
        0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FoldedTool {
    key: String,
    kind: Option<AgentStepKind>,
    icon: Option<MonitorIcon>,
    active: bool,
    waiting: bool,
}

fn collect_folded_tools(
    steps: &[AgentRunStep],
    state: AgentMonitorState,
    ask: Option<&AgentAsk>,
) -> Vec<FoldedTool> {
    let mut tools: Vec<FoldedTool> = Vec::new();
    for step in steps {
        if step.state == AgentStepState::Queued {
            continue;
        }
        let icon_key = match &step.icon {
            Some(MonitorIcon::Svg(p)) => p.as_ref(),
            None => "",
        };
        let key = format!(
            "{}|{:?}|{}",
            step.tool.as_deref().unwrap_or(""),
            step.kind,
            icon_key
        );
        let is_active =
            state == AgentMonitorState::Running && step.state == AgentStepState::Running;
        if let Some(existing) = tools.iter_mut().find(|t| t.key == key) {
            if is_active {
                existing.active = true;
            }
        } else {
            tools.push(FoldedTool {
                key,
                kind: step.kind,
                icon: step.icon.clone(),
                active: is_active,
                waiting: false,
            });
        }
    }

    if state == AgentMonitorState::Waiting
        && let Some(a) = ask
        && (a.icon.is_some() || a.command.is_some())
    {
        let ask_icon = a.icon.clone();
        let ask_kind = if ask_icon.is_none() {
            Some(AgentStepKind::Run)
        } else {
            None
        };
        let key = format!(
            "ask|{:?}|{}",
            ask_kind,
            match &ask_icon {
                Some(MonitorIcon::Svg(p)) => p.as_ref(),
                None => "",
            }
        );
        if let Some(existing) = tools.iter_mut().find(|t| t.key == key) {
            existing.waiting = true;
        } else {
            tools.push(FoldedTool {
                key,
                kind: ask_kind,
                icon: ask_icon,
                active: false,
                waiting: true,
            });
        }
    }

    tools
}

struct MonitorState {
    folded: bool,
    hovered_step: Option<SharedString>,
    selected_step: Option<SharedString>,
    started: Instant,
    focus_handle: FocusHandle,
}

impl MonitorState {
    fn new(default_folded: bool, cx: &mut Context<Self>) -> Self {
        Self {
            folded: default_folded,
            hovered_step: None,
            selected_step: None,
            started: Instant::now(),
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }
}

impl Focusable for MonitorState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Collapsible live agent run monitor matching riff-uiux `AgentMonitor`.
#[derive(IntoElement)]
pub struct AgentMonitor {
    id: ElementId,
    state: AgentMonitorState,
    agent: AgentIdentity,
    steps: Vec<AgentRunStep>,
    current: Option<AgentCurrent>,
    since: Option<u64>,
    until: Option<u64>,
    paused_for: u64,
    now_ms: Option<u64>,
    cost: Option<f64>,
    ask: Option<AgentAsk>,
    outcome: Option<AgentOutcome>,
    error: Option<SharedString>,
    default_folded: bool,
    width: Option<Pixels>,
    on_pause: Option<MonitorHandler>,
    on_resume: Option<MonitorHandler>,
    on_cancel: Option<MonitorHandler>,
    on_allow: Option<MonitorHandler>,
    on_decline: Option<MonitorHandler>,
    on_retry: Option<MonitorHandler>,
    on_open_log: Option<MonitorHandler>,
    pin: Option<AgentMonitorPin>,
}

impl AgentMonitor {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = AgentRunStep>) -> Self {
        Self {
            id: id.into(),
            state: AgentMonitorState::Idle,
            agent: AgentIdentity::default(),
            steps: steps.into_iter().collect(),
            current: None,
            since: None,
            until: None,
            paused_for: 0,
            now_ms: None,
            cost: None,
            ask: None,
            outcome: None,
            error: None,
            default_folded: false,
            width: None,
            on_pause: None,
            on_resume: None,
            on_cancel: None,
            on_allow: None,
            on_decline: None,
            on_retry: None,
            on_open_log: None,
            pin: None,
        }
    }

    pub fn state(mut self, state: AgentMonitorState) -> Self {
        self.state = state;
        self
    }

    pub fn agent(mut self, agent: AgentIdentity) -> Self {
        self.agent = agent;
        self
    }

    pub fn current(mut self, current: AgentCurrent) -> Self {
        self.current = Some(current);
        self
    }

    pub fn since(mut self, epoch_ms: u64) -> Self {
        self.since = Some(epoch_ms);
        self
    }

    pub fn until(mut self, epoch_ms: u64) -> Self {
        self.until = Some(epoch_ms);
        self
    }

    pub fn paused_for(mut self, ms: u64) -> Self {
        self.paused_for = ms;
        self
    }

    pub fn now(mut self, epoch_ms: u64) -> Self {
        self.now_ms = Some(epoch_ms);
        self
    }

    pub fn cost(mut self, usd: f64) -> Self {
        self.cost = Some(usd);
        self
    }

    pub fn ask(mut self, ask: AgentAsk) -> Self {
        self.ask = Some(ask);
        self
    }

    pub fn outcome(mut self, outcome: AgentOutcome) -> Self {
        self.outcome = Some(outcome);
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        let e = error.into();
        self.error = (!e.is_empty()).then_some(e);
        self
    }

    pub fn default_folded(mut self, folded: bool) -> Self {
        self.default_folded = folded;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_pause(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    pub fn on_resume(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_resume = Some(Rc::new(handler));
        self
    }

    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    pub fn on_allow(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_allow = Some(Rc::new(handler));
        self
    }

    pub fn on_decline(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_decline = Some(Rc::new(handler));
        self
    }

    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    pub fn on_open_log(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_open_log = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentMonitorPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentMonitor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let default_folded = self.default_folded;
        let state_entity: Entity<MonitorState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |_window, cx| MonitorState::new(default_folded, cx),
        );

        let (folded, hovered_step, selected_step, started, focus_handle) = {
            let snap = state_entity.read(cx);
            (
                snap.folded,
                pin.hovered_step
                    .clone()
                    .or_else(|| snap.hovered_step.clone()),
                pin.selected_step
                    .clone()
                    .or_else(|| snap.selected_step.clone()),
                snap.started,
                snap.focus_handle.clone(),
            )
        };

        let is_animated = matches!(
            self.state,
            AgentMonitorState::Running | AgentMonitorState::Waiting
        );
        if is_animated && !is_frozen {
            window.request_animation_frame();
        }

        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);

        let pulse_alpha = if is_animated && !is_frozen {
            let p = (anim_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;
            let half = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
            1.0 - 0.52 * Easing::EaseInOut.sample(half)
        } else {
            1.0
        };

        let wait_bar_alpha = if self.state == AgentMonitorState::Waiting && !is_frozen {
            let p = (anim_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;
            let half = if p < 0.5 { p * 2.0 } else { (1.0 - p) * 2.0 };
            0.45 + 0.5 * Easing::EaseInOut.sample(half)
        } else {
            0.78
        };

        let now_ms = pin.now_ms.or(self.now_ms).unwrap_or_else(current_epoch_ms);
        let clock_end = self.until.unwrap_or(now_ms);
        let elapsed_ms = compute_elapsed(self.since, self.until, now_ms, self.paused_for);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        if folded {
            return render_folded(
                &self,
                &state_entity,
                &focus_handle,
                &look,
                &theme,
                &tnum_medium,
                elapsed_ms,
            );
        }

        // --- Expanded panel ---

        // 1. Top row
        let face_el = div()
            .flex_none()
            .size(px(30.))
            .rounded(px(9.))
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_center()
            .child(render_agent_mark(&self.agent, look.strong));

        let identity_el = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.agent.name.clone()),
            )
            .when_some(self.agent.role.clone(), |d, role| {
                d.child(
                    div()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(role),
                )
            });

        let cost_el = (self.state != AgentMonitorState::Idle)
            .then_some(self.cost)
            .flatten()
            .map(|c| {
                div()
                    .flex_none()
                    .font(tnum_medium.clone())
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(format_cost(c))
            });

        let (pill_bg, pill_fg, dot_col) = match self.state {
            AgentMonitorState::Running => (look.accent_bg, look.accent, look.accent),
            AgentMonitorState::Waiting => (look.amber_bg, look.amber, look.amber),
            AgentMonitorState::Finished => (look.green_bg, look.green, look.green),
            AgentMonitorState::Failed => (look.red_bg, look.red, look.red),
            AgentMonitorState::Idle | AgentMonitorState::Paused | AgentMonitorState::Cancelled => {
                (look.lane, look.text, look.muted)
            }
        };

        let dot_effective = if self.state == AgentMonitorState::Running {
            dot_col.opacity(pulse_alpha)
        } else {
            dot_col
        };

        let state_pill = div()
            .flex_none()
            .h(px(26.))
            .pl(px(9.))
            .pr(px(10.))
            .rounded_full()
            .bg(pill_bg)
            .flex()
            .items_center()
            .gap(px(6.))
            .child(status_dot_el(dot_effective))
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(pill_fg)
                    .whitespace_nowrap()
                    .child(self.state.label()),
            );

        let st_fold = state_entity.clone();
        let fh_fold = focus_handle.clone();
        let fold_hover = look.lane;
        let fold_btn = div()
            .id(ElementId::from((self.id.clone(), "fold")))
            .role(Role::Button)
            .aria_label("Collapse monitor")
            .test_support()
            .flex_none()
            .size(px(28.))
            .rounded(px(9.))
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .hover(move |s| s.bg(fold_hover))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                fh_fold.focus(window, cx);
                st_fold.update(cx, |s, cx| {
                    s.folded = true;
                    s.selected_step = None;
                    s.hovered_step = None;
                    cx.notify();
                });
            })
            .child(icon_collapse(look.text));

        let top_row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(face_el)
            .child(identity_el)
            .when_some(cost_el, |d, el| d.child(el))
            .child(state_pill)
            .child(fold_btn);

        // 2. Well
        let well = render_well(&self, &look, &theme, &tnum_medium, elapsed_ms);

        // 3. Time strip + optional floating info card
        let active_steps: Vec<&AgentRunStep> = self
            .steps
            .iter()
            .filter(|s| s.state != AgentStepState::Queued)
            .collect();

        let total_weight: f32 = active_steps
            .iter()
            .map(|s| step_duration_ms(s, clock_end).max(1) as f32)
            .sum();
        let total_dur_u64: u64 = active_steps
            .iter()
            .map(|s| step_duration_ms(s, clock_end))
            .sum();

        let strip_el = (!active_steps.is_empty()).then(|| {
            let mut strip = div().w_full().h(px(8.)).flex().items_center().gap(px(3.));

            for step in &active_steps {
                let dur = step_duration_ms(step, clock_end);
                let weight = (dur.max(1) as f32) / total_weight.max(1.0);
                let is_hovered = hovered_step.as_ref() == Some(&step.id);
                let is_selected = selected_step.as_ref() == Some(&step.id);
                let is_focused_step = is_hovered || is_selected;
                let is_dimmed = hovered_step.is_some() && !is_hovered;

                let st_h = state_entity.clone();
                let st_c = state_entity.clone();
                let fh_c = focus_handle.clone();
                let sid_h = step.id.clone();
                let sid_c = step.id.clone();

                let mut seg = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("seg-{}", step.id),
                    )))
                    .role(Role::Button)
                    .aria_label(format!("Inspect {}", step.label))
                    .test_support()
                    .flex_basis(px(0.))
                    .min_w(px(4.))
                    .h_full()
                    .rounded(px(4.))
                    .overflow_hidden()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            if *h {
                                s.hovered_step = Some(sid_h.clone());
                            } else if s.hovered_step.as_ref() == Some(&sid_h) {
                                s.hovered_step = None;
                            }
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_c.focus(window, cx);
                        st_c.update(cx, |s, cx| {
                            if s.selected_step.as_ref() == Some(&sid_c) {
                                s.selected_step = None;
                            } else {
                                s.selected_step = Some(sid_c.clone());
                            }
                            cx.notify();
                        });
                    });

                seg.style().flex_grow = Some(weight * 100.0);

                match step.state {
                    AgentStepState::Failed => {
                        seg = seg.child(render_hatch_segment(look.red_bg, look.red.opacity(0.6)));
                    }
                    AgentStepState::Running => {
                        let bg = if self.state == AgentMonitorState::Finished {
                            look.green_bg
                        } else {
                            look.live
                        };
                        seg = seg.bg(bg);
                        if self.state == AgentMonitorState::Paused {
                            seg = seg.opacity(0.45);
                        }
                    }
                    AgentStepState::Done | AgentStepState::Queued => {
                        let bg = if self.state == AgentMonitorState::Finished {
                            if is_focused_step {
                                look.green.opacity(0.45)
                            } else {
                                look.green_bg
                            }
                        } else if is_focused_step {
                            look.hot
                        } else {
                            look.seg
                        };
                        seg = seg.bg(bg);
                    }
                }

                if is_dimmed {
                    seg = seg.opacity(0.35);
                }

                strip = strip.child(seg);
            }

            if self.state == AgentMonitorState::Waiting {
                strip = strip.child(
                    div()
                        .flex_none()
                        .w(px(14.))
                        .h_full()
                        .rounded(px(4.))
                        .bg(look.amber.opacity(wait_bar_alpha)),
                );
            }

            strip
        });

        let info_card_el = selected_step.as_ref().and_then(|sel_id| {
            let step = active_steps.iter().copied().find(|s| &s.id == sel_id)?;
            Some(render_info_card(
                &self,
                step,
                clock_end,
                total_dur_u64,
                &state_entity,
                &focus_handle,
                &look,
                &theme,
                &tnum_medium,
            ))
        });

        // 4. Finished steps list (newest first, up to 3 rows visible)
        let finished_steps: Vec<&AgentRunStep> = self
            .steps
            .iter()
            .filter(|s| matches!(s.state, AgentStepState::Done | AgentStepState::Failed))
            .rev()
            .collect();

        let steps_list_el = (!finished_steps.is_empty()).then(|| {
            let visible_rows = finished_steps.len().min(MAX_VISIBLE_STEPS);
            let list_h = px(visible_rows as f32 * STEP_ROW_H);
            let mut rows = Vec::with_capacity(finished_steps.len());

            for step in &finished_steps {
                let is_hovered = hovered_step.as_ref() == Some(&step.id);
                let is_selected = selected_step.as_ref() == Some(&step.id);
                let is_active = is_hovered || is_selected;
                let is_dimmed = hovered_step.is_some() && !is_hovered;
                let is_failed = step.state == AgentStepState::Failed;

                let st_h = state_entity.clone();
                let st_c = state_entity.clone();
                let fh_c = focus_handle.clone();
                let sid_h = step.id.clone();
                let sid_c = step.id.clone();
                let row_hover = look.lane;

                let time_el: AnyElement = if is_failed {
                    div()
                        .flex_none()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.red)
                        .whitespace_nowrap()
                        .child("Failed")
                        .into_any_element()
                } else {
                    let dur_text = step.took.map(format_step_time).unwrap_or_default();
                    div()
                        .flex_none()
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(look.faint)
                        .whitespace_nowrap()
                        .child(dur_text)
                        .into_any_element()
                };

                let icon_col = if is_failed { look.red } else { look.text };
                let row = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("step-{}", step.id),
                    )))
                    .role(Role::Button)
                    .aria_label(step.label.clone())
                    .test_support()
                    .w_full()
                    .h(px(STEP_ROW_H))
                    .px(px(8.))
                    .rounded(px(9.))
                    .when(is_active, |d| d.bg(look.lane))
                    .hover(move |s| s.bg(row_hover))
                    .when(is_dimmed, |d| d.opacity(0.35))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            if *h {
                                s.hovered_step = Some(sid_h.clone());
                            } else if s.hovered_step.as_ref() == Some(&sid_h) {
                                s.hovered_step = None;
                            }
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        fh_c.focus(window, cx);
                        st_c.update(cx, |s, cx| {
                            if s.selected_step.as_ref() == Some(&sid_c) {
                                s.selected_step = None;
                            } else {
                                s.selected_step = Some(sid_c.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .flex_none()
                            .size(px(20.))
                            .rounded(px(6.))
                            .bg(look.card)
                            .shadow(look.shadow.clone())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(render_step_icon(
                                step.icon.as_ref(),
                                step.kind,
                                px(12.),
                                icon_col,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(if is_active { look.ink } else { look.text })
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(step.label.clone()),
                    )
                    .child(time_el)
                    .into_any_element();

                rows.push(row);
            }

            let mut list = div()
                .id(ElementId::from((self.id.clone(), "steps-list")))
                .role(Role::List)
                .w_full()
                .h(list_h)
                .flex()
                .flex_col();

            if finished_steps.len() > MAX_VISIBLE_STEPS {
                list = list.overflow_y_scroll();
            }

            list.children(rows)
        });

        let inner_card = div()
            .w_full()
            .pt(px(14.))
            .px(px(14.))
            .pb(px(12.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.shadow.clone())
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(top_row)
            .child(well)
            .when_some(strip_el, |d, s| d.child(s))
            .when_some(info_card_el, |d, info| d.child(info))
            .when_some(steps_list_el, |d, list| d.child(list));

        // 5. Footer
        let footer = render_footer(&self, &focus_handle, &look, &tnum_font);

        // Keyboard support on root (Esc closes info card or declines waiting; Enter allows waiting)
        let st_key = state_entity.clone();
        let on_allow_key = self.on_allow.clone();
        let on_decline_key = self.on_decline.clone();
        let cur_state = self.state;

        let panel_w = self.width.unwrap_or(PANEL_WIDTH);

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(format!("{} monitor", self.agent.name))
            .test_support()
            .track_focus(&focus_handle)
            .w(panel_w)
            .max_w_full()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    let had_info = st_key.read(cx).selected_step.is_some();
                    if had_info {
                        st_key.update(cx, |s, cx| {
                            s.selected_step = None;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    } else if cur_state == AgentMonitorState::Waiting
                        && let Some(cb) = &on_decline_key
                    {
                        cb(window, cx);
                        cx.stop_propagation();
                    }
                } else if ev.keystroke.key == "enter"
                    && cur_state == AgentMonitorState::Waiting
                    && let Some(cb) = &on_allow_key
                {
                    cb(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(inner_card)
            .child(footer)
            .into_any_element()
    }
}

fn render_well(
    this: &AgentMonitor,
    look: &Look,
    theme: &RiffTheme,
    tnum_medium: &gpui_kit::Font,
    elapsed_ms: u64,
) -> AnyElement {
    let is_waiting = this.state == AgentMonitorState::Waiting;
    let well_bg = if is_waiting { look.amber_bg } else { look.lane };

    let running_step = this
        .steps
        .iter()
        .find(|s| s.state == AgentStepState::Running);

    let clock_el = |color: Hsla| {
        div()
            .flex_none()
            .font(tnum_medium.clone())
            .text_size(px(12.5))
            .line_height(px(16.))
            .text_color(color)
            .whitespace_nowrap()
            .child(format_clock(elapsed_ms))
    };

    let has_leading_tile = match this.state {
        AgentMonitorState::Running => true,
        AgentMonitorState::Waiting => this.ask.as_ref().is_some_and(|a| a.icon.is_some()),
        _ => false,
    };

    let mut well = div()
        .w_full()
        .h(px(44.))
        .pl(if has_leading_tile { px(8.) } else { px(12.) })
        .pr(px(12.))
        .rounded(px(12.))
        .bg(well_bg)
        .flex()
        .items_center()
        .gap(px(10.));

    match this.state {
        AgentMonitorState::Running => {
            let (label, icon, kind) = if let Some(cur) = &this.current {
                (cur.label.clone(), cur.icon.as_ref(), cur.kind)
            } else if let Some(step) = running_step {
                (step.label.clone(), step.icon.as_ref(), step.kind)
            } else {
                ("Working…".into(), None, Some(AgentStepKind::Think))
            };

            well = well
                .child(
                    div()
                        .flex_none()
                        .size(px(28.))
                        .rounded(px(8.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(render_step_icon(icon, kind, px(14.), look.strong)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label),
                )
                .child(clock_el(look.muted));
        }
        AgentMonitorState::Waiting => {
            let title = this
                .ask
                .as_ref()
                .map(|a| a.title.clone())
                .unwrap_or_else(|| "Waiting for approval".into());
            let cmd = this.ask.as_ref().and_then(|a| a.command.clone());
            let ask_icon = this.ask.as_ref().and_then(|a| a.icon.as_ref());

            if let Some(icon) = ask_icon {
                well = well.child(
                    div()
                        .flex_none()
                        .size(px(28.))
                        .rounded(px(8.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(render_step_icon(Some(icon), None, px(14.), look.amber)),
                );
            }

            let mut mid = div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(title),
                );

            if let Some(cmd_text) = cmd {
                mid = mid.child(
                    div()
                        .flex_none()
                        .max_w(px(140.))
                        .h(px(22.))
                        .px(px(6.))
                        .rounded(px(7.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .flex()
                        .items_center()
                        .font_family(theme.font_mono.clone())
                        .text_size(px(11.5))
                        .line_height(px(15.))
                        .text_color(look.strong)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(cmd_text),
                );
            }

            well = well.child(mid).child(clock_el(look.amber));
        }
        AgentMonitorState::Paused => {
            let active_label = this
                .current
                .as_ref()
                .map(|c| c.label.as_ref())
                .or_else(|| running_step.map(|s| s.label.as_ref()));
            let text = match active_label {
                Some(lbl) => format!("Paused · {lbl}"),
                None => "Paused".to_owned(),
            };
            well = well
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(text),
                )
                .child(clock_el(look.muted));
        }
        AgentMonitorState::Finished => {
            well = well.child(
                div()
                    .flex_none()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .child(format!("Finished in {}", format_coarse(elapsed_ms))),
            );
            if let Some(out) = &this.outcome {
                let mut meta = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.));
                if let Some(added) = out.added {
                    meta = meta.child(
                        div()
                            .flex_none()
                            .font(tnum_medium.clone())
                            .text_size(px(12.5))
                            .text_color(look.green)
                            .whitespace_nowrap()
                            .child(format!("+{added}")),
                    );
                }
                if let Some(removed) = out.removed {
                    meta = meta.child(
                        div()
                            .flex_none()
                            .font(tnum_medium.clone())
                            .text_size(px(12.5))
                            .text_color(look.red)
                            .whitespace_nowrap()
                            .child(format!("\u{2212}{removed}")),
                    );
                }
                if let Some(files) = out.files {
                    let f_label = if files == 1 {
                        "1 file".to_owned()
                    } else {
                        format!("{files} files")
                    };
                    meta = meta.child(
                        div()
                            .flex_none()
                            .font(tnum_medium.clone())
                            .text_size(px(12.5))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(f_label),
                    );
                }
                if let Some(note) = &out.note {
                    meta = meta.child(
                        div()
                            .min_w_0()
                            .text_size(px(12.5))
                            .text_color(look.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(note.clone()),
                    );
                }
                well = well.child(meta);
            }
        }
        AgentMonitorState::Failed => {
            let err_text = this.error.clone().unwrap_or_else(|| "Run failed".into());
            well = well
                .child(status_dot_el(look.red))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.red)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(err_text),
                )
                .child(clock_el(look.muted));
        }
        AgentMonitorState::Cancelled => {
            well = well.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(format!("Cancelled after {}", format_coarse(elapsed_ms))),
            );
        }
        AgentMonitorState::Idle => {
            well = well.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child("No task yet"),
            );
        }
    }

    well.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_info_card(
    this: &AgentMonitor,
    step: &AgentRunStep,
    clock_end: u64,
    total_dur_u64: u64,
    state_entity: &Entity<MonitorState>,
    focus_handle: &FocusHandle,
    look: &Look,
    theme: &RiffTheme,
    tnum_medium: &gpui_kit::Font,
) -> AnyElement {
    let dur = step_duration_ms(step, clock_end);
    let started_str = match (this.since, step.since) {
        (Some(run_start), Some(step_start)) => {
            format!("+{}", format_clock(step_start.saturating_sub(run_start)))
        }
        _ => "—".to_owned(),
    };
    let took_str = format_step_time(dur);
    let share_pct = if total_dur_u64 > 0 {
        ((dur as f64 / total_dur_u64 as f64) * 100.0).round() as u64
    } else {
        0
    };
    let share_str = format!("{share_pct}%");
    let state_color = match step.state {
        AgentStepState::Done => look.green,
        AgentStepState::Running => look.accent,
        AgentStepState::Failed => look.red,
        AgentStepState::Queued => look.muted,
    };

    let tool_sub = step
        .tool
        .clone()
        .or_else(|| step.kind.map(|k| SharedString::from(k.label())));

    let st_close = state_entity.clone();
    let fh_close = focus_handle.clone();
    let close_hover = look.fill;

    let fact_col = |caption: &'static str, value: String, color: Hsla| {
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
                    .text_color(look.muted)
                    .child(caption),
            )
            .child(
                div()
                    .font(tnum_medium.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(color)
                    .whitespace_nowrap()
                    .child(value),
            )
    };

    div()
        .w_full()
        .p(px(10.))
        .rounded(px(12.))
        .bg(look.lane)
        .border_1()
        .border_color(look.line)
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .size(px(24.))
                        .rounded(px(7.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(render_step_icon(
                            step.icon.as_ref(),
                            step.kind,
                            px(13.),
                            if step.state == AgentStepState::Failed {
                                look.red
                            } else {
                                look.strong
                            },
                        )),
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
                                .text_color(look.strong)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(step.label.clone()),
                        )
                        .when_some(tool_sub, |d, sub| {
                            d.child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(15.))
                                    .text_color(look.muted)
                                    .child(sub),
                            )
                        }),
                )
                .child(
                    div()
                        .id(ElementId::from((this.id.clone(), "info-close")))
                        .role(Role::Button)
                        .aria_label("Close step info")
                        .test_support()
                        .flex_none()
                        .size(px(24.))
                        .rounded(px(7.))
                        .hover(move |s| s.bg(close_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh_close.focus(window, cx);
                            st_close.update(cx, |s, cx| {
                                s.selected_step = None;
                                cx.notify();
                            });
                        })
                        .child(icon_x(look.muted)),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(fact_col("Started", started_str, look.strong))
                .child(fact_col("Took", took_str, look.strong))
                .child(fact_col("Share", share_str, look.strong))
                .child(fact_col(
                    "State",
                    step.state.label().to_owned(),
                    state_color,
                )),
        )
        .when_some(step.detail.clone(), |d, detail| {
            d.child(
                div()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(look.text)
                    .child(detail),
            )
        })
        .when_some(step.output.clone(), |d, output| {
            d.child(
                div()
                    .w_full()
                    .p(px(8.))
                    .rounded(px(8.))
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .font_family(theme.font_mono.clone())
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(look.text)
                    .child(output),
            )
        })
        .into_any_element()
}

fn render_footer(
    this: &AgentMonitor,
    focus_handle: &FocusHandle,
    look: &Look,
    tnum_font: &gpui_kit::Font,
) -> AnyElement {
    let mut left = div().flex().items_center().gap(px(6.));

    match this.state {
        AgentMonitorState::Waiting => {
            if let Some(cb) = this.on_decline.clone() {
                let fh = focus_handle.clone();
                let hover_bg = look.lane;
                left = left.child(
                    div()
                        .id(ElementId::from((this.id.clone(), "decline")))
                        .role(Role::Button)
                        .aria_label("Decline")
                        .test_support()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh.focus(window, cx);
                            cb(window, cx);
                        })
                        .child("Decline")
                        .child(kbd_hint("Esc", look.lane, look.muted)),
                );
            }
            if let Some(cb) = this.on_allow.clone() {
                let fh = focus_handle.clone();
                left = left.child(
                    div()
                        .id(ElementId::from((this.id.clone(), "allow")))
                        .role(Role::Button)
                        .aria_label("Allow")
                        .test_support()
                        .h(px(32.))
                        .px(px(11.))
                        .rounded(px(10.))
                        .bg(look.strong)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.on_ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh.focus(window, cx);
                            cb(window, cx);
                        })
                        .child("Allow")
                        .child(kbd_hint(
                            "\u{23ce}",
                            look.on_ink.opacity(0.16),
                            look.on_ink.opacity(0.82),
                        )),
                );
            }
        }
        AgentMonitorState::Failed => {
            if let Some(cb) = this.on_retry.clone() {
                let fh = focus_handle.clone();
                left = left.child(
                    div()
                        .id(ElementId::from((this.id.clone(), "retry")))
                        .role(Role::Button)
                        .aria_label("Try again")
                        .test_support()
                        .h(px(32.))
                        .px(px(11.))
                        .rounded(px(10.))
                        .bg(look.strong)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.on_ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh.focus(window, cx);
                            cb(window, cx);
                        })
                        .child(icon_retry(look.on_ink))
                        .child("Try again"),
                );
            }
        }
        AgentMonitorState::Running => {
            if let Some(cb) = this.on_pause.clone() {
                let fh = focus_handle.clone();
                let hover_bg = look.lane;
                left = left.child(
                    div()
                        .id(ElementId::from((this.id.clone(), "pause")))
                        .role(Role::Button)
                        .aria_label("Pause")
                        .test_support()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh.focus(window, cx);
                            cb(window, cx);
                        })
                        .child(icon_pause(look.text))
                        .child("Pause"),
                );
            }
            if let Some(cb) = this.on_cancel.clone() {
                let fh = focus_handle.clone();
                let hover_bg = look.lane;
                left = left.child(
                    div()
                        .id(ElementId::from((this.id.clone(), "cancel")))
                        .role(Role::Button)
                        .aria_label("Cancel")
                        .test_support()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.text)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh.focus(window, cx);
                            cb(window, cx);
                        })
                        .child("Cancel"),
                );
            }
        }
        AgentMonitorState::Paused => {
            if let Some(cb) = this.on_resume.clone() {
                let fh = focus_handle.clone();
                let hover_bg = look.lane;
                left = left.child(
                    div()
                        .id(ElementId::from((this.id.clone(), "resume")))
                        .role(Role::Button)
                        .aria_label("Resume")
                        .test_support()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh.focus(window, cx);
                            cb(window, cx);
                        })
                        .child(icon_play(look.text))
                        .child("Resume"),
                );
            }
            if let Some(cb) = this.on_cancel.clone() {
                let fh = focus_handle.clone();
                let hover_bg = look.lane;
                left = left.child(
                    div()
                        .id(ElementId::from((this.id.clone(), "cancel")))
                        .role(Role::Button)
                        .aria_label("Cancel")
                        .test_support()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.text)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            fh.focus(window, cx);
                            cb(window, cx);
                        })
                        .child("Cancel"),
                );
            }
        }
        AgentMonitorState::Idle | AgentMonitorState::Finished | AgentMonitorState::Cancelled => {}
    }

    let started_count = this
        .steps
        .iter()
        .filter(|s| s.state != AgentStepState::Queued)
        .count();
    let total_count = this.steps.len();

    let mut right = div().flex().items_center().gap(px(6.));
    if total_count > 0 {
        right = right.child(
            div()
                .font(tnum_font.clone())
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(look.muted)
                .whitespace_nowrap()
                .child(format!("{started_count}/{total_count}")),
        );
    }

    if let Some(cb) = this.on_open_log.clone() {
        let fh = focus_handle.clone();
        let hover_bg = look.fill;
        right = right.child(
            div()
                .id(ElementId::from((this.id.clone(), "open-log")))
                .role(Role::Button)
                .aria_label("Open log")
                .test_support()
                .h(px(30.))
                .px(px(8.))
                .rounded(px(8.))
                .hover(move |s| s.bg(hover_bg))
                .flex()
                .items_center()
                .gap(px(3.))
                .cursor(CursorStyle::PointingHand)
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.text)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    fh.focus(window, cx);
                    cb(window, cx);
                })
                .child("Log")
                .child(icon_arrow_up_right(look.muted)),
        );
    }

    div()
        .w_full()
        .min_h(px(46.))
        .pt(px(8.))
        .pr(px(6.))
        .pb(px(4.))
        .pl(px(4.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .child(left)
        .child(right)
        .into_any_element()
}

fn render_folded(
    this: &AgentMonitor,
    state_entity: &Entity<MonitorState>,
    focus_handle: &FocusHandle,
    look: &Look,
    theme: &RiffTheme,
    tnum_medium: &gpui_kit::Font,
    elapsed_ms: u64,
) -> AnyElement {
    let tools = collect_folded_tools(&this.steps, this.state, this.ask.as_ref());
    let extra = tools.len().saturating_sub(4);
    let shown = &tools[extra..];

    let who_pill = div()
        .h(px(40.))
        .pl(px(5.))
        .pr(px(12.))
        .rounded(px(12.))
        .bg(look.card)
        .shadow(look.shadow.clone())
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .size(px(30.))
                .rounded(px(8.))
                .bg(look.lane)
                .flex()
                .items_center()
                .justify_center()
                .child(render_agent_mark(&this.agent, look.strong)),
        )
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.strong)
                .whitespace_nowrap()
                .child(this.agent.name.clone()),
        );

    let tools_el = (!shown.is_empty()).then(|| {
        let mut stack = div().flex().items_center().gap(px(6.));
        if extra > 0 {
            stack = stack.child(
                div()
                    .font(tnum_medium.clone())
                    .text_size(px(11.5))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(format!("+{extra}")),
            );
        }
        let mut tiles = div().flex().items_center();
        for (idx, tool) in shown.iter().enumerate() {
            let (tile_bg, icon_col, faded) = if tool.waiting {
                (look.amber_bg, look.amber, false)
            } else if tool.active {
                (look.card, look.strong, false)
            } else {
                (look.card, look.muted, true)
            };
            tiles = tiles.child(
                div()
                    .flex_none()
                    .size(px(26.))
                    .rounded(px(8.))
                    .when(idx > 0, |d| d.ml(px(-6.)))
                    .bg(tile_bg)
                    .shadow(look.shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .when(faded, |d| d.opacity(0.65))
                            .child(render_step_icon(
                                tool.icon.as_ref(),
                                tool.kind,
                                px(13.),
                                icon_col,
                            )),
                    ),
            );
        }
        stack.child(tiles)
    });

    let trailing: AnyElement = match this.state {
        AgentMonitorState::Finished => div()
            .h(px(24.))
            .px(px(8.))
            .rounded_full()
            .bg(look.green_bg)
            .flex()
            .items_center()
            .gap(px(4.))
            .font(tnum_medium.clone())
            .text_size(px(12.))
            .text_color(look.green)
            .whitespace_nowrap()
            .child(icon_check(look.green))
            .child(format_coarse(elapsed_ms))
            .into_any_element(),
        AgentMonitorState::Waiting => div()
            .h(px(24.))
            .px(px(8.))
            .rounded_full()
            .bg(look.amber_bg)
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.amber)
            .whitespace_nowrap()
            .child(icon_alert(look.amber))
            .child("Needs you")
            .into_any_element(),
        AgentMonitorState::Failed => div()
            .h(px(24.))
            .px(px(8.))
            .rounded_full()
            .bg(look.red_bg)
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.red)
            .whitespace_nowrap()
            .child(icon_x(look.red))
            .child("Failed")
            .into_any_element(),
        AgentMonitorState::Running | AgentMonitorState::Paused => div()
            .font(tnum_medium.clone())
            .text_size(px(12.5))
            .text_color(if this.state == AgentMonitorState::Paused {
                look.muted
            } else {
                look.text
            })
            .whitespace_nowrap()
            .child(format_clock(elapsed_ms))
            .into_any_element(),
        AgentMonitorState::Idle | AgentMonitorState::Cancelled => div()
            .text_size(px(12.5))
            .text_color(look.muted)
            .whitespace_nowrap()
            .child(this.state.label())
            .into_any_element(),
    };

    let st_exp = state_entity.clone();
    let fh_exp = focus_handle.clone();
    let mut bar = div()
        .id(this.id.clone())
        .role(Role::Button)
        .aria_label(format!("Expand {} monitor", this.agent.name))
        .test_support()
        .track_focus(focus_handle)
        .h(px(48.))
        .pt(px(4.))
        .pr(px(14.))
        .pb(px(4.))
        .pl(px(4.))
        .rounded(px(16.))
        .bg(look.tray)
        .font_family(theme.font_family.clone())
        .flex()
        .items_center()
        .gap(px(12.))
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            fh_exp.focus(window, cx);
            st_exp.update(cx, |s, cx| {
                s.folded = false;
                cx.notify();
            });
        });

    if let Some(w) = this.width {
        bar = bar.w(w);
    }

    bar.child(who_pill)
        .when_some(tools_el, |d, t| d.child(t))
        .child(trailing)
        .into_any_element()
}

fn kbd_hint(label: &'static str, bg: Hsla, fg: Hsla) -> AnyElement {
    div()
        .h(px(18.))
        .px(px(5.))
        .rounded(px(5.))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label)
        .into_any_element()
}

fn status_dot_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            paint_circle(bounds.center(), bounds.size.width * 0.5, color, window);
        },
    )
    .flex_none()
    .size(px(6.))
    .into_any_element()
}

fn render_agent_mark(agent: &AgentIdentity, color: Hsla) -> AnyElement {
    if let Some(MonitorIcon::Svg(path)) = &agent.mark {
        svg()
            .path(path.clone())
            .size(px(16.))
            .text_color(color)
            .into_any_element()
    } else {
        div()
            .text_size(px(13.))
            .line_height(px(16.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(agent.initial())
            .into_any_element()
    }
}

fn render_step_icon(
    icon: Option<&MonitorIcon>,
    kind: Option<AgentStepKind>,
    sz: Pixels,
    color: Hsla,
) -> AnyElement {
    if let Some(MonitorIcon::Svg(path)) = icon {
        return svg()
            .path(path.clone())
            .size(sz)
            .text_color(color)
            .into_any_element();
    }
    match kind.unwrap_or(AgentStepKind::Think) {
        AgentStepKind::Read => icon_kind_read(sz, color),
        AgentStepKind::Search => icon_kind_search(sz, color),
        AgentStepKind::Edit => icon_kind_edit(sz, color),
        AgentStepKind::Run => icon_kind_run(sz, color),
        AgentStepKind::Think => icon_kind_think(sz, color),
        AgentStepKind::Web => icon_kind_web(sz, color),
    }
}

fn render_hatch_segment(bg: Hsla, stripe: Hsla) -> AnyElement {
    div()
        .size_full()
        .bg(bg)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, (), window, _| {
                    window.with_content_mask(Some(ContentMask { bounds: b }), |win| {
                        let w = f32::from(b.size.width);
                        let h = f32::from(b.size.height);
                        let step = 6.0f32;
                        let mut x = -h;
                        while x < w + h {
                            let mut pb = PathBuilder::stroke(px(1.5));
                            pb.move_to(point(b.origin.x + px(x), b.origin.y + b.size.height));
                            pb.line_to(point(b.origin.x + px(x + h), b.origin.y));
                            if let Ok(path) = pb.build() {
                                win.paint_path(path, stripe);
                            }
                            x += step;
                        }
                    });
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_kind_read(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.4 / 16.0);
            let mut doc = PathBuilder::stroke(sw);
            doc.move_to(p(4.0, 2.5));
            doc.line_to(p(10.0, 2.5));
            doc.line_to(p(12.5, 5.0));
            doc.line_to(p(12.5, 13.5));
            doc.line_to(p(4.0, 13.5));
            doc.close();
            if let Ok(path) = doc.build() {
                window.paint_path(path, color);
            }
            for y in [7.5, 10.3] {
                let mut ln = PathBuilder::stroke(sw);
                ln.move_to(p(6.0, y));
                ln.line_to(p(10.5, y));
                if let Ok(path) = ln.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_kind_search(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.5 / 16.0);
            let r = b.size.width * (4.2 / 16.0);
            let c = p(7.0, 7.0);
            let mut ring = PathBuilder::stroke(sw);
            ring.move_to(point(c.x + r, c.y));
            ring.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
            ring.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
            if let Ok(path) = ring.build() {
                window.paint_path(path, color);
            }
            let mut handle = PathBuilder::stroke(sw);
            handle.move_to(p(10.2, 10.2));
            handle.line_to(p(13.5, 13.5));
            if let Ok(path) = handle.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_kind_edit(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.4 / 16.0);
            let mut pen = PathBuilder::stroke(sw);
            pen.move_to(p(3.0, 13.0));
            pen.line_to(p(5.8, 12.2));
            pen.line_to(p(13.0, 5.0));
            pen.line_to(p(11.0, 3.0));
            pen.line_to(p(3.8, 10.2));
            pen.close();
            if let Ok(path) = pen.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_kind_run(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.5 / 16.0);
            let mut chev = PathBuilder::stroke(sw);
            chev.move_to(p(3.0, 4.5));
            chev.line_to(p(7.0, 8.0));
            chev.line_to(p(3.0, 11.5));
            if let Ok(path) = chev.build() {
                window.paint_path(path, color);
            }
            let mut bar = PathBuilder::stroke(sw);
            bar.move_to(p(8.5, 11.5));
            bar.line_to(p(13.2, 11.5));
            if let Ok(path) = bar.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_kind_think(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(8.0, 1.8));
            pb.cubic_bezier_to(p(14.2, 8.0), p(8.6, 6.2), p(9.8, 7.4));
            pb.cubic_bezier_to(p(8.0, 14.2), p(9.8, 8.6), p(8.6, 9.8));
            pb.cubic_bezier_to(p(1.8, 8.0), p(7.4, 9.8), p(6.2, 8.6));
            pb.cubic_bezier_to(p(8.0, 1.8), p(6.2, 7.4), p(7.4, 6.2));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_kind_web(sz: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let sw = b.size.width * (1.35 / 16.0);
            let r = b.size.width * (5.6 / 16.0);
            let c = b.center();
            let mut outer = PathBuilder::stroke(sw);
            outer.move_to(point(c.x + r, c.y));
            outer.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
            outer.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
            if let Ok(path) = outer.build() {
                window.paint_path(path, color);
            }
            let mut eq = PathBuilder::stroke(sw);
            eq.move_to(p(2.6, 8.0));
            eq.line_to(p(13.4, 8.0));
            if let Ok(path) = eq.build() {
                window.paint_path(path, color);
            }
            let mut mer = PathBuilder::stroke(sw);
            mer.move_to(p(8.0, 2.4));
            mer.cubic_bezier_to(p(8.0, 13.6), p(11.0, 5.2), p(11.0, 10.8));
            mer.cubic_bezier_to(p(8.0, 2.4), p(5.0, 10.8), p(5.0, 5.2));
            if let Ok(path) = mer.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_collapse(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.4 / 14.0);
            let mut top = PathBuilder::stroke(sw);
            top.move_to(p(4.0, 4.5));
            top.line_to(p(7.0, 7.2));
            top.line_to(p(10.0, 4.5));
            if let Ok(path) = top.build() {
                window.paint_path(path, color);
            }
            let mut bot = PathBuilder::stroke(sw);
            bot.move_to(p(4.0, 9.8));
            bot.line_to(p(7.0, 7.1));
            bot.line_to(p(10.0, 9.8));
            if let Ok(path) = bot.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.5 / 12.0);
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(3.2, 3.2));
            a.line_to(p(8.8, 8.8));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(8.8, 3.2));
            c.line_to(p(3.2, 8.8));
            if let Ok(path) = c.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_check(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 12.0));
            pb.move_to(p(2.4, 6.2));
            pb.line_to(p(4.9, 8.8));
            pb.line_to(p(9.6, 3.5));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_alert(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.3 / 12.0);
            let mut tri = PathBuilder::stroke(sw);
            tri.move_to(p(6.0, 2.0));
            tri.line_to(p(10.6, 10.0));
            tri.line_to(p(1.4, 10.0));
            tri.close();
            if let Ok(path) = tri.build() {
                window.paint_path(path, color);
            }
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(6.0, 5.0));
            stem.line_to(p(6.0, 7.2));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            paint_circle(p(6.0, 8.6), b.size.width * (0.65 / 12.0), color, window);
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_pause(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.9 / 12.0);
            for x in [4.0, 8.0] {
                let mut bar = PathBuilder::stroke(sw);
                bar.move_to(p(x, 2.5));
                bar.line_to(p(x, 9.5));
                if let Ok(path) = bar.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_play(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(3.5, 2.2));
            pb.line_to(p(9.8, 6.0));
            pb.line_to(p(3.5, 9.8));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_retry(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.5 / 14.0);
            let r = b.size.width * (4.3 / 14.0);
            let mut arc = PathBuilder::stroke(sw);
            arc.move_to(p(10.8, 4.8));
            arc.arc_to(point(r, r), px(0.), true, false, p(10.8, 9.2));
            if let Ok(path) = arc.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(8.4, 4.8));
            head.line_to(p(11.2, 4.8));
            head.line_to(p(11.2, 2.0));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
    .into_any_element()
}

fn icon_arrow_up_right(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.4 / 12.0);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(3.2, 8.8));
            stem.line_to(p(8.8, 3.2));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(4.4, 3.2));
            head.line_to(p(8.8, 3.2));
            head.line_to(p(8.8, 7.6));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

//! riff-uiux `AgentTrail`: step-by-step agent execution trail with vertical
//! progress spine, branched substep S-curves, live running spinner/spark,
//! substep folding, and inline approval gates.

mod style;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, Edges,
    ElementId, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, TestSupportExt as _, TextRun, Window,
    canvas, div, font, point, px, quad, relative, size, svg,
};

use crate::paint::{Scale, mix, paint_circle, paint_focus_ring, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AGENT_BADGE_HEIGHT, AGENT_LOGO_SIZE, BRANCH_CURVE_H, BRANCH_WIRE_LEFT, BRANCH_WIRE_WIDTH,
    CHEVRON_SIZE, HEADER_HEIGHT, Look, MARKER_HEIGHT, MARKER_WIDTH, MAX_WIDTH, ROW_HEIGHT,
    SPINE_HALF_H, SPINE_LEFT, SPINE_WIDTH, SUB_HEIGHT, TOOL_ICON_SIZE, TOOL_SIZE,
};

const SPIN_PERIOD_MS: f32 = 900.;
const SHIMMER_PERIOD_MS: f32 = 1600.;
const SPARK_PERIOD_MS: f32 = 1800.;
const FOLD_THRESHOLD: usize = 6;
const FOLD_WINDOW: usize = 5;

pub type ExpandedChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
pub type StepActionHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Lifecycle state of a top-level [`TrailStep`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrailStepState {
    Done,
    Running,
    #[default]
    Pending,
    Waiting,
    Failed,
    Declined,
}

impl TrailStepState {
    fn is_progressed(self) -> bool {
        matches!(
            self,
            Self::Done | Self::Running | Self::Waiting | Self::Failed
        )
    }
}

/// Lifecycle state of a [`TrailSubstep`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrailSubstepState {
    Done,
    Running,
    #[default]
    Pending,
}

/// Duration value for a [`TrailStep`]: either milliseconds or pre-formatted text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrailDuration {
    Ms(u64),
    Text(SharedString),
}

impl From<u64> for TrailDuration {
    fn from(ms: u64) -> Self {
        Self::Ms(ms)
    }
}

impl From<&str> for TrailDuration {
    fn from(s: &str) -> Self {
        Self::Text(s.to_owned().into())
    }
}

impl From<String> for TrailDuration {
    fn from(s: String) -> Self {
        Self::Text(s.into())
    }
}

impl From<SharedString> for TrailDuration {
    fn from(s: SharedString) -> Self {
        Self::Text(s)
    }
}

/// Logo shown inside an agent badge or tool chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrailLogo {
    Svg(SharedString),
    Monogram {
        bg: u32,
        fg: u32,
        text: SharedString,
    },
}

/// Tool badge shown left of a [`TrailStep`] title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailTool {
    pub logo: TrailLogo,
    pub name: SharedString,
}

impl TrailTool {
    pub fn new(name: impl Into<SharedString>, logo: TrailLogo) -> Self {
        Self {
            logo,
            name: name.into(),
        }
    }

    pub fn svg(name: impl Into<SharedString>, path: impl Into<SharedString>) -> Self {
        Self::new(name, TrailLogo::Svg(path.into()))
    }
}

/// Agent identity chip rendered in the header when set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailAgent {
    pub name: SharedString,
    pub logo: Option<TrailLogo>,
}

impl TrailAgent {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            logo: None,
        }
    }

    pub fn logo(mut self, logo: TrailLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn logo_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(TrailLogo::Svg(path.into()));
        self
    }
}

/// One nested substep under a [`TrailStep`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailSubstep {
    pub id: Option<SharedString>,
    pub title: SharedString,
    pub state: TrailSubstepState,
    pub detail: Option<SharedString>,
}

impl TrailSubstep {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            title: title.into(),
            state: TrailSubstepState::Pending,
            detail: None,
        }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn state(mut self, state: TrailSubstepState) -> Self {
        self.state = state;
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// One top-level step in an [`AgentTrail`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailStep {
    pub id: SharedString,
    pub title: SharedString,
    pub state: TrailStepState,
    pub duration: Option<TrailDuration>,
    pub status: Option<SharedString>,
    pub started_at: Option<u64>,
    pub gate: bool,
    pub tool: Option<TrailTool>,
    pub ask: Option<SharedString>,
    pub substeps: Vec<TrailSubstep>,
}

impl TrailStep {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        state: TrailStepState,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            state,
            duration: None,
            status: None,
            started_at: None,
            gate: false,
            tool: None,
            ask: None,
            substeps: Vec::new(),
        }
    }

    pub fn duration(mut self, duration: impl Into<TrailDuration>) -> Self {
        self.duration = Some(duration.into());
        self
    }

    pub fn status(mut self, status: impl Into<SharedString>) -> Self {
        self.status = Some(status.into());
        self
    }

    pub fn started_at(mut self, epoch_ms: u64) -> Self {
        self.started_at = Some(epoch_ms);
        self
    }

    pub fn gate(mut self, gate: bool) -> Self {
        self.gate = gate;
        self
    }

    pub fn tool(mut self, tool: TrailTool) -> Self {
        self.tool = Some(tool);
        self
    }

    pub fn ask(mut self, ask: impl Into<SharedString>) -> Self {
        self.ask = Some(ask.into());
        self
    }

    pub fn substeps(mut self, substeps: impl IntoIterator<Item = TrailSubstep>) -> Self {
        self.substeps = substeps.into_iter().collect();
        self
    }
}

/// Customizable copy for [`AgentTrail`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentTrailLabels {
    pub title: SharedString,
    pub running: SharedString,
    pub approval: SharedString,
    pub waiting: SharedString,
    pub failed: SharedString,
    pub declined: SharedString,
    pub done: SharedString,
    pub pending: SharedString,
    pub empty: SharedString,
    pub untitled: SharedString,
    pub earlier: SharedString,
    pub more: SharedString,
    pub fewer: SharedString,
    pub approve: SharedString,
    pub decline: SharedString,
}

impl Default for AgentTrailLabels {
    fn default() -> Self {
        Self {
            title: "Progress".into(),
            running: "Working".into(),
            approval: "Approval".into(),
            waiting: "Needs you".into(),
            failed: "Failed".into(),
            declined: "Declined".into(),
            done: "Done".into(),
            pending: "Up next".into(),
            empty: "No steps yet".into(),
            untitled: "Untitled step".into(),
            earlier: "earlier".into(),
            more: "more".into(),
            fewer: "Show fewer".into(),
            approve: "Approve".into(),
            decline: "Decline".into(),
        }
    }
}

/// Pinned visual/animation overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct AgentTrailPin {
    pub freeze: Option<Duration>,
    pub hover_row: Option<SharedString>,
    pub focus_row: Option<SharedString>,
    pub open_asks: Vec<SharedString>,
    pub unfolded_substeps: Vec<SharedString>,
}

/// Formats elapsed milliseconds matching `agent-trail.tsx`'s `a(ms)`:
/// `<1s`, `18s`, `1m`, `1m 14s`, `2h 0m`, `1d 3h`.
pub fn format_duration(ms: u64) -> String {
    if ms < 1000 {
        return "<1s".to_owned();
    }
    let total_s = ms / 1000;
    if total_s < 60 {
        return format!("{total_s}s");
    }
    let total_m = total_s / 60;
    let s = total_s % 60;
    if total_m < 60 {
        return if s == 0 {
            format!("{total_m}m")
        } else {
            format!("{total_m}m {s}s")
        };
    }
    let total_h = total_m / 60;
    let m = total_m % 60;
    if total_h < 24 {
        format!("{total_h}h {m}m")
    } else {
        format!("{}d {}h", total_h / 24, total_h % 24)
    }
}

/// Middle-truncates a substep detail path keeping the start, `"…"`, and the
/// last `ceil(max * 0.62)` characters (14 for default `max = 22`).
pub fn truncate_detail(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_owned();
    }
    if max <= 1 {
        return "…".to_owned();
    }
    let tail_len = ((max as f32) * 0.62).ceil() as usize;
    let tail_len = tail_len.min(max - 1);
    let head_len = max.saturating_sub(tail_len + 1);
    let mut out = String::with_capacity(text.len());
    for &c in &chars[..head_len] {
        out.push(c);
    }
    out.push('…');
    for &c in &chars[chars.len() - tail_len..] {
        out.push(c);
    }
    out
}

/// Computes the visible `[start..end)` substep window when folding (>6 items).
pub(crate) fn substep_window(subs: &[TrailSubstep], unfolded: bool) -> (usize, usize) {
    let n = subs.len();
    if unfolded || n <= FOLD_THRESHOLD {
        return (0, n);
    }
    let start = if let Some(run_idx) = subs
        .iter()
        .position(|s| s.state == TrailSubstepState::Running)
    {
        run_idx.saturating_sub(2).min(n - FOLD_WINDOW)
    } else {
        n - FOLD_WINDOW
    };
    (start, start + FOLD_WINDOW)
}

struct TrailState {
    expanded: BTreeSet<SharedString>,
    initialized: bool,
    unfolded: BTreeSet<SharedString>,
    open_asks: BTreeSet<SharedString>,
    hovered_row: Option<SharedString>,
    started: Instant,
    _clock_task: Option<Task<()>>,
}

impl TrailState {
    fn new(steps: &[TrailStep], pin: Option<&AgentTrailPin>) -> Self {
        let mut expanded = BTreeSet::new();
        for s in steps {
            if s.state == TrailStepState::Running && !s.substeps.is_empty() {
                expanded.insert(s.id.clone());
            }
        }
        let mut open_asks = BTreeSet::new();
        let mut unfolded = BTreeSet::new();
        if let Some(p) = pin {
            for id in &p.open_asks {
                open_asks.insert(id.clone());
            }
            for id in &p.unfolded_substeps {
                unfolded.insert(id.clone());
            }
        }
        Self {
            expanded,
            initialized: true,
            unfolded,
            open_asks,
            hovered_row: None,
            started: Instant::now(),
            _clock_task: None,
        }
    }

    fn ensure_clock(&mut self, needs_clock: bool, cx: &mut Context<Self>) {
        if needs_clock && self._clock_task.is_none() {
            self._clock_task = Some(cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(500))
                        .await;
                    let alive = weak
                        .update(cx, |_, cx| {
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !alive {
                        break;
                    }
                }
            }));
        } else if !needs_clock {
            self._clock_task = None;
        }
    }
}

/// Step-by-step agent execution trail matching riff-uiux's `AgentTrail`.
#[derive(IntoElement)]
pub struct AgentTrail {
    id: ElementId,
    steps: Vec<TrailStep>,
    title: Option<SharedString>,
    agent: Option<TrailAgent>,
    expanded: Option<Vec<SharedString>>,
    on_expanded_change: Option<ExpandedChangeHandler>,
    on_approve: Option<StepActionHandler>,
    on_decline: Option<StepActionHandler>,
    labels: AgentTrailLabels,
    now_ms: Option<u64>,
    width: Option<Pixels>,
    pin: Option<AgentTrailPin>,
}

impl AgentTrail {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = TrailStep>) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().collect(),
            title: None,
            agent: None,
            expanded: None,
            on_expanded_change: None,
            on_approve: None,
            on_decline: None,
            labels: AgentTrailLabels::default(),
            now_ms: None,
            width: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn agent(mut self, agent: TrailAgent) -> Self {
        self.agent = Some(agent);
        self
    }

    pub fn expanded(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.expanded = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    pub fn on_expanded_change(
        mut self,
        f: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_expanded_change = Some(Rc::new(f));
        self
    }

    pub fn on_approve(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_approve = Some(Rc::new(f));
        self
    }

    pub fn on_decline(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_decline = Some(Rc::new(f));
        self
    }

    pub fn labels(mut self, labels: AgentTrailLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Deterministic clock in epoch milliseconds for running `started_at` steps.
    pub fn now(mut self, now_ms: u64) -> Self {
        self.now_ms = Some(now_ms);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentTrailPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl RenderOnce for AgentTrail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();

        let state: Entity<TrailState> = window.use_keyed_state(
            ElementId::Name(format!("{}-st", self.id).into()),
            cx,
            |_, _| TrailState::new(&self.steps, pin.as_ref()),
        );

        let has_running = self
            .steps
            .iter()
            .any(|s| s.state == TrailStepState::Running);
        let needs_live_clock = self.now_ms.is_none()
            && pin.as_ref().and_then(|p| p.freeze).is_none()
            && self
                .steps
                .iter()
                .any(|s| s.state == TrailStepState::Running && s.started_at.is_some());

        let (internal_expanded, unfolded, open_asks, hovered_row, started) =
            state.update(cx, |s, cx| {
                if !s.initialized {
                    *s = TrailState::new(&self.steps, pin.as_ref());
                }
                s.ensure_clock(needs_live_clock, cx);
                (
                    s.expanded.clone(),
                    s.unfolded.clone(),
                    s.open_asks.clone(),
                    s.hovered_row.clone(),
                    s.started,
                )
            });

        let expanded_set: BTreeSet<SharedString> = match &self.expanded {
            Some(list) => list.iter().cloned().collect(),
            None => internal_expanded,
        };

        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if has_running && pin.as_ref().and_then(|p| p.freeze).is_none() {
            window.request_animation_frame();
        }

        let spin_phase = (anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS;
        let shimmer_phase = (anim_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS;
        let spark_phase = (anim_ms % SPARK_PERIOD_MS) / SPARK_PERIOD_MS;
        let now_ms = self.now_ms.unwrap_or_else(current_epoch_ms);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let done_count = self
            .steps
            .iter()
            .filter(|s| s.state == TrailStepState::Done)
            .count();
        let total_count = self.steps.len();

        let header = self.title.as_ref().map(|title| {
            let agent_badge = self.agent.as_ref().map(|ag| {
                let has_logo = ag.logo.is_some();
                div()
                    .flex_none()
                    .h(AGENT_BADGE_HEIGHT)
                    .px(if has_logo { px(7.) } else { px(8.) })
                    .rounded(px(5.))
                    .bg(look.hover)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .when_some(ag.logo.as_ref(), |d, logo| {
                        d.child(render_logo(logo, AGENT_LOGO_SIZE, look.text))
                    })
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.text)
                            .whitespace_nowrap()
                            .child(ag.name.clone()),
                    )
            });

            div()
                .h(HEADER_HEIGHT)
                .px(px(12.))
                .pb(px(2.))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(look.strong)
                        .child(title.clone()),
                )
                .when_some(agent_badge, |d, badge| d.child(badge))
                .child(
                    div()
                        .flex_none()
                        .font(tnum_font.clone())
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(format!("{done_count}/{total_count}")),
                )
        });

        let has_approval_handlers = self.on_approve.is_some() || self.on_decline.is_some();
        let controlled_expanded = self.expanded.is_some();

        let mut card = div()
            .w_full()
            .py(px(6.))
            .px(px(4.))
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col();

        if self.steps.is_empty() {
            card = card.child(
                div()
                    .py(px(8.))
                    .px(px(10.))
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(self.labels.empty.clone()),
            );
        } else {
            let n_steps = self.steps.len();
            for (idx, step) in self.steps.iter().enumerate() {
                let has_subs = !step.substeps.is_empty();
                let branch_open = has_subs && expanded_set.contains(&step.id);
                let prev_branch_open = idx > 0
                    && !self.steps[idx - 1].substeps.is_empty()
                    && expanded_set.contains(&self.steps[idx - 1].id);
                let has_next = idx + 1 < n_steps;

                let can_open_ask = step.state == TrailStepState::Waiting
                    && !has_subs
                    && (has_approval_handlers || step.ask.is_some());
                let ask_open = can_open_ask && open_asks.contains(&step.id);

                let in_on = idx > 0
                    && self.steps[idx - 1].state.is_progressed()
                    && step.state.is_progressed();
                let out_on = has_next
                    && step.state == TrailStepState::Done
                    && self.steps[idx + 1].state.is_progressed();

                let show_spine_in = idx > 0 && !prev_branch_open;
                let show_spine_out = has_next && !branch_open;

                let is_hovered = hovered_row.as_ref() == Some(&step.id)
                    || pin
                        .as_ref()
                        .and_then(|p| p.hover_row.as_ref())
                        .is_some_and(|h| h == &step.id);
                let is_focused = pin
                    .as_ref()
                    .and_then(|p| p.focus_row.as_ref())
                    .is_some_and(|f| f == &step.id);

                let interactive_row = has_subs || can_open_ask;
                let title_text = if step.title.is_empty() {
                    self.labels.untitled.clone()
                } else {
                    step.title.clone()
                };
                let title_color = if step.title.is_empty() {
                    look.faint
                } else {
                    match step.state {
                        TrailStepState::Running
                        | TrailStepState::Failed
                        | TrailStepState::Waiting => look.ink,
                        TrailStepState::Done => look.text,
                        TrailStepState::Pending | TrailStepState::Declined => look.muted,
                    }
                };
                let is_declined = step.state == TrailStepState::Declined;
                let strike_w = if is_declined {
                    let run = TextRun {
                        len: title_text.len(),
                        font: font(theme.font_family.clone()),
                        color: title_color,
                        ..Default::default()
                    };
                    Some(
                        window
                            .text_system()
                            .shape_line(title_text.clone(), px(14.), &[run], None)
                            .width,
                    )
                } else {
                    None
                };

                let title_el = div()
                    .relative()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(title_color)
                    .child(title_text.clone())
                    .when_some(strike_w, |d, tw| {
                        d.child(
                            div().absolute().inset_0().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        let w = tw.min(bounds.size.width);
                                        let y = bounds.top() + bounds.size.height * 0.56;
                                        window.paint_quad(quad(
                                            Bounds::new(point(bounds.left(), y), size(w, px(1.2))),
                                            Corners::default(),
                                            title_color,
                                            Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            BorderStyle::Solid,
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                        )
                    });

                let chevron_visible = has_subs && (is_hovered || is_focused || branch_open);
                let title_group = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(title_el)
                    .when(chevron_visible, |d| {
                        d.child(chevron_el(branch_open, look.muted))
                    });

                // Right meta slot
                let right_meta: Option<AnyElement> = match step.state {
                    TrailStepState::Running => {
                        let status_text = step
                            .status
                            .clone()
                            .unwrap_or_else(|| self.labels.running.clone());
                        let clock_text = step
                            .started_at
                            .map(|start| format_duration(now_ms.saturating_sub(start)))
                            .or_else(|| step.duration.as_ref().map(format_trail_duration));

                        let status_el = shimmer_inline_el(
                            status_text,
                            theme.font_family.clone(),
                            px(12.),
                            px(18.),
                            look.accent,
                            look.shine,
                            Some(shimmer_phase),
                            window,
                        );
                        Some(
                            div()
                                .flex_none()
                                .max_w(relative(0.4))
                                .pl(px(8.))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(status_el)
                                .when_some(clock_text, |d, txt| {
                                    d.child(
                                        div()
                                            .font(tnum_font.clone())
                                            .text_size(px(12.))
                                            .line_height(px(18.))
                                            .text_color(look.faint)
                                            .whitespace_nowrap()
                                            .child(txt),
                                    )
                                })
                                .into_any_element(),
                        )
                    }
                    TrailStepState::Waiting => {
                        let badge_label = self.labels.waiting.clone();
                        let clickable_badge = has_approval_handlers && !has_subs;
                        let st_badge = state.clone();
                        let sid_badge = step.id.clone();
                        let badge = div()
                            .id(ElementId::Name(
                                format!("{}-wait-{}", self.id, step.id).into(),
                            ))
                            .when(clickable_badge, |d| {
                                d.role(Role::Button)
                                    .aria_label(badge_label.clone())
                                    .cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, _, cx| {
                                        st_badge.update(cx, |s, cx| {
                                            if !s.open_asks.remove(&sid_badge) {
                                                s.open_asks.insert(sid_badge.clone());
                                            }
                                            cx.notify();
                                        });
                                    })
                            })
                            .h(px(20.))
                            .px(px(7.))
                            .rounded(px(6.))
                            .bg(look.badge_wash)
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(16.))
                            .text_color(look.badge)
                            .whitespace_nowrap()
                            .child(badge_label)
                            .when(clickable_badge, |d| {
                                d.child(chevron_el(ask_open, look.badge))
                            })
                            .test_support();
                        Some(div().flex_none().pl(px(8.)).child(badge).into_any_element())
                    }
                    TrailStepState::Pending if step.gate => Some(
                        div()
                            .flex_none()
                            .pl(px(8.))
                            .child(
                                div()
                                    .h(px(20.))
                                    .px(px(7.))
                                    .rounded(px(6.))
                                    .bg(look.badge_wash)
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(16.))
                                    .text_color(look.badge)
                                    .whitespace_nowrap()
                                    .child(self.labels.approval.clone()),
                            )
                            .into_any_element(),
                    ),
                    TrailStepState::Failed => Some(
                        div()
                            .flex_none()
                            .pl(px(8.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.red)
                            .whitespace_nowrap()
                            .child(self.labels.failed.clone())
                            .into_any_element(),
                    ),
                    TrailStepState::Declined => Some(
                        div()
                            .flex_none()
                            .pl(px(8.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(self.labels.declined.clone())
                            .into_any_element(),
                    ),
                    TrailStepState::Done => step.duration.as_ref().map(|dur| {
                        div()
                            .flex_none()
                            .pl(px(8.))
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.faint)
                            .whitespace_nowrap()
                            .child(format_trail_duration(dur))
                            .into_any_element()
                    }),
                    TrailStepState::Pending => None,
                };

                let tool_el = step.tool.as_ref().map(|tool| {
                    div()
                        .flex_none()
                        .mr(px(6.))
                        .size(TOOL_SIZE)
                        .rounded_full()
                        .bg(look.card)
                        .border_1()
                        .border_color(look.divider)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(step.state == TrailStepState::Pending, |d| d.opacity(0.55))
                        .child(render_logo(&tool.logo, TOOL_ICON_SIZE, look.text))
                });

                let row_id = ElementId::Name(format!("{}-step-{}", self.id, step.id).into());
                let st_hover = state.clone();
                let sid_hover = step.id.clone();
                let st_click = state.clone();
                let sid_click = step.id.clone();
                let on_exp = self.on_expanded_change.clone();
                let current_exp = expanded_set.clone();

                let mut row = div()
                    .id(row_id)
                    .relative()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .when(is_hovered && interactive_row, |d| d.bg(look.hover))
                    .when(interactive_row, |d| {
                        d.role(Role::Button)
                            .aria_label(title_text.clone())
                            .cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(look.hover))
                            .on_hover(move |h, _, cx| {
                                st_hover.update(cx, |s, cx| {
                                    let next = if *h {
                                        Some(sid_hover.clone())
                                    } else if s.hovered_row.as_ref() == Some(&sid_hover) {
                                        None
                                    } else {
                                        s.hovered_row.clone()
                                    };
                                    if s.hovered_row != next {
                                        s.hovered_row = next;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.prevent_default();
                            })
                            .on_click(move |_, window, cx| {
                                if has_subs {
                                    let mut next = current_exp.clone();
                                    if !next.remove(&sid_click) {
                                        next.insert(sid_click.clone());
                                    }
                                    if !controlled_expanded {
                                        st_click.update(cx, |s, cx| {
                                            s.expanded = next.clone();
                                            cx.notify();
                                        });
                                    }
                                    if let Some(cb) = &on_exp {
                                        let list: Vec<SharedString> = next.into_iter().collect();
                                        cb(&list, window, cx);
                                    }
                                } else if can_open_ask {
                                    st_click.update(cx, |s, cx| {
                                        if !s.open_asks.remove(&sid_click) {
                                            s.open_asks.insert(sid_click.clone());
                                        }
                                        cx.notify();
                                    });
                                }
                            })
                    })
                    // Incoming vertical spine above marker
                    .when(show_spine_in, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(SPINE_LEFT)
                                .top(px(0.))
                                .w(SPINE_WIDTH)
                                .h(SPINE_HALF_H)
                                .bg(if in_on { look.accent } else { look.line }),
                        )
                    })
                    // Outgoing vertical spine below marker
                    .when(show_spine_out, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(SPINE_LEFT)
                                .bottom(px(0.))
                                .w(SPINE_WIDTH)
                                .h(SPINE_HALF_H)
                                .bg(if out_on { look.accent } else { look.line }),
                        )
                    })
                    .child(marker_el(step.state, step.gate, spin_phase, look.clone()))
                    .when_some(tool_el, |d, t| d.child(t))
                    .child(title_group)
                    .when_some(right_meta, |d, m| d.child(m));

                if is_focused {
                    let focus_col = look.focus;
                    row = row.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                paint_focus_ring(
                                    bounds,
                                    px(6.),
                                    focus_col,
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    window,
                                );
                            },
                        )
                        .absolute()
                        .inset_0(),
                    );
                }

                card = card.child(row.test_support());

                // Inline approval ask panel for waiting step
                if ask_open {
                    let sid_ap = step.id.clone();
                    let sid_dc = step.id.clone();
                    let on_ap = self.on_approve.clone();
                    let on_dc = self.on_decline.clone();
                    let st_ap = state.clone();
                    let st_dc = state.clone();

                    let decline_btn = div()
                        .id(ElementId::Name(
                            format!("{}-decline-{}", self.id, step.id).into(),
                        ))
                        .role(Role::Button)
                        .aria_label(self.labels.decline.clone())
                        .test_support()
                        .h(px(26.))
                        .px(px(10.))
                        .rounded(px(7.))
                        .bg(look.card)
                        .shadow(look.btn_shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .hover(move |s| s.bg(look.hover))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_dc.update(cx, |s, cx| {
                                s.open_asks.remove(&sid_dc);
                                cx.notify();
                            });
                            if let Some(cb) = &on_dc {
                                cb(sid_dc.as_ref(), window, cx);
                            }
                        })
                        .child(self.labels.decline.clone());

                    let approve_btn = div()
                        .id(ElementId::Name(
                            format!("{}-approve-{}", self.id, step.id).into(),
                        ))
                        .role(Role::Button)
                        .aria_label(self.labels.approve.clone())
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
                            st_ap.update(cx, |s, cx| {
                                s.open_asks.remove(&sid_ap);
                                cx.notify();
                            });
                            if let Some(cb) = &on_ap {
                                cb(sid_ap.as_ref(), window, cx);
                            }
                        })
                        .child(self.labels.approve.clone());

                    let ask_panel = div()
                        .relative()
                        .w_full()
                        .pl(px(40.))
                        .pr(px(8.))
                        .py(px(4.))
                        .when(has_next, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .left(SPINE_LEFT)
                                    .top(px(0.))
                                    .bottom(px(0.))
                                    .w(SPINE_WIDTH)
                                    .bg(if out_on { look.accent } else { look.line }),
                            )
                        })
                        .child(
                            div()
                                .p(px(10.))
                                .rounded(px(8.))
                                .bg(look.hover)
                                .border_1()
                                .border_color(look.divider)
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .when_some(step.ask.as_ref(), |d, text| {
                                    d.child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(18.))
                                            .text_color(look.text)
                                            .child(text.clone()),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_end()
                                        .gap(px(6.))
                                        .child(decline_btn)
                                        .child(approve_btn),
                                ),
                        );

                    card = card.child(ask_panel);
                }

                // Open substeps branch with S-curves and optional spark
                if branch_open {
                    let is_unfolded = unfolded.contains(&step.id);
                    let total_subs = step.substeps.len();
                    let (win_start, win_end) = substep_window(&step.substeps, is_unfolded);
                    let hidden_before = win_start;
                    let hidden_after = total_subs.saturating_sub(win_end);
                    let show_fewer = is_unfolded && total_subs > FOLD_THRESHOLD;

                    let mut sub_rows: Vec<AnyElement> = Vec::new();
                    let mut running_row_idx: Option<usize> = None;

                    if show_fewer {
                        let st_f = state.clone();
                        let sid_f = step.id.clone();
                        let fewer_label = self.labels.fewer.clone();
                        sub_rows.push(fold_toggle_row(
                            ElementId::Name(format!("{}-fewer-{}", self.id, step.id).into()),
                            fewer_label,
                            look.clone(),
                            move |cx| {
                                st_f.update(cx, |s, cx| {
                                    s.unfolded.remove(&sid_f);
                                    cx.notify();
                                });
                            },
                        ));
                    } else if hidden_before > 0 {
                        let st_e = state.clone();
                        let sid_e = step.id.clone();
                        let label: SharedString =
                            format!("+{hidden_before} {}", self.labels.earlier).into();
                        sub_rows.push(fold_toggle_row(
                            ElementId::Name(format!("{}-earlier-{}", self.id, step.id).into()),
                            label,
                            look.clone(),
                            move |cx| {
                                st_e.update(cx, |s, cx| {
                                    s.unfolded.insert(sid_e.clone());
                                    cx.notify();
                                });
                            },
                        ));
                    }

                    for sub in &step.substeps[win_start..win_end] {
                        let row_pos = sub_rows.len();
                        if sub.state == TrailSubstepState::Running {
                            running_row_idx = Some(row_pos);
                        }
                        sub_rows.push(substep_row_el(
                            sub,
                            step.state == TrailStepState::Done,
                            look.clone(),
                        ));
                    }

                    if !is_unfolded && hidden_after > 0 {
                        let st_m = state.clone();
                        let sid_m = step.id.clone();
                        let label: SharedString =
                            format!("+{hidden_after} {}", self.labels.more).into();
                        sub_rows.push(fold_toggle_row(
                            ElementId::Name(format!("{}-more-{}", self.id, step.id).into()),
                            label,
                            look.clone(),
                            move |cx| {
                                st_m.update(cx, |s, cx| {
                                    s.unfolded.insert(sid_m.clone());
                                    cx.notify();
                                });
                            },
                        ));
                    }

                    let row_count = sub_rows.len();
                    let branch_on = out_on || step.state == TrailStepState::Done;
                    let is_step_running = step.state == TrailStepState::Running;
                    let line_col = look.line;
                    let accent_col = look.accent;

                    // Extra vertical padding: top 6px (so 8px above + 6px = 14px S-curve)
                    // and bottom 6px when `has_next` (so 6px + 8px below = 14px return curve).
                    let top_pad = px(6.);
                    let bot_pad = if has_next { px(6.) } else { px(0.) };

                    let wire = canvas(
                        |_, _, _| {},
                        move |bounds: Bounds<Pixels>, (), window, _| {
                            paint_branch_wire(
                                bounds,
                                row_count,
                                has_next,
                                branch_on,
                                is_step_running,
                                running_row_idx,
                                spark_phase,
                                line_col,
                                accent_col,
                                window,
                            );
                        },
                    )
                    .absolute()
                    .left(BRANCH_WIRE_LEFT)
                    .top(-SPINE_HALF_H)
                    .bottom(if has_next { -SPINE_HALF_H } else { px(0.) })
                    .w(BRANCH_WIRE_WIDTH);

                    let branch = div()
                        .relative()
                        .w_full()
                        .pt(top_pad)
                        .pb(bot_pad)
                        .flex()
                        .flex_col()
                        .child(wire)
                        .children(sub_rows);

                    card = card.child(branch);
                }
            }
        }

        let aria_label = self
            .title
            .clone()
            .unwrap_or_else(|| self.labels.title.clone());

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(aria_label)
            .test_support()
            .p(px(4.))
            .rounded(px(16.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col();

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root.when_some(header, |d, h| d.child(h)).child(card)
    }
}

fn format_trail_duration(dur: &TrailDuration) -> String {
    match dur {
        TrailDuration::Ms(ms) => format_duration(*ms),
        TrailDuration::Text(s) => s.to_string(),
    }
}

fn render_logo(logo: &TrailLogo, sz: Pixels, fallback_color: Hsla) -> AnyElement {
    match logo {
        TrailLogo::Svg(path) => svg()
            .path(path.clone())
            .size(sz)
            .text_color(fallback_color)
            .into_any_element(),
        TrailLogo::Monogram { bg, fg, text } => div()
            .flex_none()
            .size(sz)
            .rounded(px(3.))
            .bg(gpui_kit::rgb(*bg))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(8.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(gpui_kit::rgb(*fg))
            .child(text.clone())
            .into_any_element(),
    }
}

fn fold_toggle_row(
    id: ElementId,
    label: SharedString,
    look: Look,
    on_click: impl Fn(&mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .test_support()
        .h(SUB_HEIGHT)
        .pl(px(40.))
        .pr(px(8.))
        .rounded(px(5.))
        .flex()
        .items_center()
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(look.muted)
        .cursor(CursorStyle::PointingHand)
        .hover(move |s| s.text_color(look.ink).bg(look.hover))
        .on_mouse_down(MouseButton::Left, |_, window, _| {
            window.prevent_default();
        })
        .on_click(move |_, _, cx| on_click(cx))
        .child(label)
        .into_any_element()
}

fn substep_row_el(sub: &TrailSubstep, parent_done: bool, look: Look) -> AnyElement {
    let is_running = sub.state == TrailSubstepState::Running;
    let is_pending = sub.state == TrailSubstepState::Pending;
    let title_col = if is_running {
        look.ink
    } else if is_pending {
        look.muted
    } else {
        look.text
    };

    let dot = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let c = bounds.center();
            let r = px(2.5);
            if is_running || parent_done {
                paint_circle(c, r, look.accent, window);
            } else if is_pending {
                paint_circle(c, r, look.card, window);
                stroke_circle(c, px(2.0), px(1.1), look.faint, window);
            } else {
                paint_circle(c, r, look.faint, window);
            }
        },
    )
    .flex_none()
    .size(px(5.));

    let detail_el = sub.detail.as_ref().map(|det| {
        div()
            .flex_none()
            .pl(px(8.))
            .text_size(px(11.))
            .line_height(px(16.))
            .text_color(look.faint)
            .whitespace_nowrap()
            .child(truncate_detail(det.as_ref(), 22))
    });

    div()
        .w_full()
        .h(SUB_HEIGHT)
        .pl(px(26.5))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(dot)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(title_col)
                .child(sub.title.clone()),
        )
        .when_some(detail_el, |d, det| d.child(det))
        .into_any_element()
}

fn marker_el(state: TrailStepState, gate: bool, spin_phase: f32, look: Look) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            // 16x16 circle centered at (x + 9, y + 8) inside 18x16 box
            let ox = bounds.origin.x + px(1.);
            let oy = bounds.origin.y;
            let p = |x: f32, y: f32| point(ox + px(x), oy + px(y));
            let c = p(8., 8.);

            match state {
                TrailStepState::Done => {
                    paint_circle(c, px(8.), look.wash, window);
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(p(5., 8.3));
                    pb.line_to(p(7., 10.2));
                    pb.line_to(p(11., 6.));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, look.accent);
                    }
                }
                TrailStepState::Running => {
                    paint_circle(c, px(8.), look.card, window);
                    stroke_circle(c, px(6.25), px(1.5), look.wash, window);
                    let start = spin_phase * TAU - FRAC_PI_2;
                    let sweep = TAU * 0.28;
                    stroke_arc(c, px(6.25), start, sweep, px(1.6), look.accent, window);
                }
                TrailStepState::Pending if gate => {
                    paint_circle(c, px(8.), look.card, window);
                    let dashes = 8;
                    let step = TAU / dashes as f32;
                    for i in 0..dashes {
                        let a0 = i as f32 * step - FRAC_PI_2;
                        stroke_arc(c, px(6.25), a0, step * 0.52, px(1.5), look.orange, window);
                    }
                }
                TrailStepState::Pending => {
                    paint_circle(c, px(8.), look.card, window);
                    stroke_circle(c, px(6.25), px(1.5), look.line, window);
                }
                TrailStepState::Waiting => {
                    paint_circle(c, px(8.), look.badge_wash, window);
                    for bx in [6.3f32, 9.7f32] {
                        let mut pb = PathBuilder::stroke(px(1.6));
                        pb.move_to(p(bx, 5.2));
                        pb.line_to(p(bx, 10.8));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, look.badge);
                        }
                    }
                }
                TrailStepState::Failed => {
                    paint_circle(c, px(8.), look.red_wash, window);
                    let mut pb1 = PathBuilder::stroke(px(1.6));
                    pb1.move_to(p(5.5, 5.5));
                    pb1.line_to(p(10.5, 10.5));
                    if let Ok(path) = pb1.build() {
                        window.paint_path(path, look.red);
                    }
                    let mut pb2 = PathBuilder::stroke(px(1.6));
                    pb2.move_to(p(10.5, 5.5));
                    pb2.line_to(p(5.5, 10.5));
                    if let Ok(path) = pb2.build() {
                        window.paint_path(path, look.red);
                    }
                }
                TrailStepState::Declined => {
                    paint_circle(c, px(8.), look.hover, window);
                    stroke_circle(c, px(6.75), px(1.2), look.divider, window);
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(p(5.3, 8.));
                    pb.line_to(p(10.7, 8.));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, look.muted);
                    }
                }
            }
        },
    )
    .flex_none()
    .w(MARKER_WIDTH)
    .h(MARKER_HEIGHT)
    .mr(px(14.))
    .into_any_element()
}

fn stroke_circle(
    center: Point<Pixels>,
    r: Pixels,
    width: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    stroke_arc(center, r, 0., TAU, width, color, window);
}

fn stroke_arc(
    center: Point<Pixels>,
    r: Pixels,
    start: f32,
    sweep: f32,
    width: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let steps = ((sweep.abs() / TAU) * 32.).ceil().max(4.) as usize;
    let mut pb = PathBuilder::stroke(width);
    for i in 0..=steps {
        let a = start + sweep * (i as f32 / steps as f32);
        let pt = point(center.x + r * a.cos(), center.y + r * a.sin());
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn eval_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    t: f32,
) -> (f32, f32) {
    let u = 1. - t;
    let u2 = u * u;
    let t2 = t * t;
    let x = u2 * u * p0.0 + 3. * u2 * t * p1.0 + 3. * u * t2 * p2.0 + t2 * t * p3.0;
    let y = u2 * u * p0.1 + 3. * u2 * t * p1.1 + 3. * u * t2 * p2.1 + t2 * t * p3.1;
    (x, y)
}

#[allow(clippy::too_many_arguments)]
fn paint_branch_wire(
    bounds: Bounds<Pixels>,
    row_count: usize,
    has_next: bool,
    branch_on: bool,
    is_running: bool,
    running_row_idx: Option<usize>,
    spark_phase: f32,
    line_col: Hsla,
    accent_col: Hsla,
    window: &mut Window,
) {
    let ox = f32::from(bounds.origin.x);
    let oy = f32::from(bounds.origin.y);
    let total_h = f32::from(bounds.size.height);
    let curve_h = f32::from(BRANCH_CURVE_H);
    let sub_h = f32::from(SUB_HEIGHT);
    let pt = |(x, y): (f32, f32)| point(px(ox + x), px(oy + y));

    let base_col = if branch_on { accent_col } else { line_col };

    // Top S-curve: M9 0 C9 8 21 6 21 14
    let mut top_pts = Vec::with_capacity(17);
    for i in 0..=16 {
        top_pts.push(eval_cubic(
            (9., 0.),
            (9., 8.),
            (21., 6.),
            (21., curve_h),
            i as f32 / 16.,
        ));
    }

    let spine_top = curve_h;
    let spine_bot = if has_next {
        (total_h - curve_h).max(spine_top)
    } else if row_count > 0 {
        curve_h + (row_count as f32 - 0.5) * sub_h
    } else {
        spine_top
    };

    let stroke_polyline = |pts: &[(f32, f32)], col: Hsla, width: f32, win: &mut Window| {
        if pts.len() < 2 {
            return;
        }
        let mut pb = PathBuilder::stroke(px(width));
        pb.move_to(pt(pts[0]));
        for &p in &pts[1..] {
            pb.line_to(pt(p));
        }
        if let Ok(path) = pb.build() {
            win.paint_path(path, col);
        }
    };

    // Base top curve + vertical spine + optional return curve
    stroke_polyline(&top_pts, base_col, 1.5, window);
    stroke_polyline(&[(21., spine_top), (21., spine_bot)], base_col, 1.5, window);

    if has_next {
        let mut bot_pts = Vec::with_capacity(17);
        for i in 0..=16 {
            bot_pts.push(eval_cubic(
                (21., spine_bot),
                (21., spine_bot + 8.),
                (9., spine_bot + 6.),
                (9., spine_bot + curve_h),
                i as f32 / 16.,
            ));
        }
        stroke_polyline(&bot_pts, base_col, 1.5, window);
    }

    // Running step: highlight active portion up to running substep + traveling light spark
    if is_running && !branch_on {
        let target_y = running_row_idx
            .map(|r| curve_h + (r as f32 + 0.5) * sub_h)
            .unwrap_or(spine_bot)
            .min(spine_bot);

        let mut active_path = top_pts.clone();
        let segs = ((target_y - spine_top) / 4.).ceil().max(1.) as usize;
        for i in 1..=segs {
            let y = spine_top + (target_y - spine_top) * (i as f32 / segs as f32);
            active_path.push((21., y));
        }
        stroke_polyline(&active_path, mix(line_col, accent_col, 0.45), 1.5, window);

        // Compute cumulative arc length for the traveling blue spark
        let mut dists = Vec::with_capacity(active_path.len());
        dists.push(0.0f32);
        for w in active_path.windows(2) {
            let dx = w[1].0 - w[0].0;
            let dy = w[1].1 - w[0].1;
            let last = *dists.last().unwrap_or(&0.);
            dists.push(last + (dx * dx + dy * dy).sqrt());
        }
        let total_len = *dists.last().unwrap_or(&0.);
        if total_len > 1. {
            let head = spark_phase * (total_len + 24.) - 6.;
            let spark_half = 10.0f32;
            for i in 0..active_path.len().saturating_sub(1) {
                let mid = (dists[i] + dists[i + 1]) * 0.5;
                let d = (mid - head).abs();
                if d < spark_half {
                    let strength = 1. - d / spark_half;
                    let col = Hsla {
                        a: strength * 0.95,
                        ..accent_col
                    };
                    stroke_polyline(&[active_path[i], active_path[i + 1]], col, 2.0, window);
                }
            }
        }
    }
}

fn chevron_el(open: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 12.;
            let rot = if open { 0. } else { -FRAC_PI_2 };
            let (sr, cr) = rot.sin_cos();
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let dx = x - 6.;
                let dy = y - 6.;
                let rx = 6. + dx * cr - dy * sr;
                let ry = 6. + dx * sr + dy * cr;
                bounds.origin + point(px(rx * s), px(ry * s))
            };
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(p(3.2, 4.7));
            pb.line_to(p(6.0, 7.5));
            pb.line_to(p(8.8, 4.7));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(CHEVRON_SIZE)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn shimmer_inline_el(
    text: SharedString,
    font_family: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    color: Hsla,
    shine: Hsla,
    sweep_frac: Option<f32>,
    window: &mut Window,
) -> AnyElement {
    let f = font(font_family);
    let run = TextRun {
        len: text.len(),
        font: f,
        color,
        ..Default::default()
    };
    let line: Arc<ShapedLine> = Arc::new(window.text_system().shape_line(
        text,
        font_size,
        &[run],
        None,
    ));
    let total_w = line.width.max(px(0.));

    div()
        .flex_none()
        .w(total_w)
        .h(line_height)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let ascent = line.ascent.round();
                    let descent = line.descent.round();
                    let box_h = ascent + descent;
                    let baseline = bounds.top() + (bounds.size.height - box_h) * 0.5 + ascent;
                    let sf = window.scale_factor();
                    let snapped = px((f32::from(baseline) * sf + 0.5).floor() / sf);
                    let origin = point(bounds.left(), snapped);

                    let paint_glyphs = |col: Hsla, win: &mut Window| {
                        for run in &line.runs {
                            for glyph in &run.glyphs {
                                let pos = origin + glyph.position;
                                if !glyph.is_emoji {
                                    let _ =
                                        win.paint_glyph(pos, run.font_id, glyph.id, font_size, col);
                                }
                            }
                        }
                    };

                    paint_glyphs(color, window);

                    if let Some(u) = sweep_frac {
                        let w = bounds.size.width;
                        let center = bounds.left() + w * (-0.5 + 2.0 * u);
                        let half_w = w * 0.36;
                        const LAYERS: usize = 10;
                        for layer in 0..LAYERS {
                            let reached = |k: usize| shine.a * k as f32 / LAYERS as f32;
                            let alpha =
                                1. - (1. - reached(layer + 1)) / (1. - reached(layer)).max(1e-6);
                            let col = Hsla { a: alpha, ..shine };
                            let hw = half_w * (1. - layer as f32 / LAYERS as f32);
                            let left = (center - hw).max(bounds.left());
                            let right = (center + hw).min(bounds.right());
                            if right <= left {
                                continue;
                            }
                            let band = Bounds::from_corners(
                                point(left, bounds.top()),
                                point(right, bounds.bottom()),
                            );
                            window.with_content_mask(Some(ContentMask { bounds: band }), |win| {
                                paint_glyphs(col, win);
                            });
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

//! riff-uiux `AgentPlan`: an agent's step-by-step plan to review before it
//! runs — rename inline, drag or Alt+Up/Down to reorder, remove or add steps,
//! then watch each step run with live timers and retry from a failed step.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::f32::consts::PI;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, TestSupportExt as _, Window,
    canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_GUTTER_BP, NARROW_HINT_BP};

const SPINNER_PERIOD_MS: f32 = 800.0;
const CLOCK_TICK_MS: u64 = 100;

/// Execution state of a single [`PlanStep`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlanStepStatus {
    #[default]
    Pending,
    Active,
    Done,
    Failed,
    Skipped,
}

/// Lifecycle phase of [`AgentPlan`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentPlanStatus {
    #[default]
    Draft,
    Running,
    Done,
}

/// One step in an [`AgentPlan`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanStep {
    pub id: SharedString,
    pub title: SharedString,
    pub detail: Option<SharedString>,
    pub tool: Option<SharedString>,
    pub status: PlanStepStatus,
    pub duration_ms: Option<u64>,
    pub error: Option<SharedString>,
}

impl PlanStep {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            tool: None,
            status: PlanStepStatus::Pending,
            duration_ms: None,
            error: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn tool(mut self, tool: impl Into<SharedString>) -> Self {
        let t = tool.into();
        self.tool = (!t.is_empty()).then_some(t);
        self
    }

    pub fn status(mut self, status: PlanStepStatus) -> Self {
        self.status = status;
        self
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        let e = error.into();
        self.error = (!e.is_empty()).then_some(e);
        self
    }
}

pub type PlanStepsHandler = Rc<dyn Fn(&[PlanStep], &mut Window, &mut App) + 'static>;
pub type PlanCancelHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type PlanRetryHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Deterministic pin overrides for stories and visual tests.
#[derive(Clone, Debug, Default)]
pub struct AgentPlanPin {
    pub freeze: Option<Duration>,
    pub hovered_step: Option<usize>,
    pub elapsed_ms: Option<u64>,
}

fn format_long_secs(secs: u64) -> String {
    let m = secs / 60;
    if m < 60 {
        return format!("{m}m {:02}s", secs % 60);
    }
    let h = m / 60;
    if h < 24 {
        format!("{h}h {:02}m", m % 60)
    } else {
        format!("{}d {}h", h / 24, h % 24)
    }
}

/// Formats a step duration in ms matching `agent-plan.tsx` `p(ms)`:
/// `<10s` -> `"{s:.1}s"`, `<60s` -> `"{round(s)}s"`, else `m/h/d`.
pub fn format_step_duration(ms: u64) -> String {
    let s = ms as f64 / 1000.0;
    if s < 10.0 {
        format!("{s:.1}s")
    } else if s < 60.0 {
        format!("{}s", s.round() as u64)
    } else {
        format_long_secs(s.round() as u64)
    }
}

/// Formats a whole run duration in ms matching `agent-plan.tsx` `m(ms)`:
/// at least `1s`, `<60s` -> `"{s}s"`, else `m/h/d`.
pub fn format_whole_duration(ms: u64) -> String {
    let secs = ((ms as f64 / 1000.0).round() as u64).max(1);
    if secs < 60 {
        format!("{secs}s")
    } else {
        format_long_secs(secs)
    }
}

pub(crate) fn reorder_steps(steps: &[PlanStep], from: usize, to: usize) -> Vec<PlanStep> {
    if from >= steps.len() || to >= steps.len() || from == to {
        return steps.to_vec();
    }
    let mut next = steps.to_vec();
    let item = next.remove(from);
    next.insert(to, item);
    next
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoveredControl {
    Cancel,
    Run,
    Retry(usize),
    Remove(usize),
    AddRow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FooterPhase {
    Draft,
    Running,
    Failed(usize),
    Done,
}

struct PlanState {
    steps: Vec<PlanStep>,
    initialized: bool,
    next_seq: usize,
    hovered_step: Option<usize>,
    hovered_ctrl: Option<HoveredControl>,
    dragging_idx: Option<usize>,
    drag_over_idx: Option<usize>,
    editing_step: Option<SharedString>,
    rename_input: Entity<InputState>,
    add_input: Entity<InputState>,
    step_focus: Vec<FocusHandle>,
    run_started: Instant,
    active_started: Instant,
    last_status: AgentPlanStatus,
    last_active_id: Option<SharedString>,
    last_dark: bool,
    measured_width: Cell<Pixels>,
    controlled: Cell<bool>,
    latest_steps: Rc<RefCell<Vec<PlanStep>>>,
    latest_on_change: Rc<RefCell<Option<PlanStepsHandler>>>,
    _clock_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl PlanState {
    fn new(
        initial_steps: Vec<PlanStep>,
        initial_status: AgentPlanStatus,
        look: &Look,
        dark: bool,
        init_width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor_style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: look.muted,
            caret: look.ink,
            selection: look.focus.opacity(0.22),
            ..Default::default()
        };

        let rename_style = editor_style.clone();
        let rename_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx);
            st.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Step title".into()))
                    .with_value_exposed(true),
            );
            st.set_editor_style(rename_style);
            st.set_editor_paddings(Edges::all(px(0.)));
            st
        });

        let add_style = editor_style;
        let add_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Add step");
            st.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Add step".into()))
                    .with_value_exposed(true),
            );
            st.set_editor_style(add_style);
            st.set_editor_paddings(Edges::all(px(0.)));
            st
        });

        let sub_rename = cx.subscribe_in(
            &rename_input,
            window,
            |this: &mut PlanState, inp, ev, window, cx| match ev {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    if let Some(step_id) = this.editing_step.take() {
                        let trimmed = inp.read(cx).value().trim().to_owned();
                        if !trimmed.is_empty() {
                            let mut next = this.latest_steps.borrow().clone();
                            let mut changed = false;
                            for step in &mut next {
                                if step.id == step_id && step.title.as_ref() != trimmed {
                                    step.title = trimmed.clone().into();
                                    changed = true;
                                    break;
                                }
                            }
                            if changed {
                                if !this.controlled.get() {
                                    this.steps = next.clone();
                                }
                                *this.latest_steps.borrow_mut() = next.clone();
                                let cb = this.latest_on_change.borrow().clone();
                                if let Some(f) = cb {
                                    f(&next, window, cx);
                                }
                            }
                        }
                        cx.notify();
                    }
                }
                InputEvent::Change | InputEvent::Focus => {}
            },
        );

        let sub_add = cx.subscribe_in(
            &add_input,
            window,
            |this: &mut PlanState, inp, ev, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    let trimmed = inp.read(cx).value().trim().to_owned();
                    inp.update(cx, |i, cx| i.set_value("", window, cx));
                    if !trimmed.is_empty() {
                        this.next_seq += 1;
                        let mut next = this.latest_steps.borrow().clone();
                        let new_id = format!("step-{}", this.next_seq);
                        next.push(PlanStep::new(new_id, trimmed));
                        if !this.controlled.get() {
                            this.steps = next.clone();
                        }
                        *this.latest_steps.borrow_mut() = next.clone();
                        let cb = this.latest_on_change.borrow().clone();
                        if let Some(f) = cb {
                            f(&next, window, cx);
                        }
                        cx.notify();
                    }
                }
            },
        );

        let now = Instant::now();
        let active_id = initial_steps
            .iter()
            .find(|s| s.status == PlanStepStatus::Active)
            .map(|s| s.id.clone());

        Self {
            next_seq: initial_steps.len(),
            latest_steps: Rc::new(RefCell::new(initial_steps.clone())),
            steps: initial_steps,
            initialized: true,
            hovered_step: None,
            hovered_ctrl: None,
            dragging_idx: None,
            drag_over_idx: None,
            editing_step: None,
            rename_input,
            add_input,
            step_focus: Vec::new(),
            run_started: now,
            active_started: now,
            last_status: initial_status,
            last_active_id: active_id,
            last_dark: dark,
            measured_width: Cell::new(init_width),
            controlled: Cell::new(false),
            latest_on_change: Rc::new(RefCell::new(None)),
            _clock_task: None,
            _subs: vec![sub_rename, sub_add],
        }
    }

    fn ensure_clock(&mut self, running: bool, cx: &mut Context<Self>) {
        if running && self._clock_task.is_none() {
            self._clock_task = Some(cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(CLOCK_TICK_MS))
                        .await;
                    let keep = weak
                        .update(cx, |this, cx| {
                            if this._clock_task.is_none() {
                                return false;
                            }
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !keep {
                        break;
                    }
                }
            }));
        } else if !running {
            self._clock_task = None;
        }
    }

    fn begin_rename(
        &mut self,
        step_id: SharedString,
        title: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing_step = Some(step_id);
        self.rename_input.update(cx, |i, cx| {
            i.set_value(title, window, cx);
            i.focus(window, cx);
        });
        cx.notify();
    }

    fn commit_steps(&mut self, next: Vec<PlanStep>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.controlled.get() {
            self.steps = next.clone();
        }
        *self.latest_steps.borrow_mut() = next.clone();
        let cb = self.latest_on_change.borrow().clone();
        if let Some(f) = cb {
            f(&next, window, cx);
        }
        cx.notify();
    }
}

/// Step-by-step agent plan card with draft editing, live execution timers,
/// failure recovery, and completion summary.
#[derive(IntoElement)]
pub struct AgentPlan {
    id: ElementId,
    steps: Option<Vec<PlanStep>>,
    default_steps: Vec<PlanStep>,
    status: AgentPlanStatus,
    title: Option<SharedString>,
    estimate: Option<SharedString>,
    on_change: Option<PlanStepsHandler>,
    on_run: Option<PlanStepsHandler>,
    on_cancel: Option<PlanCancelHandler>,
    on_retry: Option<PlanRetryHandler>,
    width: Option<Pixels>,
    elapsed_ms: Option<u64>,
    pin: AgentPlanPin,
}

impl AgentPlan {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            steps: None,
            default_steps: Vec::new(),
            status: AgentPlanStatus::Draft,
            title: None,
            estimate: None,
            on_change: None,
            on_run: None,
            on_cancel: None,
            on_retry: None,
            width: None,
            elapsed_ms: None,
            pin: AgentPlanPin::default(),
        }
    }

    /// Controlled step list. Mutations notify [`Self::on_change`].
    pub fn steps(mut self, steps: impl IntoIterator<Item = PlanStep>) -> Self {
        self.steps = Some(steps.into_iter().collect());
        self
    }

    /// Uncontrolled initial step list.
    pub fn default_steps(mut self, steps: impl IntoIterator<Item = PlanStep>) -> Self {
        self.default_steps = steps.into_iter().collect();
        self
    }

    pub fn status(mut self, status: AgentPlanStatus) -> Self {
        self.status = status;
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        self.title = (!t.is_empty()).then_some(t);
        self
    }

    pub fn estimate(mut self, estimate: impl Into<SharedString>) -> Self {
        let e = estimate.into();
        self.estimate = (!e.is_empty()).then_some(e);
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&[PlanStep], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_run(
        mut self,
        handler: impl Fn(&[PlanStep], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_run = Some(Rc::new(handler));
        self
    }

    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    pub fn on_retry(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.pin.freeze = Some(at);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentPlanPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for AgentPlan {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = theme.mode.is_dark();
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.freeze.is_some();
        let is_controlled = self.steps.is_some();
        let init_w = self.width.unwrap_or(MAX_WIDTH);
        let initial_seed = self
            .steps
            .clone()
            .unwrap_or_else(|| self.default_steps.clone());
        let status = self.status;

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| PlanState::new(initial_seed, status, &look, dark, init_w, window, cx),
        );

        let steps: Vec<PlanStep> = if let Some(controlled_steps) = self.steps.clone() {
            controlled_steps
        } else {
            state.read(cx).steps.clone()
        };

        let active_idx = steps
            .iter()
            .position(|s| s.status == PlanStepStatus::Active);
        let failed_idx = steps
            .iter()
            .position(|s| s.status == PlanStepStatus::Failed);
        let active_id = active_idx.map(|i| steps[i].id.clone());

        let phase = match status {
            AgentPlanStatus::Draft => FooterPhase::Draft,
            AgentPlanStatus::Done => FooterPhase::Done,
            AgentPlanStatus::Running => match (failed_idx, active_idx) {
                (Some(f), None) => FooterPhase::Failed(f),
                _ => FooterPhase::Running,
            },
        };

        let needs_clock = phase == FooterPhase::Running
            && !frozen
            && self.elapsed_ms.is_none()
            && self.pin.elapsed_ms.is_none();

        let (
            hovered_step,
            hovered_ctrl,
            dragging_idx,
            drag_over_idx,
            editing_step,
            rename_input,
            add_input,
            step_focus,
            run_elapsed_live,
            active_elapsed_live,
            measured_width,
        ) = state.update(cx, |s, cx| {
            if !s.initialized {
                s.steps = self.default_steps.clone();
                s.initialized = true;
            }
            s.controlled.set(is_controlled);
            *s.latest_steps.borrow_mut() = steps.clone();
            *s.latest_on_change.borrow_mut() = self.on_change.clone();

            if s.last_dark != dark {
                s.last_dark = dark;
                let editor_style = InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.muted,
                    caret: look.ink,
                    selection: look.focus.opacity(0.22),
                    ..Default::default()
                };
                s.rename_input
                    .update(cx, |i, _| i.set_editor_style(editor_style.clone()));
                s.add_input
                    .update(cx, |i, _| i.set_editor_style(editor_style));
            }

            let now = Instant::now();
            if status == AgentPlanStatus::Running && s.last_status != AgentPlanStatus::Running {
                s.run_started = now;
                s.active_started = now;
            }
            if active_id != s.last_active_id {
                s.active_started = now;
                s.last_active_id = active_id.clone();
            }
            if status != AgentPlanStatus::Draft {
                s.editing_step = None;
                s.dragging_idx = None;
                s.drag_over_idx = None;
            }
            s.last_status = status;

            while s.step_focus.len() < steps.len() {
                s.step_focus.push(cx.focus_handle());
            }
            s.step_focus.truncate(steps.len());

            s.ensure_clock(needs_clock, cx);

            (
                s.hovered_step,
                s.hovered_ctrl,
                s.dragging_idx,
                s.drag_over_idx,
                s.editing_step.clone(),
                s.rename_input.clone(),
                s.add_input.clone(),
                s.step_focus.clone(),
                now.saturating_duration_since(s.run_started).as_millis() as u64,
                now.saturating_duration_since(s.active_started).as_millis() as u64,
                s.measured_width.get(),
            )
        });

        let width_now = self.width.unwrap_or(measured_width);
        let hide_hint = width_now <= NARROW_HINT_BP;
        let narrow_gutter = width_now <= NARROW_GUTTER_BP;

        let is_draft = status == AgentPlanStatus::Draft;
        let inset = if is_draft { px(30.) } else { px(14.) };
        let col_gap = if narrow_gutter { px(10.) } else { px(12.) };

        let elapsed_override = self.pin.elapsed_ms.or(self.elapsed_ms);
        let active_elapsed_ms = if let Some(ms) = elapsed_override {
            ms
        } else if let Some(freeze) = self.pin.freeze {
            freeze.as_millis() as u64
        } else {
            active_elapsed_live
        };
        let run_elapsed_ms = if let Some(ms) = elapsed_override {
            ms
        } else if let Some(freeze) = self.pin.freeze {
            freeze.as_millis() as u64
        } else {
            run_elapsed_live
        };
        let spinner_ms = self
            .pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or(run_elapsed_live as f32);

        // --- Header ----------------------------------------------------------
        let step_count_label = format!(
            "Plan · {} {}",
            steps.len(),
            if steps.len() == 1 { "step" } else { "steps" }
        );

        let meta = div()
            .min_h(px(18.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .text_size(px(12.5))
            .line_height(px(18.))
            .text_color(look.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon_list(look.muted))
                    .child(step_count_label),
            )
            .when(is_draft && self.estimate.is_some(), |d| {
                let est = self.estimate.clone().unwrap_or_default();
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(icon_clock(look.muted))
                        .child(est),
                )
            });

        let head = div()
            .pt(if narrow_gutter { px(14.) } else { px(16.) })
            .px(if narrow_gutter { px(14.) } else { px(18.) })
            .pb(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(meta)
            .when_some(self.title.clone(), |d, title| {
                d.child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(title),
                )
            });

        // --- Steps list ------------------------------------------------------
        let mut list = div()
            .id(ElementId::from((self.id.clone(), "steps-list")))
            .role(Role::List)
            .pt(px(2.))
            .pb(px(6.))
            .px(if narrow_gutter { px(4.) } else { px(6.) })
            .flex()
            .flex_col();

        let step_count = steps.len();
        let steps_rc = Rc::new(steps.clone());

        for (idx, step) in steps.iter().enumerate() {
            let fh = step_focus[idx].clone();
            let step_focused = fh.is_focused(window);
            let is_hov = is_draft
                && (hovered_step == Some(idx)
                    || self.pin.hovered_step == Some(idx)
                    || step_focused
                    || dragging_idx == Some(idx));
            let is_editing = is_draft && editing_step.as_ref() == Some(&step.id);
            let show_drop_before = is_draft
                && dragging_idx.is_some_and(|from| from > idx)
                && drag_over_idx == Some(idx);
            let show_drop_after = is_draft
                && dragging_idx.is_some_and(|from| from < idx)
                && drag_over_idx == Some(idx);

            let effective_status = if is_draft {
                PlanStepStatus::Pending
            } else {
                step.status
            };

            // Vertical connector rail between consecutive steps when running/done
            let rail = (!is_draft && idx + 1 < step_count).then(|| {
                let filled = matches!(
                    effective_status,
                    PlanStepStatus::Done | PlanStepStatus::Skipped
                );
                div()
                    .absolute()
                    .left(inset + px(10.5))
                    .top(px(35.))
                    .bottom(px(-5.))
                    .w(px(1.))
                    .bg(if filled { look.rail } else { look.line })
            });

            // Draft 6-dot drag grip
            let grip = is_draft.then(|| {
                let st_drag = state.clone();
                let is_dragging_me = dragging_idx == Some(idx);
                div()
                    .id(ElementId::from((self.id.clone(), format!("grip-{idx}"))))
                    .absolute()
                    .left(px(6.))
                    .top(px(10.))
                    .w(px(18.))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(if is_hov { 1.0 } else { 0.0 })
                    .cursor(if is_dragging_me {
                        CursorStyle::ClosedHand
                    } else {
                        CursorStyle::OpenHand
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        cx.stop_propagation();
                        st_drag.update(cx, |s, cx| {
                            s.dragging_idx = Some(idx);
                            s.drag_over_idx = Some(idx);
                            cx.notify();
                        });
                    })
                    .child(icon_grip(look.faint))
            });

            // Status marker (20x20 inside 22x22 track)
            let marker: AnyElement = match effective_status {
                PlanStepStatus::Pending => div()
                    .w(px(20.))
                    .h(px(20.))
                    .rounded_full()
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .font_features(tabular_figures())
                    .text_color(look.muted)
                    .child(format!("{}", idx + 1))
                    .into_any_element(),
                PlanStepStatus::Active => {
                    icon_spinner_rays(look.ink, spinner_ms, frozen, reduce_motion)
                }
                PlanStepStatus::Done => div()
                    .w(px(20.))
                    .h(px(20.))
                    .rounded_full()
                    .bg(look.marker)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_check(look.ink))
                    .into_any_element(),
                PlanStepStatus::Failed => div()
                    .w(px(20.))
                    .h(px(20.))
                    .rounded_full()
                    .bg(look.red_bg)
                    .border_1()
                    .border_color(look.red_ring)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_bang(look.red))
                    .into_any_element(),
                PlanStepStatus::Skipped => icon_skipped_marker(look.faint, look.muted),
            };

            let marker_wrap = div()
                .flex_none()
                .w(px(22.))
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .child(marker);

            // Step title (static text or inline rename input)
            let name_el: AnyElement = if is_editing {
                let st_esc = state.clone();
                div()
                    .w_full()
                    .rounded(px(6.))
                    .bg(look.card)
                    .px(px(6.))
                    .py(px(1.))
                    .border_1()
                    .border_color(look.focus)
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                        if ev.keystroke.key.as_str() == "escape" {
                            cx.stop_propagation();
                            st_esc.update(cx, |s, cx| {
                                s.editing_step = None;
                                cx.notify();
                            });
                        }
                    })
                    .child(Input::new(&rename_input))
                    .into_any_element()
            } else {
                let title_color = if is_draft {
                    look.ink
                } else {
                    match effective_status {
                        PlanStepStatus::Pending => look.text,
                        PlanStepStatus::Skipped => look.muted,
                        _ => look.ink,
                    }
                };
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(title_color)
                    .when(
                        !is_draft && effective_status == PlanStepStatus::Skipped,
                        |d| d.line_through(),
                    )
                    .child(step.title.clone())
                    .into_any_element()
            };

            // Optional detail + tool chip sub-row
            let sub_el = (step.detail.is_some() || step.tool.is_some()).then(|| {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(8.))
                    .gap_y(px(3.))
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .when_some(step.detail.clone(), |d, detail| d.child(detail))
                    .when_some(step.tool.clone(), |d, tool| {
                        d.child(
                            div()
                                .px(px(6.))
                                .py(px(1.))
                                .rounded(look.chip_radius)
                                .bg(look.chip)
                                .font_family(theme.font_mono.clone())
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .text_color(look.chip_text)
                                .child(tool),
                        )
                    })
            });

            // Failed error + Retry from here button
            let fail_el = (!is_draft && effective_status == PlanStepStatus::Failed).then(|| {
                let err_msg = step
                    .error
                    .clone()
                    .unwrap_or_else(|| SharedString::from("This step failed"));
                let retry_btn = self.on_retry.clone().map(|on_retry| {
                    let st_rh = state.clone();
                    let retry_hov = hovered_ctrl == Some(HoveredControl::Retry(idx));
                    let step_id_c = step.id.clone();
                    div()
                        .id(ElementId::from((self.id.clone(), format!("retry-{idx}"))))
                        .role(Role::Button)
                        .aria_label("Retry from here")
                        .test_support()
                        .h(px(28.))
                        .pl(px(9.))
                        .pr(px(10.))
                        .rounded(look.retry_radius)
                        .bg(if retry_hov { look.hover } else { look.raise })
                        .shadow(look.retry_shadow.clone())
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_rh.update(cx, |s, cx| {
                                s.hovered_ctrl = if *h {
                                    Some(HoveredControl::Retry(idx))
                                } else if s.hovered_ctrl == Some(HoveredControl::Retry(idx)) {
                                    None
                                } else {
                                    s.hovered_ctrl
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            on_retry(&step_id_c, window, cx);
                        })
                        .child(icon_retry(look.ink))
                        .child("Retry from here")
                });

                div()
                    .mt(px(4.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.red)
                            .child(err_msg),
                    )
                    .when_some(retry_btn, |d, btn| d.child(btn))
            });

            let main_col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(name_el)
                .when_some(sub_el, |d, el| d.child(el))
                .when_some(fail_el, |d, el| d.child(el));

            // Right-hand aside column
            let aside: Option<AnyElement> = if is_draft {
                let st_rm_h = state.clone();
                let st_rm_c = state.clone();
                let steps_rm = steps_rc.clone();
                let rm_hov = hovered_ctrl == Some(HoveredControl::Remove(idx));
                Some(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("remove-{idx}"))))
                        .role(Role::Button)
                        .aria_label(format!("Remove {}", step.title))
                        .test_support()
                        .flex_none()
                        .w(px(24.))
                        .h(px(24.))
                        .rounded(px(6.))
                        .when(rm_hov, |d| d.bg(look.press))
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(if is_hov || rm_hov { 1.0 } else { 0.0 })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_rm_h.update(cx, |s, cx| {
                                s.hovered_ctrl = if *h {
                                    Some(HoveredControl::Remove(idx))
                                } else if s.hovered_ctrl == Some(HoveredControl::Remove(idx)) {
                                    None
                                } else {
                                    s.hovered_ctrl
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let mut next = (*steps_rm).clone();
                            if idx < next.len() {
                                next.remove(idx);
                                st_rm_c.update(cx, |s, cx| {
                                    s.hovered_step = None;
                                    s.hovered_ctrl = None;
                                    s.commit_steps(next, window, cx);
                                });
                            }
                        })
                        .child(icon_x(if rm_hov { look.ink } else { look.muted }))
                        .into_any_element(),
                )
            } else {
                match effective_status {
                    PlanStepStatus::Active => Some(
                        div()
                            .flex_none()
                            .min_h(px(22.))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_features(tabular_figures())
                            .text_color(look.ink)
                            .child(format_step_duration(active_elapsed_ms))
                            .into_any_element(),
                    ),
                    PlanStepStatus::Done => step.duration_ms.map(|ms| {
                        div()
                            .flex_none()
                            .min_h(px(22.))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_features(tabular_figures())
                            .text_color(look.muted)
                            .child(format_step_duration(ms))
                            .into_any_element()
                    }),
                    PlanStepStatus::Skipped => Some(
                        div()
                            .flex_none()
                            .min_h(px(22.))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(look.muted)
                            .child("Skipped")
                            .into_any_element(),
                    ),
                    PlanStepStatus::Pending | PlanStepStatus::Failed => None,
                }
            };

            let st_hov = state.clone();
            let st_dbl = state.clone();
            let st_up = state.clone();
            let st_key = state.clone();
            let steps_up = steps_rc.clone();
            let steps_key = steps_rc.clone();
            let step_id_dbl = step.id.clone();
            let step_title_dbl = step.title.clone();
            let step_id_key = step.id.clone();
            let step_title_key = step.title.clone();
            let focus_list = step_focus.clone();

            let row = div()
                .id(ElementId::from((self.id.clone(), format!("step-{idx}"))))
                .role(Role::ListItem)
                .relative()
                .pl(inset)
                .pr(px(10.))
                .py(px(10.))
                .rounded(look.step_radius)
                .when(is_hov, |d| d.bg(look.hover))
                .when(is_draft, |d| {
                    d.track_focus(&fh.tab_index(0))
                        .on_hover(move |h, _, cx| {
                            st_hov.update(cx, |s, cx| {
                                if *h {
                                    s.hovered_step = Some(idx);
                                    if s.dragging_idx.is_some() {
                                        s.drag_over_idx = Some(idx);
                                    }
                                    cx.notify();
                                } else if s.hovered_step == Some(idx) {
                                    s.hovered_step = None;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                            if ev.click_count >= 2 {
                                cx.stop_propagation();
                                st_dbl.update(cx, |s, cx| {
                                    s.begin_rename(
                                        step_id_dbl.clone(),
                                        step_title_dbl.clone(),
                                        window,
                                        cx,
                                    );
                                });
                            }
                        })
                        .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                            st_up.update(cx, |s, cx| {
                                if let Some(from) = s.dragging_idx.take() {
                                    let to = s.drag_over_idx.take().unwrap_or(idx);
                                    if from != to {
                                        let next = reorder_steps(&steps_up, from, to);
                                        s.commit_steps(next, window, cx);
                                    } else {
                                        cx.notify();
                                    }
                                }
                            });
                        })
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.modifiers.alt {
                                let target = match ev.keystroke.key.as_str() {
                                    "up" if idx > 0 => Some(idx - 1),
                                    "down" if idx + 1 < steps_key.len() => Some(idx + 1),
                                    _ => None,
                                };
                                if let Some(to) = target {
                                    cx.stop_propagation();
                                    let next = reorder_steps(&steps_key, idx, to);
                                    st_key.update(cx, |s, cx| s.commit_steps(next, window, cx));
                                    if let Some(target_fh) = focus_list.get(to) {
                                        target_fh.focus(window, cx);
                                    }
                                }
                            } else if ev.keystroke.key.as_str() == "enter" {
                                cx.stop_propagation();
                                st_key.update(cx, |s, cx| {
                                    s.begin_rename(
                                        step_id_key.clone(),
                                        step_title_key.clone(),
                                        window,
                                        cx,
                                    );
                                });
                            }
                        })
                })
                .flex()
                .items_start()
                .gap(col_gap)
                .when(show_drop_before, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .right(px(10.))
                            .top(px(0.))
                            .h(px(2.))
                            .rounded_full()
                            .bg(look.ink),
                    )
                })
                .when(show_drop_after, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .right(px(10.))
                            .bottom(px(0.))
                            .h(px(2.))
                            .rounded_full()
                            .bg(look.ink),
                    )
                })
                .when_some(rail, |d, r| d.child(r))
                .when_some(grip, |d, g| d.child(g))
                .child(marker_wrap)
                .child(main_col)
                .when_some(aside, |d, a| d.child(a));

            list = list.child(row);
        }

        // --- Draft add-step row ----------------------------------------------
        let tail = is_draft.then(|| {
            let st_ah = state.clone();
            let add_hov = hovered_ctrl == Some(HoveredControl::AddRow);
            let add_inp_esc = add_input.clone();
            div()
                .id(ElementId::from((self.id.clone(), "add-row")))
                .mx(if narrow_gutter { px(4.) } else { px(6.) })
                .mb(px(8.))
                .pl(px(30.))
                .pr(px(10.))
                .py(px(7.))
                .rounded(look.step_radius)
                .when(add_hov, |d| d.bg(look.hover))
                .flex()
                .items_center()
                .gap(col_gap)
                .on_hover(move |h, _, cx| {
                    st_ah.update(cx, |s, cx| {
                        s.hovered_ctrl = if *h {
                            Some(HoveredControl::AddRow)
                        } else if s.hovered_ctrl == Some(HoveredControl::AddRow) {
                            None
                        } else {
                            s.hovered_ctrl
                        };
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(22.))
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_plus_dashed(
                            look.faint,
                            if add_hov { look.ink } else { look.muted },
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.key.as_str() == "escape" {
                                cx.stop_propagation();
                                add_inp_esc.update(cx, |i, cx| i.set_value("", window, cx));
                            }
                        })
                        .child(Input::new(&add_input)),
                )
        });

        let card = div()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(head)
            .child(list)
            .when_some(tail, |d, t| d.child(t));

        // --- Footer ----------------------------------------------------------
        let foot: AnyElement = match phase {
            FooterPhase::Draft => {
                let cancel_btn = self.on_cancel.clone().map(|on_cancel| {
                    let st_ch = state.clone();
                    let hov = hovered_ctrl == Some(HoveredControl::Cancel);
                    div()
                        .id(ElementId::from((self.id.clone(), "cancel")))
                        .role(Role::Button)
                        .aria_label("Cancel")
                        .test_support()
                        .h(px(32.))
                        .px(px(11.))
                        .rounded(look.btn_radius)
                        .when(hov, |d| d.bg(look.quiet_hover))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if hov { look.ink } else { look.text })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_ch.update(cx, |s, cx| {
                                s.hovered_ctrl = if *h {
                                    Some(HoveredControl::Cancel)
                                } else if s.hovered_ctrl == Some(HoveredControl::Cancel) {
                                    None
                                } else {
                                    s.hovered_ctrl
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| on_cancel(window, cx))
                        .child("Cancel")
                });

                let run_disabled = steps.is_empty();
                let st_rh = state.clone();
                let run_hov = !run_disabled && hovered_ctrl == Some(HoveredControl::Run);
                let on_run = self.on_run.clone();
                let steps_for_run = steps_rc.clone();

                let run_btn = div()
                    .id(ElementId::from((self.id.clone(), "run")))
                    .role(Role::Button)
                    .aria_label("Run plan")
                    .test_support()
                    .h(px(32.))
                    .pl(px(13.))
                    .pr(px(11.))
                    .rounded(look.btn_radius)
                    .bg(look.ink)
                    .opacity(if run_disabled {
                        0.38
                    } else if run_hov {
                        0.88
                    } else {
                        1.0
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.on_ink)
                    .when(!run_disabled, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_rh.update(cx, |s, cx| {
                                    s.hovered_ctrl = if *h {
                                        Some(HoveredControl::Run)
                                    } else if s.hovered_ctrl == Some(HoveredControl::Run) {
                                        None
                                    } else {
                                        s.hovered_ctrl
                                    };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                if let Some(cb) = &on_run {
                                    cb(&steps_for_run, window, cx);
                                }
                            })
                    })
                    .child(icon_play(look.on_ink))
                    .child("Run plan");

                div()
                    .min_h(px(46.))
                    .pl(px(12.))
                    .pr(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .text_size(px(12.5))
                    .when(!hide_hint, |d| {
                        d.child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_color(look.muted)
                                .child("Drag to reorder · double-click to rename"),
                        )
                    })
                    .child(
                        div()
                            .ml_auto()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .when_some(cancel_btn, |d, b| d.child(b))
                            .child(run_btn),
                    )
                    .into_any_element()
            }
            FooterPhase::Running => {
                let done_or_skipped = steps
                    .iter()
                    .filter(|s| matches!(s.status, PlanStepStatus::Done | PlanStepStatus::Skipped))
                    .count();
                let current_one_based = active_idx
                    .map(|i| i + 1)
                    .unwrap_or_else(|| (done_or_skipped + 1).min(steps.len().max(1)));
                let label = format!("Running · {current_one_based} of {}", steps.len());

                div()
                    .id(ElementId::from((self.id.clone(), "status-running")))
                    .role(Role::Status)
                    .min_h(px(46.))
                    .pl(px(12.))
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .text_size(px(12.5))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .text_color(look.text)
                            .child(icon_spinner_rays(
                                look.ink,
                                spinner_ms,
                                frozen,
                                reduce_motion,
                            ))
                            .child(label),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_features(tabular_figures())
                            .text_color(look.muted)
                            .child(format_whole_duration(run_elapsed_ms)),
                    )
                    .into_any_element()
            }
            FooterPhase::Failed(f_idx) => {
                let label = format!("Stopped · step {} failed", f_idx + 1);
                div()
                    .id(ElementId::from((self.id.clone(), "status-failed")))
                    .role(Role::Status)
                    .min_h(px(46.))
                    .pl(px(12.))
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(12.5))
                    .text_color(look.red)
                    .child(icon_circle_bang(look.red))
                    .child(label)
                    .into_any_element()
            }
            FooterPhase::Done => {
                let total_ms = elapsed_override
                    .unwrap_or_else(|| steps.iter().map(|s| s.duration_ms.unwrap_or(0)).sum());
                let done_label = format!("Done in {}", format_whole_duration(total_ms));

                let run_again_btn = self.on_run.clone().map(|on_run| {
                    let st_rh = state.clone();
                    let hov = hovered_ctrl == Some(HoveredControl::Run);
                    let steps_for_run = steps_rc.clone();
                    div()
                        .id(ElementId::from((self.id.clone(), "run-again")))
                        .role(Role::Button)
                        .aria_label("Run again")
                        .test_support()
                        .h(px(32.))
                        .px(px(11.))
                        .rounded(look.btn_radius)
                        .when(hov, |d| d.bg(look.quiet_hover))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if hov { look.ink } else { look.text })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_rh.update(cx, |s, cx| {
                                s.hovered_ctrl = if *h {
                                    Some(HoveredControl::Run)
                                } else if s.hovered_ctrl == Some(HoveredControl::Run) {
                                    None
                                } else {
                                    s.hovered_ctrl
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| on_run(&steps_for_run, window, cx))
                        .child(icon_retry(if hov { look.ink } else { look.text }))
                        .child("Run again")
                });

                div()
                    .id(ElementId::from((self.id.clone(), "status-done")))
                    .role(Role::Status)
                    .min_h(px(46.))
                    .pl(px(12.))
                    .pr(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .text_size(px(12.5))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .text_color(look.text)
                            .child(icon_circle_check(look.ink))
                            .child(done_label),
                    )
                    .when_some(run_again_btn, |d, b| d.child(b))
                    .into_any_element()
            }
        };

        let st_measure = state.clone();
        let st_root_up = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(
                self.title
                    .unwrap_or_else(|| SharedString::from("Agent plan")),
            )
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                st_root_up.update(cx, |s, cx| {
                    if s.dragging_idx.is_some() {
                        s.dragging_idx = None;
                        s.drag_over_idx = None;
                        cx.notify();
                    }
                });
            })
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
            .child(card)
            .child(foot)
    }
}

// --- Vector icons ------------------------------------------------------------

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn paint_circle_stroke(
    b: Bounds<Pixels>,
    cx: f32,
    cy: f32,
    r: f32,
    sw: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let mut pb = PathBuilder::stroke(sw);
    let steps = 28;
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * 2.0 * PI;
        let pt = p16(b, cx + r * a.cos(), cy + r * a.sin());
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

#[allow(clippy::too_many_arguments)]
fn paint_dashed_circle(
    b: Bounds<Pixels>,
    cx: f32,
    cy: f32,
    r: f32,
    dashes: usize,
    sw: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let mut pb = PathBuilder::stroke(sw);
    for d in 0..dashes {
        let a0 = (d as f32 / dashes as f32) * 2.0 * PI;
        let a1 = ((d as f32 + 0.55) / dashes as f32) * 2.0 * PI;
        let segs = 4;
        for s in 0..=segs {
            let a = a0 + (a1 - a0) * (s as f32 / segs as f32);
            let pt = point(
                b.origin.x + b.size.width * ((cx + r * a.cos()) / 20.0),
                b.origin.y + b.size.height * ((cy + r * a.sin()) / 20.0),
            );
            if s == 0 {
                pb.move_to(pt);
            } else {
                pb.line_to(pt);
            }
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn icon_list(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.4 / 16.0);
                    let mut pb = PathBuilder::stroke(sw);
                    for y in [4.5f32, 8.0, 11.5] {
                        pb.move_to(p16(b, 6.5, y));
                        pb.line_to(p16(b, 13.5, y));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    let dot_r = b.size.width * (0.85 / 16.0);
                    for y in [4.5f32, 8.0, 11.5] {
                        paint_circle(p16(b, 3.25, y), dot_r, color, window);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_clock(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.4 / 16.0);
                    paint_circle_stroke(b, 8.0, 8.0, 6.0, sw, color, window);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 8.0, 5.0));
                    pb.line_to(p16(b, 8.0, 8.2));
                    pb.line_to(p16(b, 10.0, 9.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_grip(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let r = b.size.width * (1.0 / 16.0);
                    for y in [3.5f32, 8.0, 12.5] {
                        for x in [5.5f32, 10.5] {
                            paint_circle(p16(b, x, y), r, color, window);
                        }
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
        .w(px(11.))
        .h(px(11.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 16.0));
                    pb.move_to(p16(b, 4.2, 8.4));
                    pb.line_to(p16(b, 6.8, 11.0));
                    pb.line_to(p16(b, 11.8, 5.4));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_bang(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(11.))
        .h(px(11.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 16.0));
                    pb.move_to(p16(b, 8.0, 4.2));
                    pb.line_to(p16(b, 8.0, 8.6));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(
                        p16(b, 8.0, 11.6),
                        b.size.width * (0.95 / 16.0),
                        color,
                        window,
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_skipped_marker(ring_color: Hsla, dash_color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(20.))
        .h(px(20.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    paint_dashed_circle(b, 10.0, 10.0, 9.2, 10, px(1.), ring_color, window);
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(point(
                        b.origin.x + b.size.width * (6.5 / 20.0),
                        b.origin.y + b.size.height * (10.0 / 20.0),
                    ));
                    pb.line_to(point(
                        b.origin.x + b.size.width * (13.5 / 20.0),
                        b.origin.y + b.size.height * (10.0 / 20.0),
                    ));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, dash_color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_plus_dashed(ring_color: Hsla, plus_color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(20.))
        .h(px(20.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    paint_dashed_circle(b, 10.0, 10.0, 9.2, 10, px(1.), ring_color, window);
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(point(
                        b.origin.x + b.size.width * (10.0 / 20.0),
                        b.origin.y + b.size.height * (6.5 / 20.0),
                    ));
                    pb.line_to(point(
                        b.origin.x + b.size.width * (10.0 / 20.0),
                        b.origin.y + b.size.height * (13.5 / 20.0),
                    ));
                    pb.move_to(point(
                        b.origin.x + b.size.width * (6.5 / 20.0),
                        b.origin.y + b.size.height * (10.0 / 20.0),
                    ));
                    pb.line_to(point(
                        b.origin.x + b.size.width * (13.5 / 20.0),
                        b.origin.y + b.size.height * (10.0 / 20.0),
                    ));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, plus_color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_x(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
                    pb.move_to(p16(b, 4.5, 4.5));
                    pb.line_to(p16(b, 11.5, 11.5));
                    pb.move_to(p16(b, 11.5, 4.5));
                    pb.line_to(p16(b, 4.5, 11.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_play(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::fill();
                    pb.move_to(p16(b, 5.0, 3.5));
                    pb.line_to(p16(b, 13.0, 8.0));
                    pb.line_to(p16(b, 5.0, 12.5));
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

fn icon_retry(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.5 / 16.0);
                    let mut arc = PathBuilder::stroke(sw);
                    let steps = 20;
                    let start = -0.35 * PI;
                    let end = 1.25 * PI;
                    for i in 0..=steps {
                        let a = start + (end - start) * (i as f32 / steps as f32);
                        let pt = p16(b, 8.0 + 5.0 * a.cos(), 8.0 + 5.0 * a.sin());
                        if i == 0 {
                            arc.move_to(pt);
                        } else {
                            arc.line_to(pt);
                        }
                    }
                    if let Ok(p) = arc.build() {
                        window.paint_path(p, color);
                    }
                    let mut head = PathBuilder::stroke(sw);
                    head.move_to(p16(b, 10.2, 2.2));
                    head.line_to(p16(b, 10.6, 5.4));
                    head.line_to(p16(b, 7.4, 5.2));
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_circle_check(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.4 / 16.0);
                    paint_circle_stroke(b, 8.0, 8.0, 6.0, sw, color, window);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 5.3, 8.2));
                    pb.line_to(p16(b, 7.2, 10.2));
                    pb.line_to(p16(b, 10.8, 6.1));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_circle_bang(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.4 / 16.0);
                    paint_circle_stroke(b, 8.0, 8.0, 6.0, sw, color, window);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 8.0, 4.8));
                    pb.line_to(p16(b, 8.0, 8.6));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(
                        p16(b, 8.0, 11.1),
                        b.size.width * (0.85 / 16.0),
                        color,
                        window,
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_spinner_rays(
    color: Hsla,
    elapsed_ms: f32,
    frozen: bool,
    reduce_motion: bool,
) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    if !frozen && !reduce_motion {
                        window.request_animation_frame();
                    }
                    let sw = b.size.width * (1.7 / 16.0);
                    let r_out = 6.25f32;
                    let r_in = 3.25f32;
                    for i in 0..8usize {
                        let angle = (i as f32) * (PI / 4.0) - PI / 2.0;
                        let delay_ms = (i as f32) * 100.0;
                        let phase = ((elapsed_ms - delay_ms).rem_euclid(SPINNER_PERIOD_MS))
                            / SPINNER_PERIOD_MS;
                        let alpha = if reduce_motion && !frozen {
                            0.35 + 0.55 * (i as f32 / 7.0)
                        } else {
                            1.0 - (1.0 - 0.18) * phase
                        };
                        let col = Hsla {
                            a: color.a * alpha,
                            ..color
                        };
                        let mut pb = PathBuilder::stroke(sw);
                        pb.move_to(p16(b, 8.0 + r_out * angle.cos(), 8.0 + r_out * angle.sin()));
                        pb.line_to(p16(b, 8.0 + r_in * angle.cos(), 8.0 + r_in * angle.sin()));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, col);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

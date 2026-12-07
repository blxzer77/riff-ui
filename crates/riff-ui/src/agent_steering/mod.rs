//! riff-uiux `AgentSteering`: live agent run plan with step status timeline,
//! inline picked/interrupted steering notes, queued next-step notes with
//! immediate interrupt/remove actions, and an inline composer with shortcut hints.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::base::Easing;
use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ContentMask, Context, CursorStyle, Edges, ElementId,
    Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, TextRun,
    Window, canvas, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_BP};

const DEFAULT_PLACEHOLDER: &str = "Steer the agent…";
const SPIN_PERIOD_MS: f32 = 900.;
const PULSE_PERIOD_MS: f32 = 1600.;
const SHIMMER_PERIOD_MS: f32 = 1800.;

pub type QueueHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type InterruptHandler = Rc<dyn Fn(&str, Option<&str>, &mut Window, &mut App) + 'static>;
pub type RemoveHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type DraftChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type VoidHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Execution state of a single [`SteerStep`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SteerStepStatus {
    Done,
    Active,
    #[default]
    Pending,
}

/// How a [`SteerNote`] inside a step was consumed by the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerPicked {
    Next,
    Now,
}

/// A steering note attached to a step or waiting in the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteerNote {
    pub id: SharedString,
    pub text: SharedString,
    pub picked: Option<SteerPicked>,
}

impl SteerNote {
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            picked: None,
        }
    }

    pub fn picked(mut self, picked: SteerPicked) -> Self {
        self.picked = Some(picked);
        self
    }
}

/// One step in an [`AgentSteering`] plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteerStep {
    pub id: SharedString,
    pub title: SharedString,
    pub status: SteerStepStatus,
    pub duration_ms: Option<u64>,
    pub elapsed_ms: Option<u64>,
    pub notes: Vec<SteerNote>,
}

impl SteerStep {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status: SteerStepStatus::Pending,
            duration_ms: None,
            elapsed_ms: None,
            notes: Vec::new(),
        }
    }

    pub fn status(mut self, status: SteerStepStatus) -> Self {
        self.status = status;
        self
    }

    pub fn done(mut self) -> Self {
        self.status = SteerStepStatus::Done;
        self
    }

    pub fn active(mut self) -> Self {
        self.status = SteerStepStatus::Active;
        self
    }

    pub fn pending(mut self) -> Self {
        self.status = SteerStepStatus::Pending;
        self
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    pub fn notes(mut self, notes: impl IntoIterator<Item = SteerNote>) -> Self {
        self.notes = notes.into_iter().collect();
        self
    }

    pub fn note(mut self, note: SteerNote) -> Self {
        self.notes.push(note);
        self
    }
}

/// Overall run state of [`AgentSteering`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentSteeringStatus {
    #[default]
    Running,
    Paused,
    Done,
}

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct AgentSteeringPin {
    pub elapsed_ms: Option<u64>,
    pub step_elapsed_ms: Vec<(SharedString, u64)>,
    pub draft: Option<SharedString>,
    pub freeze: Option<Duration>,
}

/// Formats header elapsed milliseconds matching `agent-steering.tsx`'s `o$1(ms)`:
/// `<60s` -> `"{s}s"`, `<60m` -> `"{m}m {ss}s"`, `<24h` -> `"{h}h {mm}m"`, else `"{d}d {h}h"`.
pub fn format_clock(ms: u64) -> String {
    let total_secs = ms / 1000;
    if total_secs < 60 {
        return format!("{total_secs}s");
    }
    let m = total_secs / 60;
    if m < 60 {
        return format!("{m}m {:02}s", total_secs % 60);
    }
    let h = m / 60;
    if h < 24 {
        format!("{h}h {:02}m", m % 60)
    } else {
        format!("{}d {}h", h / 24, h % 24)
    }
}

/// Formats a single step duration matching `agent-steering.tsx`'s `s$1(ms)`:
/// `<60s` -> `"{s.1}s"`, else [`format_clock`].
pub fn format_step_duration(ms: u64) -> String {
    if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        format_clock(ms)
    }
}

struct SteeringState {
    input: Entity<TextareaState>,
    suppress_change: Rc<Cell<bool>>,
    draft: SharedString,
    started: Instant,
    root_width: Cell<Pixels>,
    last_placeholder: SharedString,
    last_readonly: bool,
    on_draft_change: Option<DraftChangeHandler>,
    _sub: Subscription,
}

impl SteeringState {
    fn new(placeholder: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .placeholder(placeholder.clone())
                .soft_wrap(true)
                .auto_grow(1, 4);
            s.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some(SharedString::from("Steer the agent")))
                    .with_value_exposed(true),
            );
            s
        });

        let suppress_change = Rc::new(Cell::new(false));
        let suppress = suppress_change.clone();

        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, inp, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) && !suppress.get() {
                    let val = inp.read(cx).value();
                    if this.draft != val {
                        this.draft = val.clone();
                        if let Some(cb) = this.on_draft_change.clone() {
                            cb(val.as_ref(), window, cx);
                        }
                        cx.notify();
                    }
                }
            },
        );

        Self {
            input,
            suppress_change,
            draft: SharedString::default(),
            started: Instant::now(),
            root_width: Cell::new(MAX_WIDTH),
            last_placeholder: placeholder,
            last_readonly: false,
            on_draft_change: None,
            _sub: sub,
        }
    }

    fn set_input_value(&mut self, val: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).value() == val {
            return;
        }
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| s.set_value(val, window, cx));
        self.suppress_change.set(false);
    }

    fn take_draft(
        &mut self,
        controlled_draft: Option<&SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let current = controlled_draft.unwrap_or(&self.draft);
        let trimmed = current.trim().to_owned();
        if trimmed.is_empty() {
            return None;
        }
        if controlled_draft.is_none() {
            self.draft = SharedString::default();
            self.set_input_value(SharedString::default(), window, cx);
        }
        if let Some(cb) = self.on_draft_change.clone() {
            cb("", window, cx);
        }
        cx.notify();
        Some(trimmed)
    }
}

/// Interactive agent steering tray matching riff-uiux `AgentSteering`.
#[derive(IntoElement)]
pub struct AgentSteering {
    id: ElementId,
    title: SharedString,
    agent: Option<SharedString>,
    steps: Vec<SteerStep>,
    queue: Vec<SteerNote>,
    status: AgentSteeringStatus,
    elapsed_ms: Option<u64>,
    draft: Option<SharedString>,
    placeholder: SharedString,
    highlight: Vec<SharedString>,
    compose: bool,
    width: Option<Pixels>,
    on_queue: Option<QueueHandler>,
    on_interrupt: Option<InterruptHandler>,
    on_remove: Option<RemoveHandler>,
    on_draft_change: Option<DraftChangeHandler>,
    on_pause: Option<VoidHandler>,
    on_resume: Option<VoidHandler>,
    pin: Option<AgentSteeringPin>,
}

impl AgentSteering {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        steps: impl IntoIterator<Item = SteerStep>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            agent: None,
            steps: steps.into_iter().collect(),
            queue: Vec::new(),
            status: AgentSteeringStatus::Running,
            elapsed_ms: None,
            draft: None,
            placeholder: DEFAULT_PLACEHOLDER.into(),
            highlight: Vec::new(),
            compose: true,
            width: None,
            on_queue: None,
            on_interrupt: None,
            on_remove: None,
            on_draft_change: None,
            on_pause: None,
            on_resume: None,
            pin: None,
        }
    }

    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        let a = agent.into();
        self.agent = (!a.is_empty()).then_some(a);
        self
    }

    pub fn queue(mut self, queue: impl IntoIterator<Item = SteerNote>) -> Self {
        self.queue = queue.into_iter().collect();
        self
    }

    pub fn status(mut self, status: AgentSteeringStatus) -> Self {
        self.status = status;
        self
    }

    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    pub fn draft(mut self, draft: impl Into<SharedString>) -> Self {
        self.draft = Some(draft.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn highlight(
        mut self,
        step_ids: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.highlight = step_ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn compose(mut self, compose: bool) -> Self {
        self.compose = compose;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_queue(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_queue = Some(Rc::new(handler));
        self
    }

    pub fn on_interrupt(
        mut self,
        handler: impl Fn(&str, Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_interrupt = Some(Rc::new(handler));
        self
    }

    pub fn on_remove(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }

    pub fn on_draft_change(
        mut self,
        handler: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_draft_change = Some(Rc::new(handler));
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

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentSteeringPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentSteering {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_done = self.status == AgentSteeringStatus::Done;
        let is_running = self.status == AgentSteeringStatus::Running;
        let is_paused = self.status == AgentSteeringStatus::Paused;
        let is_frozen = pin.freeze.is_some();

        let effective_placeholder: SharedString = if is_done {
            "The run has finished".into()
        } else {
            self.placeholder.clone()
        };

        let init_placeholder = effective_placeholder.clone();
        let state: Entity<SteeringState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| SteeringState::new(init_placeholder, window, cx),
        );

        let controlled_draft = pin.draft.clone().or_else(|| self.draft.clone());

        state.update(cx, |s, cx| {
            s.on_draft_change = self.on_draft_change.clone();
            if let Some(d) = &controlled_draft
                && &s.draft != d
            {
                s.draft = d.clone();
                s.set_input_value(d.clone(), window, cx);
            }
            let ph_changed = s.last_placeholder != effective_placeholder;
            let ro_changed = s.last_readonly != is_done;
            s.last_placeholder = effective_placeholder.clone();
            s.last_readonly = is_done;
            s.input.update(cx, |inp, cx| {
                if ph_changed {
                    inp.set_placeholder(effective_placeholder.clone(), window, cx);
                }
                if ro_changed {
                    inp.set_readonly(is_done, cx);
                }
                inp.set_editor_paddings(Edges::all(px(0.)));
                inp.set_editor_style(InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.muted,
                    caret: look.ink,
                    selection: look.focus.opacity(0.22),
                    ..Default::default()
                });
            });
        });

        let (draft_value, started, measured_w, input_entity) = {
            let snap = state.read(cx);
            (
                controlled_draft
                    .clone()
                    .unwrap_or_else(|| snap.draft.clone()),
                snap.started,
                self.width.unwrap_or_else(|| snap.root_width.get()),
                snap.input.clone(),
            )
        };

        let narrow = measured_w <= NARROW_BP;

        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if is_running && !is_frozen {
            window.request_animation_frame();
        }

        let spin_angle = if is_running && !is_frozen {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        } else {
            0.
        };
        let pulse_alpha = if is_running && !is_frozen {
            let p = (anim_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;
            let half = if p < 0.5 { p * 2. } else { (1. - p) * 2. };
            1. - 0.55 * Easing::EaseInOut.sample(half)
        } else {
            1.
        };
        let sweep_frac = if is_running && !is_frozen {
            Some((anim_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS)
        } else {
            None
        };

        let summed_durations: u64 = self.steps.iter().filter_map(|s| s.duration_ms).sum();
        let clock_ms = pin.elapsed_ms.or(self.elapsed_ms).unwrap_or_else(|| {
            if is_done {
                summed_durations
            } else {
                started.elapsed().as_millis() as u64
            }
        });

        let status_color = match self.status {
            AgentSteeringStatus::Running => look.accent,
            AgentSteeringStatus::Paused => look.amber,
            AgentSteeringStatus::Done => look.green,
        };

        let total_steps = self.steps.len();
        let done_steps = self
            .steps
            .iter()
            .filter(|s| s.status == SteerStepStatus::Done)
            .count();
        let step_summary = if is_done {
            if total_steps == 1 {
                "1 step".to_owned()
            } else {
                format!("{total_steps} steps")
            }
        } else if total_steps > 0 {
            format!(
                "Step {} of {total_steps}",
                (done_steps + 1).min(total_steps)
            )
        } else {
            "0 steps".to_owned()
        };
        let sub_text = match &self.agent {
            Some(agent) => format!("{agent} · {step_summary}"),
            None => step_summary,
        };

        let pill_text = match self.status {
            AgentSteeringStatus::Done => format!("Done in {}", format_clock(clock_ms)),
            AgentSteeringStatus::Paused => "Paused".to_owned(),
            AgentSteeringStatus::Running => format!("Running · {}", format_clock(clock_ms)),
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        let state_pill = div()
            .flex_none()
            .h(px(26.))
            .px(px(10.))
            .rounded_full()
            .bg(look.chip)
            .flex()
            .items_center()
            .gap(px(7.))
            .child(status_dot_el(status_color.opacity(pulse_alpha)))
            .child(
                div()
                    .font(tnum_medium)
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .text_color(look.text)
                    .whitespace_nowrap()
                    .child(pill_text),
            );

        let control_btn: Option<AnyElement> = if is_running && self.on_pause.is_some() {
            let cb = self.on_pause.clone();
            let chip_bg = look.chip;
            Some(
                div()
                    .id(ElementId::from((self.id.clone(), "pause")))
                    .role(Role::Button)
                    .aria_label("Pause agent")
                    .test_support()
                    .flex_none()
                    .size(px(30.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(chip_bg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &cb {
                            f(window, cx);
                        }
                    })
                    .child(icon_pause(look.text))
                    .into_any_element(),
            )
        } else if is_paused && self.on_resume.is_some() {
            let cb = self.on_resume.clone();
            let chip_bg = look.chip;
            Some(
                div()
                    .id(ElementId::from((self.id.clone(), "resume")))
                    .role(Role::Button)
                    .aria_label("Resume agent")
                    .test_support()
                    .flex_none()
                    .size(px(30.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(chip_bg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &cb {
                            f(window, cx);
                        }
                    })
                    .child(icon_play(look.text))
                    .into_any_element(),
            )
        } else {
            None
        };

        let heading_col = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(sub_text),
            );

        let header = if narrow {
            div()
                .w_full()
                .pt(px(14.))
                .pr(px(14.))
                .pb(px(12.))
                .pl(px(16.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(icon_spark(status_color))
                        .child(heading_col)
                        .when_some(control_btn, |d, btn| d.child(btn)),
                )
                .child(div().pl(px(28.)).flex().items_center().child(state_pill))
        } else {
            div()
                .w_full()
                .pt(px(14.))
                .pr(px(14.))
                .pb(px(12.))
                .pl(px(16.))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(icon_spark(status_color))
                .child(heading_col)
                .child(state_pill)
                .when_some(control_btn, |d, btn| d.child(btn))
        };

        // Plan ordered list
        let mut plan = div()
            .w_full()
            .border_t_1()
            .border_color(look.line)
            .pt(px(10.))
            .px(px(16.))
            .pb(px(14.))
            .flex()
            .flex_col();

        for (idx, step) in self.steps.iter().enumerate() {
            let is_last = idx + 1 == self.steps.len();
            let faded = !self.highlight.is_empty() && !self.highlight.iter().any(|h| h == &step.id);

            let icon_el = match step.status {
                SteerStepStatus::Done => icon_step_done(look.ink, look.on_ink),
                SteerStepStatus::Active => icon_step_active(look.accent, spin_angle),
                SteerStepStatus::Pending => icon_step_pending(look.faint),
            };

            let title_el: AnyElement = match step.status {
                SteerStepStatus::Done => div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.text)
                    .child(step.title.clone())
                    .into_any_element(),
                SteerStepStatus::Pending => div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child(step.title.clone())
                    .into_any_element(),
                SteerStepStatus::Active => {
                    if let Some(u) = sweep_frac {
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(shimmer_step_el(
                                step.title.clone(),
                                theme.font_family.clone(),
                                look.ink,
                                look.shine,
                                u,
                                window,
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(step.title.clone())
                            .into_any_element()
                    }
                }
            };

            let step_ms = pin
                .step_elapsed_ms
                .iter()
                .find(|(sid, _)| sid == &step.id)
                .map(|(_, ms)| *ms)
                .or(step.duration_ms)
                .or(step.elapsed_ms);

            let time_el = step_ms.map(|ms| {
                div()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.faint)
                    .whitespace_nowrap()
                    .child(format_step_duration(ms))
            });

            let mut step_box = div()
                .relative()
                .w_full()
                .py(px(6.))
                .flex()
                .flex_col()
                .when(faded, |d| d.opacity(0.4))
                .when(!is_last, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left(px(7.5))
                            .top(px(26.))
                            .bottom(px(-6.))
                            .w(px(1.))
                            .bg(look.rail),
                    )
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(icon_el)
                        .child(title_el)
                        .when_some(time_el, |d, el| d.child(el)),
                );

            for note in &step.notes {
                let picked_el = note.picked.map(|p| {
                    let label = match p {
                        SteerPicked::Now => "Interrupted",
                        SteerPicked::Next => "Picked up",
                    };
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.accent)
                        .whitespace_nowrap()
                        .child(icon_check_sm(look.accent))
                        .child(label)
                });

                step_box = step_box.child(
                    div()
                        .mt(px(6.))
                        .mb(px(2.))
                        .ml(px(28.))
                        .pt(px(6.))
                        .pr(px(10.))
                        .pb(px(6.))
                        .pl(px(8.))
                        .rounded(px(10.))
                        .bg(look.chip)
                        .flex()
                        .items_start()
                        .gap(px(7.))
                        .child(
                            div()
                                .mt(px(3.))
                                .flex_none()
                                .child(icon_bent_arrow(look.muted)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(note.text.clone()),
                        )
                        .when_some(picked_el, |d, tag| d.child(tag)),
                );
            }

            plan = plan.child(step_box);
        }

        let main_card = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .child(header)
            .child(plan);

        // Queue section
        let queue_el = (!self.queue.is_empty()).then(|| {
            let mut chips = div().w_full().flex().flex_col().gap(px(6.));
            for note in &self.queue {
                let now_btn = (!is_done && self.on_interrupt.is_some()).then(|| {
                    let cb = self.on_interrupt.clone();
                    let note_text = note.text.clone();
                    let note_id = note.id.clone();
                    let hover_bg = look.hover;
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("now-{}", note.id),
                        )))
                        .role(Role::Button)
                        .aria_label("Now")
                        .test_support()
                        .flex_none()
                        .h(px(28.))
                        .px(px(8.))
                        .rounded(px(8.))
                        .bg(look.chip)
                        .hover(move |s| s.bg(hover_bg))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if let Some(f) = &cb {
                                f(note_text.as_ref(), Some(note_id.as_ref()), window, cx);
                            }
                        })
                        .child(icon_bolt(look.accent))
                        .child("Now")
                });

                let remove_btn = self.on_remove.is_some().then(|| {
                    let cb = self.on_remove.clone();
                    let note_id = note.id.clone();
                    let chip_bg = look.chip;
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("rm-{}", note.id),
                        )))
                        .role(Role::Button)
                        .aria_label("Remove queued note")
                        .test_support()
                        .flex_none()
                        .size(px(28.))
                        .rounded(px(8.))
                        .hover(move |s| s.bg(chip_bg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if let Some(f) = &cb {
                                f(note_id.as_ref(), window, cx);
                            }
                        })
                        .child(icon_x(look.muted))
                });

                let chip = div()
                    .relative()
                    .w_full()
                    .min_h(px(36.))
                    .py(px(4.))
                    .pl(px(12.))
                    .pr(px(4.))
                    .rounded(px(12.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .absolute()
                            .left(px(4.))
                            .top(px(9.))
                            .bottom(px(9.))
                            .w(px(3.))
                            .rounded_full()
                            .bg(look.accent),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .py(px(4.))
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.ink)
                            .child(note.text.clone()),
                    )
                    .when_some(now_btn, |d, b| d.child(b))
                    .when_some(remove_btn, |d, b| d.child(b));

                chips = chips.child(chip);
            }

            div()
                .w_full()
                .pt(px(12.))
                .px(px(8.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .mx(px(4.))
                        .mb(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("Queued for the next step"),
                        )
                        .child(
                            div()
                                .min_w(px(18.))
                                .h(px(18.))
                                .px(px(5.))
                                .rounded(px(6.))
                                .bg(look.hover)
                                .flex()
                                .items_center()
                                .justify_center()
                                .font(tnum_font.clone())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.text)
                                .child(self.queue.len().to_string()),
                        ),
                )
                .child(chips)
        });

        // Compose section
        let compose_el = self.compose.then(|| {
            let can_send = !is_done && !draft_value.trim().is_empty();
            let st_key = state.clone();
            let st_send = state.clone();
            let ctrl_draft_key = controlled_draft.clone();
            let ctrl_draft_send = controlled_draft.clone();
            let on_queue_key = self.on_queue.clone();
            let on_queue_btn = self.on_queue.clone();
            let on_interrupt_key = self.on_interrupt.clone();

            let input_box = div()
                .w_full()
                .min_h(px(42.))
                .py(px(5.))
                .pl(px(14.))
                .pr(px(5.))
                .rounded(px(14.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .items_end()
                .gap(px(8.))
                .when(is_done, |d| d.opacity(0.6))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .py(px(6.))
                        .font_family(theme.font_family.clone())
                        .text_size(px(13.5))
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            if is_done || ev.keystroke.key != "enter" {
                                return;
                            }
                            let is_mod =
                                ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
                            if is_mod {
                                if let Some(cb) = &on_interrupt_key
                                    && let Some(text) = st_key.update(cx, |s, cx| {
                                        s.take_draft(ctrl_draft_key.as_ref(), window, cx)
                                    })
                                {
                                    cb(&text, None, window, cx);
                                    cx.stop_propagation();
                                }
                            } else if !ev.keystroke.modifiers.shift
                                && let Some(text) = st_key.update(cx, |s, cx| {
                                    s.take_draft(ctrl_draft_key.as_ref(), window, cx)
                                })
                            {
                                if let Some(cb) = &on_queue_key {
                                    cb(&text, window, cx);
                                }
                                cx.stop_propagation();
                            }
                        })
                        .child(Textarea::new(&input_entity)),
                )
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "send")))
                        .role(Role::Button)
                        .aria_label("Queue note")
                        .test_support()
                        .flex_none()
                        .size(px(32.))
                        .rounded(px(10.))
                        .bg(look.ink)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(!can_send, |d| d.opacity(0.16))
                        .when(can_send, |d| d.cursor(CursorStyle::PointingHand))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if !can_send {
                                return;
                            }
                            if let Some(text) = st_send.update(cx, |s, cx| {
                                s.take_draft(ctrl_draft_send.as_ref(), window, cx)
                            }) && let Some(cb) = &on_queue_btn
                            {
                                cb(&text, window, cx);
                            }
                        })
                        .child(icon_arrow_up(look.on_ink)),
                );

            let mod_key = if cfg!(target_os = "macos") {
                "⌘"
            } else {
                "Ctrl"
            };
            let hints = if is_done {
                div()
                    .mt(px(8.))
                    .mx(px(6.))
                    .mb(px(2.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child("Notes still in the queue were not used")
            } else {
                div()
                    .mt(px(8.))
                    .mx(px(6.))
                    .mb(px(2.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(14.))
                    .gap_y(px(4.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(kbd_chip("↵", &look))
                            .child("next step"),
                    )
                    .when(self.on_interrupt.is_some(), |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(3.))
                                        .child(kbd_chip(mod_key, &look))
                                        .child(kbd_chip("↵", &look)),
                                )
                                .child("interrupt now"),
                        )
                    })
            };

            div()
                .w_full()
                .pt(px(10.))
                .px(px(8.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .child(input_box)
                .child(hints)
        });

        let st_measure = state;
        let measure_overlay = canvas(
            move |b, _, cx| {
                if b.size.width > px(0.) {
                    st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let mut root = div()
            .id(self.id)
            .relative()
            .w_full()
            .max_w(self.width.unwrap_or(MAX_WIDTH))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink);

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(main_card)
            .when_some(queue_el, |d, q| d.child(q))
            .when_some(compose_el, |d, c| d.child(c))
    }
}

fn kbd_chip(label: &'static str, look: &Look) -> AnyElement {
    div()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .rounded(px(5.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(look.text)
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

fn shimmer_step_el(
    text: SharedString,
    font_family: SharedString,
    color: Hsla,
    shine: Hsla,
    sweep_frac: f32,
    window: &mut Window,
) -> AnyElement {
    let mut f = font(font_family);
    f.weight = FontWeight::MEDIUM;
    let font_size = px(14.);
    let line_height = px(20.);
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

    div()
        .w_full()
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
                                if !glyph.is_emoji {
                                    let _ = win.paint_glyph(
                                        origin + glyph.position,
                                        run.font_id,
                                        glyph.id,
                                        font_size,
                                        col,
                                    );
                                }
                            }
                        }
                    };

                    paint_glyphs(color, window);

                    let w = line.width.min(bounds.size.width);
                    let center = bounds.left() + w * (-0.4 + 1.8 * sweep_frac);
                    let half_w = w * 0.34;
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

fn icon_spark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(8., 1.2));
            pb.cubic_bezier_to(p(14.8, 8.), p(8.6, 6.2), p(9.8, 7.4));
            pb.cubic_bezier_to(p(8., 14.8), p(9.8, 8.6), p(8.6, 9.8));
            pb.cubic_bezier_to(p(1.2, 8.), p(7.4, 9.8), p(6.2, 8.6));
            pb.cubic_bezier_to(p(8., 1.2), p(6.2, 7.4), p(7.4, 6.2));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn icon_step_done(circle_bg: Hsla, check_fg: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_circle(b.center(), b.size.width * (7.0 / 16.0), circle_bg, window);
            let p = |x: f32, y: f32| p_box(b, 16., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 16.0));
            pb.move_to(p(5.0, 8.2));
            pb.line_to(p(7.1, 10.3));
            pb.line_to(p(11.1, 6.0));
            if let Ok(path) = pb.build() {
                window.paint_path(path, check_fg);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn icon_step_active(color: Hsla, angle: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * (6.0 / 16.0);
            let c = b.center();
            let sw = b.size.width * (1.75 / 16.0);
            let pt = |theta: f32| {
                let (s, cs) = theta.sin_cos();
                point(c.x + r * cs, c.y + r * s)
            };
            let start = -FRAC_PI_2 + angle;
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(start));
            let radii = point(r, r);
            pb.arc_to(radii, px(0.), false, true, pt(start + FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 2. * FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 3. * FRAC_PI_2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn icon_step_pending(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * (6.0 / 16.0);
            let c = b.center();
            let sw = b.size.width * (1.4 / 16.0);
            let dashes = 8usize;
            let step = TAU / dashes as f32;
            let span = step * 0.52;
            let radii = point(r, r);
            for i in 0..dashes {
                let a0 = i as f32 * step;
                let a1 = a0 + span;
                let p0 = point(c.x + r * a0.cos(), c.y + r * a0.sin());
                let p1 = point(c.x + r * a1.cos(), c.y + r * a1.sin());
                let mut pb = PathBuilder::stroke(sw);
                pb.move_to(p0);
                pb.arc_to(radii, px(0.), false, true, p1);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn icon_bent_arrow(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (1.25 / 12.0);
            let r = b.size.width * (1.5 / 12.0);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(2.5, 2.0));
            stem.line_to(p(2.5, 6.2));
            stem.arc_to(point(r, r), px(0.), false, false, p(4.0, 7.7));
            stem.line_to(p(9.5, 7.7));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(7.2, 5.5));
            head.line_to(p(9.5, 7.7));
            head.line_to(p(7.2, 9.9));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_check_sm(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 12.0));
            pb.move_to(p(2.4, 6.3));
            pb.line_to(p(4.9, 8.8));
            pb.line_to(p(9.6, 3.6));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_bolt(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(6.8, 1.3));
            pb.line_to(p(2.3, 6.8));
            pb.line_to(p(5.8, 6.8));
            pb.line_to(p(5.0, 10.7));
            pb.line_to(p(9.7, 5.2));
            pb.line_to(p(6.2, 5.2));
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

fn icon_pause(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let sw = b.size.width * (2.0 / 12.0);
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

fn icon_arrow_up(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 15., x, y);
            let sw = b.size.width * (1.75 / 15.0);
            let mut stem = PathBuilder::stroke(sw);
            stem.move_to(p(7.5, 11.8));
            stem.line_to(p(7.5, 3.4));
            if let Ok(path) = stem.build() {
                window.paint_path(path, color);
            }
            let mut head = PathBuilder::stroke(sw);
            head.move_to(p(3.9, 6.9));
            head.line_to(p(7.5, 3.3));
            head.line_to(p(11.1, 6.9));
            if let Ok(path) = head.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(15.))
    .into_any_element()
}

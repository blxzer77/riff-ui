//! riff-uiux `RunningNow`: live background task status pill and popover list
//! with pie-ring progress indicators, pause/resume/open controls, and an
//! optional "Open Tasks" footer action.

mod style;
#[cfg(test)]
mod tests;

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, Focusable,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, anchored, canvas,
    deferred, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    FOOT_HEIGHT, HEAD_HEIGHT, LIST_MAX_HEIGHT, Look, POPOVER_OFFSET, POPOVER_WIDTH, ROW_HEIGHT,
    TRIGGER_HEIGHT,
};

/// Lifecycle state of one background task in [`RunningNow`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningTaskState {
    Running,
    Paused,
    NeedsYou,
    Done,
}

/// One background task entry shown in [`RunningNow`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningTask {
    pub id: SharedString,
    pub title: SharedString,
    pub step: SharedString,
    pub done: u32,
    pub total: u32,
    pub state: RunningTaskState,
}

impl RunningTask {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        step: impl Into<SharedString>,
        done: u32,
        total: u32,
        state: RunningTaskState,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            step: step.into(),
            done,
            total,
            state,
        }
    }
}

/// Horizontal alignment of [`RunningNow`]'s popover relative to its trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunningNowAlign {
    Start,
    #[default]
    End,
}

/// Customizable UI strings for [`RunningNow`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningNowLabels {
    pub title: SharedString,
    pub running: SharedString,
    pub needs_you: SharedString,
    pub needs_you_one: SharedString,
    pub needs_you_badge: SharedString,
    pub paused: SharedString,
    pub paused_count: SharedString,
    pub done: SharedString,
    pub pause: SharedString,
    pub resume: SharedString,
    pub open: SharedString,
    pub open_all: SharedString,
    pub empty: SharedString,
    pub idle: SharedString,
}

impl Default for RunningNowLabels {
    fn default() -> Self {
        Self {
            title: "Background tasks".into(),
            running: "running".into(),
            needs_you: "need you".into(),
            needs_you_one: "needs you".into(),
            needs_you_badge: "Needs you".into(),
            paused: "Paused".into(),
            paused_count: "paused".into(),
            done: "Done".into(),
            pause: "Pause".into(),
            resume: "Resume".into(),
            open: "Open".into(),
            open_all: "Open Tasks".into(),
            empty: "Nothing running right now".into(),
            idle: "No tasks running".into(),
        }
    }
}

pub type TaskIdHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type ActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type BoolHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// Visual/state pin overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct RunningNowPin {
    pub trigger_hovered: bool,
    pub inline_popover: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PieTone {
    Blue,
    Muted,
    Orange,
    Amber,
    Teal,
}

/// Progress fraction `0.0..=1.0` and color bucket matching `running-now.tsx`.
pub(crate) fn task_pie_metrics(task: &RunningTask) -> (f32, PieTone) {
    let progress =
        if task.state == RunningTaskState::Done || (task.total > 0 && task.done >= task.total) {
            1.0
        } else if task.total == 0 {
            0.0
        } else {
            (task.done as f32 / task.total as f32).clamp(0.0, 1.0)
        };

    let tone = match task.state {
        RunningTaskState::Done => PieTone::Blue,
        RunningTaskState::Paused => PieTone::Muted,
        RunningTaskState::Running | RunningTaskState::NeedsYou => {
            if progress <= 0.25 {
                PieTone::Orange
            } else if progress <= 0.5 {
                PieTone::Amber
            } else {
                PieTone::Teal
            }
        }
    };

    (progress, tone)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TriggerCounts {
    pub running: usize,
    pub needs_you: usize,
    pub paused: usize,
}

pub(crate) fn count_tasks(tasks: &[RunningTask]) -> TriggerCounts {
    let mut out = TriggerCounts {
        running: 0,
        needs_you: 0,
        paused: 0,
    };
    for t in tasks {
        match t.state {
            RunningTaskState::Running => out.running += 1,
            RunningTaskState::NeedsYou => out.needs_you += 1,
            RunningTaskState::Paused => out.paused += 1,
            RunningTaskState::Done => {}
        }
    }
    out
}

struct RunningNowState {
    open: bool,
    trigger_bounds: Bounds<Pixels>,
    focus_handle: FocusHandle,
}

impl RunningNowState {
    fn new(open: bool, cx: &mut Context<Self>) -> Self {
        Self {
            open,
            trigger_bounds: Bounds::default(),
            focus_handle: cx.focus_handle().tab_stop(true),
        }
    }
}

impl Focusable for RunningNowState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Live background task status pill + popover list.
#[derive(IntoElement)]
pub struct RunningNow {
    id: ElementId,
    tasks: Vec<RunningTask>,
    align: RunningNowAlign,
    open: Option<bool>,
    default_open: bool,
    labels: RunningNowLabels,
    on_pause: Option<TaskIdHandler>,
    on_resume: Option<TaskIdHandler>,
    on_open: Option<TaskIdHandler>,
    on_open_all: Option<ActionHandler>,
    on_open_change: Option<BoolHandler>,
    pin: Option<RunningNowPin>,
}

impl RunningNow {
    pub fn new(id: impl Into<ElementId>, tasks: impl IntoIterator<Item = RunningTask>) -> Self {
        Self {
            id: id.into(),
            tasks: tasks.into_iter().collect(),
            align: RunningNowAlign::End,
            open: None,
            default_open: false,
            labels: RunningNowLabels::default(),
            on_pause: None,
            on_resume: None,
            on_open: None,
            on_open_all: None,
            on_open_change: None,
            pin: None,
        }
    }

    pub fn align(mut self, align: RunningNowAlign) -> Self {
        self.align = align;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn labels(mut self, labels: RunningNowLabels) -> Self {
        self.labels = labels;
        self
    }

    pub fn on_pause(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(f));
        self
    }

    pub fn on_resume(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_resume = Some(Rc::new(f));
        self
    }

    pub fn on_open(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    pub fn on_open_all(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_open_all = Some(Rc::new(f));
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: RunningNowPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for RunningNow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();

        let state: Entity<RunningNowState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                RunningNowState::new(self.default_open, cx)
            });

        let (inner_open, trigger_bounds, focus_handle) = {
            let s = state.read(cx);
            (s.open, s.trigger_bounds, s.focus_handle.clone())
        };
        let open = self.open.unwrap_or(inner_open);
        let controlled_open = self.open.is_some();
        let trigger_hovered = pin.as_ref().is_some_and(|p| p.trigger_hovered);
        let inline_popover = pin.as_ref().is_some_and(|p| p.inline_popover);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let counts = count_tasks(&self.tasks);
        let labels = self.labels;

        // Trigger pill content
        let mut pill_inner = div().flex().items_center().gap(px(8.));

        if counts.running > 0 || counts.needs_you > 0 {
            if counts.running > 0 {
                pill_inner = pill_inner.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(hollow_ring_glyph(look.teal))
                        .child(
                            div()
                                .font(tnum_font.clone())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(format_grouped(counts.running as u64)),
                        )
                        .child(labels.running.clone()),
                );
            }
            if counts.running > 0 && counts.needs_you > 0 {
                pill_inner = pill_inner.child(div().text_color(look.faint).child("·"));
            }
            if counts.needs_you > 0 {
                let phrase = if counts.needs_you == 1 {
                    labels.needs_you_one.clone()
                } else {
                    labels.needs_you.clone()
                };
                pill_inner = pill_inner.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(div().flex_none().size(px(6.)).rounded_full().bg(look.amber))
                        .child(
                            div()
                                .font(tnum_font.clone())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(format_grouped(counts.needs_you as u64)),
                        )
                        .child(phrase),
                );
            }
        } else if counts.paused > 0 {
            pill_inner = pill_inner.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(hollow_ring_glyph(look.faint))
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(format_grouped(counts.paused as u64)),
                    )
                    .child(labels.paused_count.clone()),
            );
        } else {
            pill_inner = pill_inner.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(hollow_ring_glyph(look.faint))
                    .child(labels.idle.clone()),
            );
        }

        let st_trig = state.clone();
        let st_key = state.clone();
        let st_measure = state.clone();
        let on_open_trig = self.on_open_change.clone();
        let on_open_key = self.on_open_change.clone();
        let hover_bg = look.tray_hover;

        let trigger = div()
            .id(ElementId::from((self.id.clone(), "trigger")))
            .role(Role::Button)
            .aria_label(labels.title.clone())
            .test_support()
            .relative()
            .track_focus(&focus_handle)
            .h(TRIGGER_HEIGHT)
            .pl(px(11.))
            .pr(px(9.))
            .rounded(px(8.))
            .bg(if open || trigger_hovered {
                look.tray_hover
            } else {
                look.tray
            })
            .hover(move |s| s.bg(hover_bg))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(look.muted)
            .whitespace_nowrap()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(move |_, window, cx| {
                let next = !open;
                if !controlled_open {
                    st_trig.update(cx, |s, cx| {
                        s.open = next;
                        cx.notify();
                    });
                }
                if let Some(cb) = &on_open_trig {
                    cb(next, window, cx);
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if open && ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    if !controlled_open {
                        st_key.update(cx, |s, cx| {
                            s.open = false;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_open_key {
                        cb(false, window, cx);
                    }
                } else if !open && matches!(ev.keystroke.key.as_str(), "enter" | "space" | "down") {
                    cx.stop_propagation();
                    if !controlled_open {
                        st_key.update(cx, |s, cx| {
                            s.open = true;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &on_open_key {
                        cb(true, window, cx);
                    }
                }
            })
            .child(pill_inner)
            .child(chevron_down_glyph(open, look.icon))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        st_measure.update(cx, |s, _| {
                            s.trigger_bounds = bounds;
                        });
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        // Build popover panel when open
        let popover_el = open.then(|| {
            let panel_head = div()
                .w_full()
                .h(HEAD_HEIGHT)
                .px(px(10.))
                .pb(px(2.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(18.))
                        .text_color(look.strong)
                        .child(labels.title.clone()),
                )
                .when(!self.tasks.is_empty(), |d| {
                    d.child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child(format_grouped(self.tasks.len() as u64)),
                    )
                });

            let body_inner: AnyElement = if self.tasks.is_empty() {
                div()
                    .w_full()
                    .pt(px(14.))
                    .px(px(8.))
                    .pb(px(16.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(labels.empty.clone())
                    .into_any_element()
            } else {
                let mut rows: Vec<AnyElement> = Vec::with_capacity(self.tasks.len());
                for (idx, task) in self.tasks.iter().enumerate() {
                    let (progress, tone) = task_pie_metrics(task);
                    let pie_color = match tone {
                        PieTone::Blue => look.blue,
                        PieTone::Muted => look.muted,
                        PieTone::Orange => look.orange,
                        PieTone::Amber => look.amber,
                        PieTone::Teal => look.teal,
                    };
                    let step_text: SharedString = match task.state {
                        RunningTaskState::Done => labels.done.clone(),
                        RunningTaskState::Paused => {
                            format!("{} · {}", labels.paused, task.step).into()
                        }
                        RunningTaskState::Running | RunningTaskState::NeedsYou => task.step.clone(),
                    };

                    let right_status: AnyElement = if task.state == RunningTaskState::NeedsYou {
                        div()
                            .flex_none()
                            .h(px(20.))
                            .px(px(7.))
                            .rounded(px(5.))
                            .bg(look.badge_wash)
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(14.))
                            .text_color(look.badge)
                            .whitespace_nowrap()
                            .child(labels.needs_you_badge.clone())
                            .into_any_element()
                    } else {
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(format!("{}/{}", task.done, task.total))
                            .into_any_element()
                    };

                    let tid_main = task.id.clone();
                    let on_open_main = self.on_open.clone();
                    let mut main_area = div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("task-main-{idx}"),
                        )))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .pl(px(9.))
                        .pr(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(pie_ring_glyph(progress, pie_color))
                        .child(
                            div()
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
                                        .font_weight(FontWeight::MEDIUM)
                                        .line_height(px(18.))
                                        .text_color(if task.state == RunningTaskState::Done {
                                            look.text
                                        } else {
                                            look.ink
                                        })
                                        .child(task.title.clone()),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .text_color(look.muted)
                                        .child(step_text),
                                ),
                        )
                        .child(right_status);

                    if let Some(cb) = on_open_main {
                        main_area = main_area
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                cb(tid_main.as_ref(), window, cx);
                            });
                    }

                    let press_bg = look.press;
                    let trailing: AnyElement = match task.state {
                        RunningTaskState::NeedsYou => {
                            let tid = task.id.clone();
                            let on_open_btn = self.on_open.clone();
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("task-open-{idx}"),
                                )))
                                .role(Role::Button)
                                .aria_label(labels.open.clone())
                                .test_support()
                                .h(px(28.))
                                .px(px(9.))
                                .rounded(px(7.))
                                .bg(look.fill)
                                .hover(move |s| s.bg(press_bg))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(16.))
                                .text_color(look.ink)
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    if let Some(cb) = &on_open_btn {
                                        cb(tid.as_ref(), window, cx);
                                    }
                                })
                                .child(labels.open.clone())
                                .into_any_element()
                        }
                        RunningTaskState::Running => {
                            let tid = task.id.clone();
                            let on_pause = self.on_pause.clone();
                            let ink = look.ink;
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("task-pause-{idx}"),
                                )))
                                .role(Role::Button)
                                .aria_label(format!("{} {}", labels.pause, task.title))
                                .test_support()
                                .size(px(28.))
                                .rounded(px(7.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(look.icon)
                                .hover(move |s| s.bg(press_bg).text_color(ink))
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    if let Some(cb) = &on_pause {
                                        cb(tid.as_ref(), window, cx);
                                    }
                                })
                                .child(pause_glyph(look.icon))
                                .into_any_element()
                        }
                        RunningTaskState::Paused => {
                            let tid = task.id.clone();
                            let on_resume = self.on_resume.clone();
                            let ink = look.ink;
                            div()
                                .id(ElementId::from((
                                    self.id.clone(),
                                    format!("task-resume-{idx}"),
                                )))
                                .role(Role::Button)
                                .aria_label(format!("{} {}", labels.resume, task.title))
                                .test_support()
                                .size(px(28.))
                                .rounded(px(7.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(look.icon)
                                .hover(move |s| s.bg(press_bg).text_color(ink))
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    if let Some(cb) = &on_resume {
                                        cb(tid.as_ref(), window, cx);
                                    }
                                })
                                .child(play_glyph(look.icon))
                                .into_any_element()
                        }
                        RunningTaskState::Done => div()
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(done_check_glyph(look.blue))
                            .into_any_element(),
                    };

                    let row_hover = look.hover;
                    rows.push(
                        div()
                            .w_full()
                            .h(ROW_HEIGHT)
                            .rounded(px(8.))
                            .hover(move |s| s.bg(row_hover))
                            .flex()
                            .items_center()
                            .child(main_area)
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(40.))
                                    .pr(px(6.))
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .child(trailing),
                            )
                            .into_any_element(),
                    );
                }

                div()
                    .id(ElementId::from((self.id.clone(), "list")))
                    .w_full()
                    .max_h(LIST_MAX_HEIGHT)
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(rows)
                    .into_any_element()
            };

            let body_card = div()
                .w_full()
                .p(px(4.))
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .child(body_inner);

            let footer = self.on_open_all.clone().map(|on_all| {
                let foot_hover = look.tray_hover;
                div().w_full().pt(px(4.)).child(
                    div()
                        .id(ElementId::from((self.id.clone(), "open-all")))
                        .role(Role::Button)
                        .aria_label(labels.open_all.clone())
                        .test_support()
                        .w_full()
                        .h(FOOT_HEIGHT)
                        .pl(px(13.))
                        .pr(px(9.))
                        .rounded(px(10.))
                        .hover(move |s| s.bg(foot_hover))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            on_all(window, cx);
                        })
                        .child(clipboard_check_glyph(look.icon))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(labels.open_all.clone()),
                        )
                        .child(chevron_right_glyph(look.icon)),
                )
            });

            let max_pop_w = (window.viewport_size().width - px(32.)).max(px(220.));
            let pop_w = POPOVER_WIDTH.min(max_pop_w);

            div()
                .w(pop_w)
                .p(px(4.))
                .rounded(px(16.))
                .bg(look.tray)
                .shadow(look.pop_shadow.clone())
                .font_family(theme.font_family.clone())
                .text_color(look.ink)
                .flex()
                .flex_col()
                .child(panel_head)
                .child(body_card)
                .when_some(footer, |d, f| d.child(f))
        });

        let root = div()
            .id(self.id)
            .relative()
            .font_family(theme.font_family)
            .text_color(look.ink);

        if inline_popover {
            let align_end = self.align == RunningNowAlign::End;
            return root
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(POPOVER_OFFSET)
                        .when(align_end, |d| d.items_end())
                        .when(!align_end, |d| d.items_start())
                        .child(trigger)
                        .when_some(popover_el, |d, p| d.child(p)),
                )
                .into_any_element();
        }

        let st_out = state.clone();
        let on_open_out = self.on_open_change.clone();
        let align = self.align;
        let pop_w = POPOVER_WIDTH.min((window.viewport_size().width - px(32.)).max(px(220.)));

        root.child(trigger)
            .when_some(popover_el, |d, pop| {
                let positioned = div()
                    .on_mouse_down_out(move |_, window, cx| {
                        if !controlled_open {
                            st_out.update(cx, |s, cx| {
                                s.open = false;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_open_out {
                            cb(false, window, cx);
                        }
                    })
                    .child(pop);

                let pos_x = match align {
                    RunningNowAlign::Start => trigger_bounds.left(),
                    RunningNowAlign::End => (trigger_bounds.right() - pop_w).max(px(16.)),
                };
                let pos_y = trigger_bounds.bottom() + POPOVER_OFFSET;

                d.child(
                    deferred(
                        anchored()
                            .position(point(pos_x, pos_y))
                            .snap_to_window_with_margin(px(16.))
                            .child(positioned),
                    )
                    .with_priority(2),
                )
            })
            .into_any_element()
    }
}

fn hollow_ring_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 8.;
            let c = b.center();
            let r = px(3.25 * s);
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            let radii = point(r, r);
            pb.move_to(Point::new(c.x + r, c.y));
            pb.arc_to(radii, px(0.), false, true, Point::new(c.x, c.y + r));
            pb.arc_to(radii, px(0.), false, true, Point::new(c.x - r, c.y));
            pb.arc_to(radii, px(0.), false, true, Point::new(c.x, c.y - r));
            pb.arc_to(radii, px(0.), false, true, Point::new(c.x + r, c.y));
            pb.close();
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(8.))
    .into_any_element()
}

fn pie_ring_glyph(progress: f32, color: Hsla) -> AnyElement {
    let progress = progress.clamp(0.0, 1.0);
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 14.;
            let c = b.center();

            // Outer ring cx=7 cy=7 r=6 strokeWidth=1.5
            let r_out = px(6.0 * s);
            let radii = point(r_out, r_out);
            let mut ring = PathBuilder::stroke(px(1.5 * s));
            ring.move_to(Point::new(c.x + r_out, c.y));
            ring.arc_to(radii, px(0.), false, true, Point::new(c.x, c.y + r_out));
            ring.arc_to(radii, px(0.), false, true, Point::new(c.x - r_out, c.y));
            ring.arc_to(radii, px(0.), false, true, Point::new(c.x, c.y - r_out));
            ring.arc_to(radii, px(0.), false, true, Point::new(c.x + r_out, c.y));
            ring.close();
            if let Ok(p) = ring.build() {
                window.paint_path(p, color);
            }

            // Inner pie wedge r=4 starting at 12 o'clock clockwise
            let r_in = 4.0 * s;
            if progress >= 0.999 {
                paint_circle(c, px(r_in), color, window);
            } else if progress > 0.001 {
                let sweep = progress * TAU;
                let steps = ((sweep / TAU) * 32.0).ceil().max(4.0) as usize;
                let mut wedge = PathBuilder::fill();
                wedge.move_to(c);
                for i in 0..=steps {
                    let a = -FRAC_PI_2 + sweep * (i as f32 / steps as f32);
                    wedge.line_to(Point::new(
                        c.x + px(a.cos() * r_in),
                        c.y + px(a.sin() * r_in),
                    ));
                }
                wedge.close();
                if let Ok(p) = wedge.build() {
                    window.paint_path(p, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn chevron_down_glyph(open: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let pt = |x: f32, y: f32| {
                let (rx, ry) = if open { (12. - x, 12. - y) } else { (x, y) };
                b.origin + point(px(rx * s), px(ry * s))
            };
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(pt(3.0, 4.5));
            pb.line_to(pt(6.0, 7.5));
            pb.line_to(pt(9.0, 4.5));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn chevron_right_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(pt(4.5, 3.0));
            pb.line_to(pt(7.5, 6.0));
            pb.line_to(pt(4.5, 9.0));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn pause_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 14.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let sw = px(1.8 * s);
            let mut left = PathBuilder::stroke(sw);
            left.move_to(pt(5.0, 3.5));
            left.line_to(pt(5.0, 10.5));
            if let Ok(p) = left.build() {
                window.paint_path(p, color);
            }
            let mut right = PathBuilder::stroke(sw);
            right.move_to(pt(9.0, 3.5));
            right.line_to(pt(9.0, 10.5));
            if let Ok(p) = right.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn play_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 14.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::fill();
            pb.move_to(pt(4.5, 3.2));
            pb.line_to(pt(10.8, 7.0));
            pb.line_to(pt(4.5, 10.8));
            pb.close();
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn done_check_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 14.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::stroke(px(1.7 * s));
            pb.move_to(pt(3.4, 7.3));
            pb.line_to(pt(5.8, 9.7));
            pb.line_to(pt(10.6, 4.5));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn clipboard_check_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 14.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let sw = px(1.3 * s);

            // Clip top
            let mut clip = PathBuilder::stroke(sw);
            clip.move_to(pt(5.2, 2.2));
            clip.line_to(pt(8.8, 2.2));
            clip.line_to(pt(8.8, 3.8));
            clip.line_to(pt(5.2, 3.8));
            clip.close();
            if let Ok(p) = clip.build() {
                window.paint_path(p, color);
            }

            // Board outline
            let mut board = PathBuilder::stroke(sw);
            board.move_to(pt(5.0, 3.0));
            board.line_to(pt(3.2, 3.0));
            board.line_to(pt(3.2, 11.8));
            board.line_to(pt(10.8, 11.8));
            board.line_to(pt(10.8, 3.0));
            board.line_to(pt(9.0, 3.0));
            if let Ok(p) = board.build() {
                window.paint_path(p, color);
            }

            // Check inside board
            let mut chk = PathBuilder::stroke(sw);
            chk.move_to(pt(5.0, 7.6));
            chk.line_to(pt(6.4, 9.0));
            chk.line_to(pt(9.2, 6.0));
            if let Ok(p) = chk.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

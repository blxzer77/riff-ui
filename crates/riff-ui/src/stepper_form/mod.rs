//! riff-uiux `StepperForm`: multi-step onboarding & setup wizard tray containing a step
//! progress indicator, white form card with field / prefixed input / email tags / choice cards /
//! review summary / completion state, Back/Continue/Submit footer, and per-step validation.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled, Window, canvas, div,
    point, prelude::FluentBuilder as _, px, svg,
};

use crate::paint::{self, Fill, Scale, tabular_figures};
use crate::theme::RiffTheme;
use style::{MAX_WIDTH, StepperLook};

/// One choice option rendered inside [`StepperBody::Choices`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepperChoice {
    pub value: SharedString,
    pub title: SharedString,
    pub aside: Option<SharedString>,
    pub description: Option<SharedString>,
    pub badge: Option<SharedString>,
}

impl StepperChoice {
    pub fn new(value: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            title: title.into(),
            aside: None,
            description: None,
            badge: None,
        }
    }

    pub fn aside(mut self, aside: impl Into<SharedString>) -> Self {
        self.aside = Some(aside.into());
        self
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }
}

/// One labeled row inside [`StepperBody::Review`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepperReviewRow {
    pub label: SharedString,
    pub value: SharedString,
    pub step_index: Option<usize>,
}

impl StepperReviewRow {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            step_index: None,
        }
    }

    pub fn step(mut self, idx: usize) -> Self {
        self.step_index = Some(idx);
        self
    }
}

/// Text/tag field descriptor inside [`StepperBody::Fields`].
#[derive(Clone, Debug)]
pub struct StepperFieldSpec {
    pub name: SharedString,
    pub label: SharedString,
    pub prefix: Option<SharedString>,
    pub value: SharedString,
    pub placeholder: SharedString,
    pub hint: Option<SharedString>,
    pub error: Option<SharedString>,
    pub optional: bool,
    pub tags: Option<Vec<SharedString>>,
}

impl StepperFieldSpec {
    pub fn input(name: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            prefix: None,
            value: SharedString::default(),
            placeholder: SharedString::default(),
            hint: None,
            error: None,
            optional: false,
            tags: None,
        }
    }

    pub fn tags(
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        tags: Vec<SharedString>,
    ) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            prefix: None,
            value: SharedString::default(),
            placeholder: SharedString::from("name@company.com"),
            hint: None,
            error: None,
            optional: false,
            tags: Some(tags),
        }
    }

    pub fn prefix(mut self, p: impl Into<SharedString>) -> Self {
        self.prefix = Some(p.into());
        self
    }

    pub fn value(mut self, v: impl Into<SharedString>) -> Self {
        self.value = v.into();
        self
    }

    pub fn placeholder(mut self, p: impl Into<SharedString>) -> Self {
        self.placeholder = p.into();
        self
    }

    pub fn hint(mut self, h: impl Into<SharedString>) -> Self {
        self.hint = Some(h.into());
        self
    }

    pub fn error(mut self, e: impl Into<SharedString>) -> Self {
        self.error = Some(e.into());
        self
    }

    pub fn optional(mut self, opt: bool) -> Self {
        self.optional = opt;
        self
    }
}

/// Custom body render closure for [`StepperBody::Custom`].
pub type StepCustomFn = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Per-step validation closure returning a map of `field_name -> error_message`.
pub type StepValidateFn =
    Rc<dyn Fn(&HashMap<SharedString, SharedString>) -> HashMap<SharedString, SharedString>>;

/// Built-in content variants rendered inside each [`StepperStep`].
#[derive(Clone)]
pub enum StepperBody {
    Fields(Vec<StepperFieldSpec>),
    Choices {
        options: Vec<StepperChoice>,
        selected: SharedString,
    },
    Review(Vec<StepperReviewRow>),
    Custom(StepCustomFn),
}

/// Definition of a single step in [`StepperForm`].
#[derive(Clone)]
pub struct StepperStep {
    pub id: SharedString,
    pub title: SharedString,
    pub heading: Option<SharedString>,
    pub description: Option<SharedString>,
    pub body: StepperBody,
    pub validate: Option<StepValidateFn>,
}

impl StepperStep {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        body: StepperBody,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            heading: None,
            description: None,
            body,
            validate: None,
        }
    }

    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    pub fn description(mut self, desc: impl Into<SharedString>) -> Self {
        self.description = Some(desc.into());
        self
    }
}

type StepCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type CompleteCb = Rc<dyn Fn(&mut Window, &mut App)>;
type ChoiceCb = Rc<dyn Fn(usize, &str, &mut Window, &mut App)>;

/// Multi-step wizard container matching riff-uiux's `StepperForm`.
#[derive(IntoElement)]
pub struct StepperForm {
    id: ElementId,
    steps: Vec<StepperStep>,
    initial_step: usize,
    step: Option<usize>,
    submit_label: SharedString,
    submitting: bool,
    submitting_label: SharedString,
    completed: bool,
    success_title: SharedString,
    success_description: Option<SharedString>,
    submit_error: Option<SharedString>,
    width: Option<Pixels>,
    on_step_change: Option<StepCb>,
    on_choice_change: Option<ChoiceCb>,
    on_complete: Option<CompleteCb>,
}

struct StepperController {
    focus_handle: FocusHandle,
    initialized: bool,
    own_step: usize,
    furthest_step: usize,
    own_done: bool,
    own_choices: HashMap<usize, SharedString>,
}

impl StepperForm {
    /// Creates a multi-step wizard form.
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = StepperStep>) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().collect(),
            initial_step: 0,
            step: None,
            submit_label: SharedString::from("Finish"),
            submitting: false,
            submitting_label: SharedString::from("Creating…"),
            completed: false,
            success_title: SharedString::from("All done"),
            success_description: None,
            submit_error: None,
            width: None,
            on_step_change: None,
            on_choice_change: None,
            on_complete: None,
        }
    }

    pub fn initial_step(mut self, idx: usize) -> Self {
        self.initial_step = idx;
        self
    }

    pub fn step(mut self, idx: usize) -> Self {
        self.step = Some(idx);
        self
    }

    pub fn submit_label(mut self, label: impl Into<SharedString>) -> Self {
        self.submit_label = label.into();
        self
    }

    pub fn submitting(mut self, busy: bool) -> Self {
        self.submitting = busy;
        self
    }

    pub fn submitting_label(mut self, label: impl Into<SharedString>) -> Self {
        self.submitting_label = label.into();
        self
    }

    pub fn completed(mut self, done: bool) -> Self {
        self.completed = done;
        self
    }

    pub fn success_title(mut self, title: impl Into<SharedString>) -> Self {
        self.success_title = title.into();
        self
    }

    pub fn success_description(mut self, desc: impl Into<SharedString>) -> Self {
        self.success_description = Some(desc.into());
        self
    }

    pub fn submit_error(mut self, err: impl Into<SharedString>) -> Self {
        self.submit_error = Some(err.into());
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_step_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_step_change = Some(Rc::new(f));
        self
    }

    pub fn on_choice_change(
        mut self,
        f: impl Fn(usize, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choice_change = Some(Rc::new(f));
        self
    }

    pub fn on_complete(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_complete = Some(Rc::new(f));
        self
    }
}

fn step_key(base: &ElementId, prefix: &str, idx: usize) -> ElementId {
    (
        base.clone(),
        SharedString::from(format!("stp-{prefix}-{idx}")),
    )
        .into()
}

impl RenderOnce for StepperForm {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = StepperLook::from_theme(&theme);
        let total = self.steps.len().max(1);
        let init_step = self.initial_step.min(total - 1);

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |_, cx| StepperController {
            focus_handle: cx.focus_handle().tab_stop(true),
            initialized: false,
            own_step: init_step,
            furthest_step: init_step,
            own_done: false,
            own_choices: HashMap::new(),
        });

        let (_fh, own_step, furthest_step, own_done, own_choices) =
            ctrl_entity.update(cx, |ctrl, _| {
                if !ctrl.initialized {
                    ctrl.own_step = init_step;
                    ctrl.furthest_step = init_step;
                    ctrl.initialized = true;
                }
                let eff_step = self.step.unwrap_or(ctrl.own_step).min(total - 1);
                if eff_step > ctrl.furthest_step {
                    ctrl.furthest_step = eff_step;
                }
                (
                    ctrl.focus_handle.clone(),
                    ctrl.own_step,
                    ctrl.furthest_step,
                    ctrl.own_done,
                    ctrl.own_choices.clone(),
                )
            });

        let is_controlled = self.step.is_some();
        let active_step = self.step.unwrap_or(own_step).min(total - 1);
        let furthest = furthest_step.max(active_step);
        let is_done = self.completed || own_done;
        let is_last = active_step + 1 >= total;

        let step_items: Vec<_> = self
            .steps
            .iter()
            .enumerate()
            .map(|(idx, step)| {
                let state = if is_done || (idx < furthest && idx != active_step) {
                    0u8 // done
                } else if idx == active_step {
                    1u8 // current
                } else {
                    2u8 // upcoming
                };
                let clickable =
                    !is_done && !self.submitting && idx != active_step && idx <= furthest;
                let label_col = match state {
                    0 => look.text,
                    1 => look.ink,
                    _ => look.muted,
                };
                let mark_col = if state <= 1 { look.ink } else { look.faint };
                let ctrl_jmp = ctrl_entity.clone();
                let on_step = self.on_step_change.clone();

                div().flex_1().min_w_0().flex().justify_center().child(
                    div()
                        .id(step_key(&self.id, "hdr", idx))
                        .h(px(26.))
                        .px(px(6.))
                        .max_w_full()
                        .rounded(theme.radius_sm + px(1.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .when(clickable, |d| {
                            d.role(Role::Button)
                                .cursor(CursorStyle::PointingHand)
                                .hover(|s| s.bg(look.ring))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    ctrl_jmp.update(cx, |s, cx| {
                                        if !is_controlled {
                                            s.own_step = idx;
                                        }
                                        cx.notify();
                                    });
                                    if let Some(cb) = &on_step {
                                        cb(idx, window, cx);
                                    }
                                })
                        })
                        .child(
                            div()
                                .min_w(px(14.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.5))
                                .font_features(tabular_figures())
                                .text_color(mark_col)
                                .when(state == 0, |d| {
                                    d.child(
                                        div().size(px(13.)).child(
                                            canvas(
                                                |_, _, _| {},
                                                move |bounds, _, window, _| {
                                                    paint_check(bounds, mark_col, window);
                                                },
                                            )
                                            .size_full(),
                                        ),
                                    )
                                })
                                .when(state != 0, |d| d.child(format!("{}.", idx + 1))),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.5))
                                .font_weight(if state == 1 {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(label_col)
                                .child(step.title.clone()),
                        ),
                )
            })
            .collect();

        let pane_content: AnyElement = if is_done {
            let check_bg = look.primary;
            let check_fg = look.on_primary;
            let ring_halo = look.ring;

            div()
                .px(px(20.))
                .pt(px(40.))
                .pb(px(34.))
                .flex()
                .flex_col()
                .items_center()
                .text_center()
                .child(
                    div().size(px(44.)).mb(px(14.)).flex_none().child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                paint::paint_box(
                                    bounds,
                                    px(999.),
                                    px(0.),
                                    Fill::Solid(check_bg),
                                    Hsla::transparent_black(),
                                    &[crate::theme::css_shadow(0., 0., 6., ring_halo)],
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    false,
                                    window,
                                );
                                let inner = Bounds::new(
                                    point(bounds.center().x - px(10.), bounds.center().y - px(10.)),
                                    gpui_kit::size(px(20.), px(20.)),
                                );
                                paint_check(inner, check_fg, window);
                            },
                        )
                        .size_full(),
                    ),
                )
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(20.8))
                        .text_color(look.ink)
                        .child(self.success_title),
                )
                .when_some(self.success_description, |d, desc| {
                    d.child(
                        div()
                            .mt(px(4.))
                            .max_w(px(360.))
                            .text_size(px(13.5))
                            .text_color(look.muted)
                            .child(desc),
                    )
                })
                .into_any_element()
        } else {
            let cur_step = &self.steps[active_step];
            let heading = cur_step
                .heading
                .clone()
                .unwrap_or_else(|| cur_step.title.clone());
            let body_el = match &cur_step.body {
                StepperBody::Custom(f) => f(window, cx),
                StepperBody::Fields(fields) => {
                    let field_els = fields.iter().enumerate().map(|(fi, f)| {
                        let invalid = f.error.is_some();
                        let box_edge = if invalid { look.danger } else { look.edge };
                        let box_inner = if let Some(tags) = &f.tags {
                            let chips = tags.iter().map(|t| {
                                div()
                                    .h(px(28.))
                                    .pl(px(10.))
                                    .pr(px(4.))
                                    .rounded(theme.radius_sm + px(1.))
                                    .bg(look.chip)
                                    .flex()
                                    .items_center()
                                    .gap(px(2.))
                                    .text_size(px(13.))
                                    .text_color(look.ink)
                                    .child(t.clone())
                                    .child(
                                        div()
                                            .size(px(24.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg()
                                                    .path("icons/x.svg")
                                                    .size(px(13.))
                                                    .text_color(look.muted),
                                            ),
                                    )
                            });
                            div()
                                .min_h(px(38.))
                                .p(px(5.))
                                .rounded(theme.radius)
                                .bg(look.field)
                                .border_1()
                                .border_color(box_edge)
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .children(chips)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(120.))
                                        .h(px(28.))
                                        .px(px(7.))
                                        .flex()
                                        .items_center()
                                        .text_size(px(14.))
                                        .text_color(look.faint)
                                        .child(if tags.is_empty() {
                                            f.placeholder.clone()
                                        } else {
                                            SharedString::from("Add another")
                                        }),
                                )
                                .into_any_element()
                        } else {
                            let is_empty = f.value.is_empty();
                            div()
                                .min_h(px(38.))
                                .px(px(12.))
                                .rounded(theme.radius)
                                .bg(look.field)
                                .border_1()
                                .border_color(box_edge)
                                .flex()
                                .items_center()
                                .when_some(f.prefix.clone(), |d, pfx| {
                                    d.child(
                                        div()
                                            .text_size(px(14.))
                                            .text_color(look.muted)
                                            .whitespace_nowrap()
                                            .child(pfx),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(14.))
                                        .text_color(if is_empty { look.faint } else { look.ink })
                                        .child(if is_empty {
                                            f.placeholder.clone()
                                        } else {
                                            f.value.clone()
                                        }),
                                )
                                .into_any_element()
                        };

                        let _ = fi;
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .mb(px(6.))
                                    .flex()
                                    .items_baseline()
                                    .justify_between()
                                    .gap(px(8.))
                                    .text_size(px(12.5))
                                    .line_height(px(18.125))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(f.label.clone())
                                    .when(f.optional, |d| {
                                        d.child(
                                            div()
                                                .font_weight(FontWeight::NORMAL)
                                                .text_color(look.muted)
                                                .child("Optional"),
                                        )
                                    }),
                            )
                            .child(box_inner)
                            .when_some(f.error.clone(), |d, err| {
                                d.child(
                                    div()
                                        .pt(px(6.))
                                        .text_size(px(12.5))
                                        .line_height(px(18.125))
                                        .text_color(look.danger)
                                        .child(err),
                                )
                            })
                            .when(f.error.is_none() && f.hint.is_some(), |d| {
                                d.child(
                                    div()
                                        .pt(px(6.))
                                        .text_size(px(12.5))
                                        .line_height(px(18.125))
                                        .text_color(look.muted)
                                        .child(f.hint.clone().unwrap_or_default()),
                                )
                            })
                    });
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .children(field_els)
                        .into_any_element()
                }
                StepperBody::Choices { options, selected } => {
                    let chosen = own_choices
                        .get(&active_step)
                        .cloned()
                        .unwrap_or_else(|| selected.clone());
                    let cols = options.iter().enumerate().map(|(ci, opt)| {
                        let checked = opt.value == chosen;
                        let val_c = opt.value.clone();
                        let ctrl_ch = ctrl_entity.clone();
                        let cb_ch = self.on_choice_change.clone();
                        let accent = look.accent;
                        let edge = look.edge;
                        let card_bg = if checked {
                            look.accent_soft
                        } else {
                            look.field
                        };
                        let r = theme.radius + px(2.);

                        div()
                            .id(step_key(&self.id, "choice", ci))
                            .role(Role::RadioButton)
                            .aria_toggled(checked.into())
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .p(px(12.))
                            .rounded(r)
                            .bg(card_bg)
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                ctrl_ch.update(cx, |s, cx| {
                                    s.own_choices.insert(active_step, val_c.clone());
                                    cx.notify();
                                });
                                if let Some(cb) = &cb_ch {
                                    cb(active_step, &val_c, window, cx);
                                }
                            })
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        if checked {
                                            paint::paint_box(
                                                bounds,
                                                r,
                                                px(1.5),
                                                Fill::Solid(Hsla::transparent_black()),
                                                accent,
                                                &[crate::theme::css_shadow(
                                                    0.,
                                                    0.,
                                                    3.,
                                                    paint::rgba(1, 144, 254, 0.1),
                                                )],
                                                Scale {
                                                    center: bounds.center(),
                                                    factor: 1.,
                                                },
                                                false,
                                                window,
                                            );
                                        } else {
                                            paint::paint_box(
                                                bounds,
                                                r,
                                                px(1.),
                                                Fill::Solid(Hsla::transparent_black()),
                                                edge,
                                                &[],
                                                Scale {
                                                    center: bounds.center(),
                                                    factor: 1.,
                                                },
                                                false,
                                                window,
                                            );
                                        }
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(look.ink)
                                            .child(opt.title.clone()),
                                    )
                                    .when_some(opt.badge.clone(), |d, bdg| {
                                        d.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded(theme.radius_sm - px(1.))
                                                .bg(look.chip)
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.text)
                                                .child(bdg),
                                        )
                                    })
                                    .child(
                                        div()
                                            .ml_auto()
                                            .size(px(16.))
                                            .flex_none()
                                            .rounded(px(999.))
                                            .border_color(if checked { accent } else { edge })
                                            .border_1()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(checked, |d| {
                                                d.child(
                                                    div().size(px(8.)).rounded(px(999.)).bg(accent),
                                                )
                                            }),
                                    ),
                            )
                            .when_some(opt.aside.clone(), |d, aside| {
                                d.child(
                                    div()
                                        .text_size(px(13.))
                                        .font_features(tabular_figures())
                                        .text_color(look.ink)
                                        .child(aside),
                                )
                            })
                            .when_some(opt.description.clone(), |d, desc| {
                                d.child(
                                    div()
                                        .mt(px(4.))
                                        .text_size(px(12.))
                                        .line_height(px(16.8))
                                        .text_color(look.muted)
                                        .child(desc),
                                )
                            })
                    });

                    div().flex().gap(px(8.)).children(cols).into_any_element()
                }
                StepperBody::Review(rows) => {
                    let row_els = rows.iter().enumerate().map(|(ri, r)| {
                        let ctrl_ed = ctrl_entity.clone();
                        let on_ed = self.on_step_change.clone();
                        let target = r.step_index;

                        div()
                            .when(ri > 0, |d| d.border_t_1().border_color(look.line))
                            .pl(px(14.))
                            .pr(px(8.))
                            .py(px(11.))
                            .flex()
                            .items_baseline()
                            .gap(px(12.))
                            .child(
                                div()
                                    .w(px(96.))
                                    .flex_none()
                                    .text_size(px(12.5))
                                    .text_color(look.muted)
                                    .child(r.label.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(look.ink)
                                    .child(r.value.clone()),
                            )
                            .when_some(target, |d, tgt| {
                                d.child(
                                    div()
                                        .id(step_key(&self.id, "edit", ri))
                                        .role(Role::Button)
                                        .h(px(26.))
                                        .px(px(8.))
                                        .my(px(-4.))
                                        .rounded(theme.radius_sm)
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.text)
                                        .cursor(CursorStyle::PointingHand)
                                        .hover(|s| s.bg(look.hover).text_color(look.ink))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, window, cx| {
                                            ctrl_ed.update(cx, |s, cx| {
                                                if !is_controlled {
                                                    s.own_step = tgt;
                                                }
                                                cx.notify();
                                            });
                                            if let Some(cb) = &on_ed {
                                                cb(tgt, window, cx);
                                            }
                                        })
                                        .child("Edit"),
                                )
                            })
                    });

                    div()
                        .rounded(theme.radius_lg - px(4.))
                        .border_1()
                        .border_color(look.line)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .children(row_els)
                        .into_any_element()
                }
            };

            div()
                .px(px(20.))
                .pt(px(20.))
                .pb(px(8.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(20.8))
                        .text_color(look.ink)
                        .child(heading),
                )
                .when_some(cur_step.description.clone(), |d, desc| {
                    d.child(
                        div()
                            .mt(px(4.))
                            .text_size(px(13.5))
                            .line_height(px(19.6))
                            .text_color(look.muted)
                            .child(desc),
                    )
                })
                .child(div().mt(px(18.)).child(body_el))
                .into_any_element()
        };

        let ctrl_back = ctrl_entity.clone();
        let on_back = self.on_step_change.clone();
        let ctrl_next = ctrl_entity;
        let on_next_step = self.on_step_change;
        let on_complete = self.on_complete;
        let card_r = theme.radius_lg;
        let card_bg = look.card;
        let card_shadows = look.card_shadows.clone();

        div()
            .id(self.id.clone())
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w).max_w(w))
            .p(px(4.))
            .rounded(theme.radius_lg + px(4.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(19.6))
            .text_color(look.text)
            .child(
                div()
                    .px(px(6.))
                    .pt(px(6.))
                    .pb(px(4.))
                    .flex()
                    .items_center()
                    .children(step_items),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .rounded(card_r)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                paint::paint_box(
                                    bounds,
                                    card_r,
                                    px(1.),
                                    Fill::Solid(card_bg),
                                    Hsla::transparent_black(),
                                    &card_shadows,
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    false,
                                    window,
                                );
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(pane_content)
                    .when(!is_done, |d| {
                        d.child(
                            div()
                                .px(px(16.))
                                .pt(px(12.))
                                .pb(px(16.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .when(active_step > 0, |f| {
                                    f.child(
                                        div()
                                            .id((self.id.clone(), "back"))
                                            .role(Role::Button)
                                            .h(px(36.))
                                            .pl(px(8.))
                                            .pr(px(12.))
                                            .rounded(theme.radius)
                                            .flex()
                                            .items_center()
                                            .gap(px(4.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.text)
                                            .when(!self.submitting, |b| {
                                                b.cursor(CursorStyle::PointingHand)
                                                    .hover(|s| {
                                                        s.bg(look.hover).text_color(look.ink)
                                                    })
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation()
                                                    })
                                                    .on_click(move |_, window, cx| {
                                                        let prev = active_step - 1;
                                                        ctrl_back.update(cx, |s, cx| {
                                                            if !is_controlled {
                                                                s.own_step = prev;
                                                            }
                                                            cx.notify();
                                                        });
                                                        if let Some(cb) = &on_back {
                                                            cb(prev, window, cx);
                                                        }
                                                    })
                                            })
                                            .child(
                                                div().size(px(16.)).child(
                                                    canvas(|_, _, _| {}, {
                                                        let col = look.text;
                                                        move |bounds, _, window, _| {
                                                            paint_back_arrow(bounds, col, window);
                                                        }
                                                    })
                                                    .size_full(),
                                                ),
                                            )
                                            .child("Back"),
                                    )
                                })
                                .when_some(self.submit_error, |f, err| {
                                    f.child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(12.5))
                                            .text_color(look.danger)
                                            .child(err),
                                    )
                                })
                                .child(
                                    div()
                                        .id((self.id.clone(), "next"))
                                        .role(Role::Button)
                                        .ml_auto()
                                        .h(px(36.))
                                        .px(px(15.))
                                        .rounded(theme.radius)
                                        .bg(look.primary)
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.on_primary)
                                        .when(self.submitting, |b| b.opacity(0.75))
                                        .when(!self.submitting, |b| {
                                            b.cursor(CursorStyle::PointingHand)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(move |_, window, cx| {
                                                    if is_last {
                                                        ctrl_next.update(cx, |s, cx| {
                                                            if !is_controlled {
                                                                s.own_done = true;
                                                            }
                                                            cx.notify();
                                                        });
                                                        if let Some(cb) = &on_complete {
                                                            cb(window, cx);
                                                        }
                                                    } else {
                                                        let next = (active_step + 1).min(total - 1);
                                                        ctrl_next.update(cx, |s, cx| {
                                                            if !is_controlled {
                                                                s.own_step = next;
                                                                s.furthest_step =
                                                                    s.furthest_step.max(next);
                                                            }
                                                            cx.notify();
                                                        });
                                                        if let Some(cb) = &on_next_step {
                                                            cb(next, window, cx);
                                                        }
                                                    }
                                                })
                                        })
                                        .child(if self.submitting {
                                            self.submitting_label
                                        } else if is_last {
                                            self.submit_label
                                        } else {
                                            SharedString::from("Continue")
                                        }),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }
}

fn paint_check(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2.4 * s));
    b.move_to(p(5., 13.));
    b.line_to(p(9.5, 17.5));
    b.line_to(p(19., 7.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_back_arrow(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(15., 6.));
    b.line_to(p(9., 12.));
    b.line_to(p(15., 18.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

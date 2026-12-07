//! riff-uiux `Checkbox`: 16×16 check/dash box with optional description, inline error,
//! and selectable `Card` variant, backed by [`gpui_base::checkbox::Checkbox`].

#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::{self, CheckboxState, Easing, Transition, transition};
use gpui_kit::{
    App, Bounds, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, MouseUpEvent,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, size,
};

use crate::field::{MESSAGE_DURATION, message_enter};
use crate::paint::{self, Fill, Scale, mix};
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

const BOX_SIZE: Pixels = px(16.);
const CONTROL_HEIGHT: Pixels = px(20.);
const BOX_RADIUS: Pixels = px(5.);
const ACTIVE_SCALE: f32 = 0.9;
const DISABLED_OPACITY: f32 = 0.5;
const TICK_DURATION: Duration = Duration::from_millis(260);
const DASH_DURATION: Duration = Duration::from_millis(200);
const BOX_DURATION: Duration = Duration::from_millis(160);
const CARD_DURATION: Duration = Duration::from_millis(200);

/// Visual presentation of [`Checkbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckboxVariant {
    #[default]
    Plain,
    /// Bordered clickable row that highlights softly when checked.
    Card,
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckboxPinState {
    pub hovered: bool,
    pub active: bool,
    pub focused: bool,
}

type ChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// Checkbox matching `riff-uiux`'s `Checkbox`.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: Option<SharedString>,
    description: Option<SharedString>,
    checked: Option<bool>,
    default_checked: bool,
    indeterminate: bool,
    disabled: bool,
    invalid: bool,
    error: Option<SharedString>,
    variant: CheckboxVariant,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    pin_state: Option<CheckboxPinState>,
    freeze_at: Option<Duration>,
}

use gpui_kit::ElementId;

impl Checkbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            description: None,
            checked: None,
            default_checked: false,
            indeterminate: false,
            disabled: false,
            invalid: false,
            error: None,
            variant: CheckboxVariant::Plain,
            width: None,
            accessibility_label: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        let d = description.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn default_checked(mut self, default_checked: bool) -> Self {
        self.default_checked = default_checked;
        self
    }

    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        let e = error.into();
        if e.is_empty() {
            self.error = None;
        } else {
            self.error = Some(e);
            self.invalid = true;
        }
        self
    }

    pub fn variant(mut self, variant: CheckboxVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn card(mut self) -> Self {
        self.variant = CheckboxVariant::Card;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: CheckboxPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

#[derive(Default)]
struct CheckboxController {
    initialized: bool,
    inner_checked: bool,
    hovered: bool,
    active: bool,
    last_visual_mark: (bool, bool),
    mark_since: Option<Instant>,
    last_error: Option<SharedString>,
    error_since: Option<Instant>,
}

#[derive(Clone)]
struct CheckboxLook {
    ink: Hsla,
    subtle: Hsla,
    surface: Hsla,
    edge: Hsla,
    edge_hover: Hsla,
    fill: Hsla,
    on_fill: Hsla,
    card_border: Hsla,
    card_border_hover: Hsla,
    card_border_on: Hsla,
    card_wash: Hsla,
    card_shadow: Vec<gpui_kit::BoxShadow>,
    card_shadow_hover: Vec<gpui_kit::BoxShadow>,
    card_shadow_on: Vec<gpui_kit::BoxShadow>,
    box_shadow: gpui_kit::BoxShadow,
    danger: Hsla,
    focus: Hsla,
}

impl CheckboxLook {
    fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            ink: theme.ink,
            subtle: theme.muted,
            surface: theme.surface,
            edge: theme.border_strong,
            edge_hover: if dark {
                paint::hex(0x55555c)
            } else {
                paint::hex(0xa1a1aa)
            },
            fill: theme.primary,
            on_fill: theme.on_primary,
            card_border: theme.border,
            card_border_hover: if dark {
                paint::hex(0x2a2a2e)
            } else {
                paint::hex(0xe6e6e8)
            },
            card_border_on: if dark {
                paint::hex(0x2f2f34)
            } else {
                paint::hex(0xe6e6e8)
            },
            card_wash: if dark {
                paint::hex(0x1f1f22)
            } else {
                paint::hex(0xf7f7f8)
            },
            card_shadow: if dark {
                vec![css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.2))]
            } else {
                vec![css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.04))]
            },
            card_shadow_hover: if dark {
                vec![css_shadow(6., 14., -6., paint::rgba(0, 0, 0, 0.45))]
            } else {
                vec![
                    css_shadow(4., 12., -6., paint::rgba(0, 0, 0, 0.09)),
                    css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.04)),
                ]
            },
            card_shadow_on: if dark {
                vec![css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.2))]
            } else {
                vec![css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.04))]
            },
            box_shadow: css_shadow(1., 1., 0., paint::rgba(0, 0, 0, 0.04)),
            danger: theme.danger,
            focus: theme.focus,
        }
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = CheckboxLook::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let state_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, _| CheckboxController::default());
        let focus_handle = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();

        let (inner_checked, ctrl_hovered, ctrl_active, mark_since, error_since) = state_entity
            .update(cx, |ctrl, _| {
                if !ctrl.initialized {
                    ctrl.inner_checked = self.default_checked;
                    ctrl.initialized = true;
                    ctrl.last_visual_mark = (
                        self.checked.unwrap_or(ctrl.inner_checked),
                        self.indeterminate,
                    );
                    ctrl.last_error = self.error.clone();
                } else {
                    let current = (
                        self.checked.unwrap_or(ctrl.inner_checked),
                        self.indeterminate,
                    );
                    if current != ctrl.last_visual_mark {
                        ctrl.mark_since = Some(Instant::now());
                        ctrl.last_visual_mark = current;
                    }
                    if self.error != ctrl.last_error {
                        if self.error.is_some() {
                            ctrl.error_since = Some(Instant::now());
                        }
                        ctrl.last_error = self.error.clone();
                    }
                }
                (
                    ctrl.inner_checked,
                    ctrl.hovered,
                    ctrl.active,
                    ctrl.mark_since,
                    ctrl.error_since,
                )
            });

        let effective_checked = self.checked.unwrap_or(inner_checked);
        let cb_state = if self.indeterminate {
            CheckboxState::Indeterminate
        } else if effective_checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let is_filled = self.indeterminate || effective_checked;

        let hovered = !self.disabled
            && (ctrl_hovered || self.pin_state.is_some_and(|p| p.hovered || p.active));
        let active = !self.disabled && (ctrl_active || self.pin_state.is_some_and(|p| p.active));
        let focused = !self.disabled
            && ((focus_handle.is_focused(window) && window.last_input_was_keyboard())
                || self.pin_state.is_some_and(|p| p.focused));

        let box_ease = Transition::new(BOX_DURATION).easing(Easing::Ease);
        let filled_t = if frozen || reduce_motion {
            if is_filled { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "fill"),
                if is_filled { 1. } else { 0. },
                box_ease.clone(),
                window,
                cx,
            )
        };
        let hover_t = if frozen || reduce_motion {
            if hovered { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "hover"),
                if hovered { 1. } else { 0. },
                box_ease.clone(),
                window,
                cx,
            )
        };
        let scale_val = if frozen || reduce_motion {
            if active { ACTIVE_SCALE } else { 1. }
        } else {
            transition(
                (self.id.clone(), "scale"),
                if active { ACTIVE_SCALE } else { 1. },
                Transition::new(BOX_DURATION).easing(theme.ease.clone()),
                window,
                cx,
            )
        };
        let card_hover_t = if frozen || reduce_motion {
            if hovered { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "card-hover"),
                if hovered { 1. } else { 0. },
                Transition::new(CARD_DURATION).easing(Easing::Ease),
                window,
                cx,
            )
        };

        let tick_progress = if self.indeterminate || !effective_checked {
            0.
        } else if frozen || reduce_motion {
            1.
        } else if let Some(since) = mark_since {
            let elapsed = since.elapsed();
            let delay = Duration::from_millis(40);
            if elapsed < delay {
                window.request_animation_frame();
                0.
            } else {
                let raw =
                    ((elapsed - delay).as_secs_f32() / TICK_DURATION.as_secs_f32()).clamp(0., 1.);
                if raw < 1. {
                    window.request_animation_frame();
                }
                cubic_ease_out(raw)
            }
        } else {
            1.
        };

        let dash_progress = if !self.indeterminate {
            0.
        } else if frozen || reduce_motion {
            1.
        } else if let Some(since) = mark_since {
            let raw = (since.elapsed().as_secs_f32() / DASH_DURATION.as_secs_f32()).clamp(0., 1.);
            if raw < 1. {
                window.request_animation_frame();
            }
            cubic_ease_out(raw)
        } else {
            1.
        };

        let (err_opacity, err_offset_y) = message_enter(
            error_since.filter(|s| s.elapsed() < MESSAGE_DURATION),
            frozen,
            reduce_motion,
            window,
        );

        let effective_invalid = self.invalid || self.error.is_some();
        let unchecked_border = if effective_invalid && !effective_checked {
            look.danger
        } else {
            mix(look.edge, look.edge_hover, hover_t)
        };
        let box_bg = mix(look.surface, look.fill, filled_t);
        let box_border = mix(unchecked_border, Hsla::transparent_black(), filled_t);
        let box_shadows = if filled_t < 0.99 {
            let mut s = look.box_shadow;
            s.color = s.color.opacity(1. - filled_t);
            vec![s]
        } else {
            Vec::new()
        };

        let on_fill = look.on_fill;
        let focus_color = look.focus;
        let indeterminate = self.indeterminate;

        let control = div()
            .w(BOX_SIZE)
            .h(CONTROL_HEIGHT)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div().size(BOX_SIZE).child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let box_bounds = Bounds::new(
                                point(
                                    bounds.origin.x + (bounds.size.width - BOX_SIZE) * 0.5,
                                    bounds.origin.y + (bounds.size.height - BOX_SIZE) * 0.5,
                                ),
                                size(BOX_SIZE, BOX_SIZE),
                            );
                            let scale = Scale {
                                center: box_bounds.center(),
                                factor: scale_val,
                            };
                            paint::paint_box(
                                box_bounds,
                                BOX_RADIUS,
                                px(1.),
                                Fill::Solid(box_bg),
                                box_border,
                                &box_shadows,
                                scale,
                                false,
                                window,
                            );
                            if indeterminate && dash_progress > 0.01 {
                                paint_dash(
                                    scale.bounds(box_bounds),
                                    on_fill,
                                    dash_progress,
                                    window,
                                );
                            } else if !indeterminate && tick_progress > 0.01 {
                                paint_tick(
                                    scale.bounds(box_bounds),
                                    on_fill,
                                    tick_progress,
                                    window,
                                );
                            }
                            if focused {
                                paint::paint_focus_ring(
                                    box_bounds,
                                    BOX_RADIUS,
                                    focus_color,
                                    scale,
                                    window,
                                );
                            }
                        },
                    )
                    .size_full(),
                ),
            );

        let is_card = self.variant == CheckboxVariant::Card;
        let has_text = self.label.is_some() || self.description.is_some();
        let label_weight = if is_card {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        };

        let text_col = has_text.then(|| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .when_some(self.label.clone(), |d, lbl| {
                    d.child(
                        div()
                            .font_weight(label_weight)
                            .text_color(look.ink)
                            .child(lbl),
                    )
                })
                .when_some(self.description.clone(), |d, desc| {
                    d.child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(17.))
                            .text_color(look.subtle)
                            .child(desc),
                    )
                })
        });

        let is_controlled = self.checked.is_some();
        let on_change = self.on_change;
        let disabled = self.disabled;
        let state_hover = state_entity.clone();
        let state_down = state_entity.clone();
        let state_change = state_entity.clone();

        let mut base_cb = base::Checkbox::new((self.id.clone(), "input"))
            .state(cb_state)
            .disabled(disabled)
            .track_focus(&focus_handle)
            .w_full()
            .flex()
            .items_start()
            .gap(px(10.))
            .min_w_0()
            .when_some(self.accessibility_label, |cb, a11y| {
                cb.accessibility_label(a11y)
            })
            .when(!disabled, |cb| {
                cb.cursor_pointer()
                    .on_hover(move |over, _, cx| {
                        state_hover.update(cx, |s, cx| {
                            if s.hovered != *over {
                                s.hovered = *over;
                                if !*over {
                                    s.active = false;
                                }
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        state_down.update(cx, |s, cx| {
                            if !s.active {
                                s.active = true;
                                cx.notify();
                            }
                        });
                    })
            })
            .when(disabled, |cb| {
                cb.cursor_not_allowed().opacity(DISABLED_OPACITY)
            })
            .on_change(move |next_state, _, window, cx| {
                let next_bool = next_state == CheckboxState::Checked;
                if !is_controlled {
                    state_change.update(cx, |s, cx| {
                        s.inner_checked = next_bool;
                        s.mark_since = Some(Instant::now());
                        cx.notify();
                    });
                }
                if let Some(cb) = &on_change {
                    cb(next_bool, window, cx);
                }
            })
            .child(control)
            .when_some(text_col, |cb, col| cb.child(col));

        if is_card {
            let base_bg = if effective_checked {
                look.card_wash
            } else {
                look.surface
            };
            let rest_border = if effective_checked {
                look.card_border_on
            } else {
                look.card_border
            };
            let card_border = mix(rest_border, look.card_border_hover, card_hover_t);
            let card_shadows = if hovered && !disabled {
                look.card_shadow_hover
            } else if effective_checked {
                look.card_shadow_on
            } else {
                look.card_shadow
            };
            base_cb = base_cb
                .px(px(14.))
                .py(px(12.))
                .rounded(px(12.))
                .bg(base_bg)
                .border_1()
                .border_color(card_border)
                .shadow(card_shadows);
        }

        let error_margin = if is_card { px(2.) } else { px(26.) };

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(px(4.))
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(CONTROL_HEIGHT)
            .text_color(look.ink)
            .when_some(self.width, |d, w| d.w(w))
            .when(!disabled, |d| {
                let state_up = state_entity.clone();
                d.on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    state_up.update(cx, |s, cx| {
                        if s.active {
                            s.active = false;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up_out(
                    MouseButton::Left,
                    move |_: &MouseUpEvent, _, cx| {
                        state_entity.update(cx, |s, cx| {
                            if s.active {
                                s.active = false;
                                cx.notify();
                            }
                        });
                    },
                )
            })
            .child(base_cb)
            .when_some(self.error, |d, err| {
                d.child(
                    div()
                        .ml(error_margin)
                        .min_w_0()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.danger)
                        .opacity(err_opacity)
                        .when(err_offset_y != px(0.), |el| el.mt(err_offset_y))
                        .child(err),
                )
            })
    }
}

fn cubic_ease_out(t: f32) -> f32 {
    let inv = 1. - t.clamp(0., 1.);
    1. - inv * inv * inv
}

fn paint_tick(bounds: Bounds<Pixels>, color: Hsla, progress: f32, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 16.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let l1 = (6.75_f32 - 4.).hypot(11.25 - 8.5);
    let l2 = (12.0_f32 - 6.75).hypot(5. - 11.25);
    let drawn = (l1 + l2) * progress.clamp(0., 1.);
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(4., 8.5));
    if drawn <= l1 {
        let f = drawn / l1;
        b.line_to(p(4. + (6.75 - 4.) * f, 8.5 + (11.25 - 8.5) * f));
    } else {
        b.line_to(p(6.75, 11.25));
        let f = ((drawn - l1) / l2).clamp(0., 1.);
        b.line_to(p(6.75 + (12. - 6.75) * f, 11.25 + (5. - 11.25) * f));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_dash(bounds: Bounds<Pixels>, color: Hsla, progress: f32, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 16.;
    let half = 3.5 * progress.clamp(0., 1.);
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(8. - half, 8.));
    b.line_to(p(8. + half, 8.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

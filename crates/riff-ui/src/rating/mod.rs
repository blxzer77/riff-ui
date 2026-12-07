//! riff-uiux `Rating`: 1..=N star rating (with hover preview, keyboard arrows,
//! clear-on-reclick, and half-filled read-only averages) and `Thumbs` up/down feedback.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::{Easing, Transition, transition};
use gpui_kit::{
    App, Bounds, ContentMask, CursorStyle, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseUpEvent, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled, Window, canvas,
    div, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{self, Scale, mix};
use crate::theme::RiffTheme;
use crate::tooltip::Tooltip;
use style::{
    ACTIVE_SCALE, COLOR_DURATION, DISABLED_OPACITY, HOVER_SCALE, READONLY_THUMB_OFF_OPACITY,
    RatingLook, RatingMetrics, SCALE_DURATION,
};
pub use style::{RatingSize, RatingVariant, ThumbChoice};

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RatingPinState {
    pub hovered_index: Option<usize>,
    pub active_index: Option<usize>,
    pub focused_index: Option<usize>,
}

type StarChangeHandler = Rc<dyn Fn(Option<f32>, &mut Window, &mut App) + 'static>;
type ThumbChangeHandler = Rc<dyn Fn(Option<ThumbChoice>, &mut Window, &mut App) + 'static>;

/// Star or thumbs rating matching `riff-uiux`'s `Rating`.
#[derive(IntoElement)]
pub struct Rating {
    id: ElementId,
    variant: RatingVariant,
    size: RatingSize,
    max: usize,
    value: Option<Option<f32>>,
    default_value: Option<f32>,
    thumb_value: Option<Option<ThumbChoice>>,
    default_thumb_value: Option<ThumbChoice>,
    allow_clear: bool,
    read_only: bool,
    disabled: bool,
    width: Option<Pixels>,
    up_label: SharedString,
    down_label: SharedString,
    accessibility_label: Option<SharedString>,
    on_value_change: Option<StarChangeHandler>,
    on_thumb_change: Option<ThumbChangeHandler>,
    pin_state: Option<RatingPinState>,
    freeze_at: Option<Duration>,
}

impl Rating {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            variant: RatingVariant::Stars,
            size: RatingSize::Md,
            max: 5,
            value: None,
            default_value: None,
            thumb_value: None,
            default_thumb_value: None,
            allow_clear: true,
            read_only: false,
            disabled: false,
            width: None,
            up_label: SharedString::from("Good response"),
            down_label: SharedString::from("Bad response"),
            accessibility_label: None,
            on_value_change: None,
            on_thumb_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn variant(mut self, variant: RatingVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn thumbs(mut self) -> Self {
        self.variant = RatingVariant::Thumbs;
        self
    }

    pub fn size(mut self, size: RatingSize) -> Self {
        self.size = size;
        self
    }

    pub fn max(mut self, max: usize) -> Self {
        self.max = max.clamp(1, 50);
        self
    }

    pub fn value(mut self, value: Option<f32>) -> Self {
        self.value = Some(value);
        self
    }

    pub fn default_value(mut self, value: f32) -> Self {
        self.default_value = Some(value);
        self
    }

    pub fn thumb_value(mut self, value: Option<ThumbChoice>) -> Self {
        self.variant = RatingVariant::Thumbs;
        self.thumb_value = Some(value);
        self
    }

    pub fn default_thumb_value(mut self, value: ThumbChoice) -> Self {
        self.variant = RatingVariant::Thumbs;
        self.default_thumb_value = Some(value);
        self
    }

    pub fn allow_clear(mut self, allow_clear: bool) -> Self {
        self.allow_clear = allow_clear;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn thumb_labels(
        mut self,
        up: impl Into<SharedString>,
        down: impl Into<SharedString>,
    ) -> Self {
        self.up_label = up.into();
        self.down_label = down.into();
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn on_value_change(
        mut self,
        handler: impl Fn(Option<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    pub fn on_thumb_change(
        mut self,
        handler: impl Fn(Option<ThumbChoice>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_thumb_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: RatingPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

#[derive(Default)]
struct RatingController {
    initialized: bool,
    inner_star: Option<f32>,
    inner_thumb: Option<ThumbChoice>,
    hovered_idx: Option<usize>,
    active_idx: Option<usize>,
    burst_up_to: usize,
    burst_at: Option<Instant>,
    focus_handles: Vec<FocusHandle>,
}

fn child_key(parent: &ElementId, prefix: &str, idx: usize) -> (ElementId, SharedString) {
    (
        parent.clone(),
        SharedString::from(format!("{prefix}-{idx}")),
    )
}

impl RenderOnce for Rating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = RatingLook::from_theme(&theme);
        let metrics = RatingMetrics::for_size(self.size, self.read_only);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let state_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, _| RatingController::default());

        let slot_count = match self.variant {
            RatingVariant::Stars => self.max,
            RatingVariant::Thumbs => 2,
        };
        let def_star = self.default_value;
        let def_thumb = self.default_thumb_value;

        let (
            inner_star,
            inner_thumb,
            hovered_idx,
            active_idx,
            burst_up_to,
            burst_at,
            focus_handles,
        ) = state_entity.update(cx, |ctrl, cx| {
            if !ctrl.initialized {
                ctrl.inner_star = def_star;
                ctrl.inner_thumb = def_thumb;
                ctrl.initialized = true;
            }
            while ctrl.focus_handles.len() < slot_count {
                ctrl.focus_handles.push(cx.focus_handle());
            }
            ctrl.focus_handles.truncate(slot_count);
            (
                ctrl.inner_star,
                ctrl.inner_thumb,
                ctrl.hovered_idx,
                ctrl.active_idx,
                ctrl.burst_up_to,
                ctrl.burst_at,
                ctrl.focus_handles.clone(),
            )
        });

        if self.variant == RatingVariant::Thumbs {
            return self.render_thumbs(
                theme,
                look,
                metrics,
                reduce_motion,
                frozen,
                state_entity,
                inner_thumb,
                hovered_idx,
                active_idx,
                focus_handles,
                window,
                cx,
            );
        }

        let is_controlled = self.value.is_some();
        let raw_val = self.value.unwrap_or(inner_star);
        let clamped_f = raw_val
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0., self.max as f32));

        if self.read_only {
            let shown = clamped_f.map(|v| (v * 2.).round() / 2.).unwrap_or(0.);
            let spoken = self.accessibility_label.clone().unwrap_or_else(|| {
                if let Some(v) = clamped_f {
                    SharedString::from(format!("{v} out of {}", self.max))
                } else {
                    SharedString::from("No rating")
                }
            });
            return div()
                .id(self.id)
                .role(Role::Image)
                .aria_label(spoken)
                .flex()
                .flex_wrap()
                .items_center()
                .gap(metrics.star_gap)
                .when_some(self.width, |d, w| d.w(w))
                .children((1..=self.max).map(|i| {
                    let fill_amount = (shown - (i - 1) as f32).clamp(0., 1.);
                    let star_color = look.star;
                    let empty_color = look.empty;
                    div().size(metrics.star_size).flex_none().child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                paint_star(
                                    bounds,
                                    fill_amount,
                                    empty_color,
                                    star_color,
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    window,
                                );
                            },
                        )
                        .size_full(),
                    )
                }))
                .into_any_element();
        }

        let chosen = clamped_f
            .map(|v| v.round().clamp(1., self.max as f32) as usize)
            .filter(|&v| v >= 1);
        let effective_hover = if self.disabled {
            None
        } else {
            hovered_idx.or(self.pin_state.and_then(|p| p.hovered_index))
        };
        let shown = effective_hover.map(|idx| idx + 1).or(chosen).unwrap_or(0);
        let root_a11y = self
            .accessibility_label
            .clone()
            .unwrap_or_else(|| SharedString::from("Rating"));
        let allow_clear = self.allow_clear;
        let disabled = self.disabled;
        let max = self.max;
        let on_change = self.on_value_change;
        let state_leave = state_entity.clone();
        let state_up = state_entity.clone();
        let state_up_out = state_entity.clone();

        div()
            .id(self.id.clone())
            .role(Role::RadioGroup)
            .aria_label(root_a11y)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(metrics.star_gap)
            .when_some(self.width, |d, w| d.w(w))
            .when(disabled, |d| d.opacity(DISABLED_OPACITY))
            .when(!disabled, |d| {
                d.on_hover(move |over, _, cx| {
                    if !*over {
                        state_leave.update(cx, |s, cx| {
                            if s.hovered_idx.is_some() {
                                s.hovered_idx = None;
                                cx.notify();
                            }
                        });
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    state_up.update(cx, |s, cx| {
                        if s.active_idx.is_some() {
                            s.active_idx = None;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up_out(
                    MouseButton::Left,
                    move |_: &MouseUpEvent, _, cx| {
                        state_up_out.update(cx, |s, cx| {
                            if s.active_idx.is_some() {
                                s.active_idx = None;
                                cx.notify();
                            }
                        });
                    },
                )
            })
            .children((0..max).map(|idx| {
                let star_num = idx + 1;
                let filled = star_num <= shown;
                let fh = focus_handles[idx].clone();
                let is_hovered = !disabled && effective_hover == Some(idx);
                let is_active = !disabled
                    && (active_idx == Some(idx)
                        || self.pin_state.is_some_and(|p| p.active_index == Some(idx)));
                let is_focused = !disabled
                    && ((fh.is_focused(window) && window.last_input_was_keyboard())
                        || self.pin_state.is_some_and(|p| p.focused_index == Some(idx)));

                let hover_t = if frozen || reduce_motion {
                    if is_hovered { 1. } else { 0. }
                } else {
                    transition(
                        child_key(&self.id, "star-hover", idx),
                        if is_hovered { 1. } else { 0. },
                        Transition::new(COLOR_DURATION).easing(Easing::Ease),
                        window,
                        cx,
                    )
                };
                let pop_scale = if !frozen
                    && !reduce_motion
                    && star_num <= burst_up_to
                    && chosen.is_some_and(|c| star_num <= c)
                    && let Some(since) = burst_at
                {
                    let delay = Duration::from_millis((idx as u64) * 40);
                    let elapsed = since.elapsed();
                    let dur = Duration::from_millis(420);
                    if elapsed < delay {
                        window.request_animation_frame();
                        1.0
                    } else if elapsed < delay + dur {
                        window.request_animation_frame();
                        let t = (elapsed - delay).as_secs_f32() / dur.as_secs_f32();
                        if t < 0.55 {
                            0.6 + (1.22 - 0.6) * (t / 0.55)
                        } else {
                            1.22 + (1.0 - 1.22) * ((t - 0.55) / 0.45)
                        }
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                let target_scale = if is_active {
                    ACTIVE_SCALE
                } else if is_hovered {
                    HOVER_SCALE
                } else {
                    1.0
                };
                let interact_scale = if frozen || reduce_motion {
                    target_scale
                } else {
                    transition(
                        child_key(&self.id, "star-scale", idx),
                        target_scale,
                        Transition::new(SCALE_DURATION).easing(theme.ease.clone()),
                        window,
                        cx,
                    )
                };

                let empty_col = mix(look.empty, look.empty_hover, hover_t);
                let star_col = look.star;
                let focus_col = look.focus;
                let fill_amt = if filled { 1.0 } else { 0.0 };
                let glyph_scale = interact_scale * pop_scale;

                let is_tab_stop = star_num == chosen.unwrap_or(1);
                let state_hover = state_entity.clone();
                let state_down = state_entity.clone();
                let state_click = state_entity.clone();
                let state_key = state_entity.clone();
                let cb_click = on_change.clone();
                let cb_key = on_change.clone();
                let handles_c = focus_handles.clone();

                div()
                    .id(child_key(&self.id, "star", idx))
                    .role(Role::RadioButton)
                    .aria_toggled(if chosen == Some(star_num) {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                    .aria_label(SharedString::from(format!("{star_num} out of {max}")))
                    .relative()
                    .flex_none()
                    .p(metrics.star_pad)
                    .rounded(px(8.))
                    .when(!disabled, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .track_focus(&fh.tab_index(0).tab_stop(is_tab_stop))
                            .on_hover(move |over, _, cx| {
                                state_hover.update(cx, |s, cx| {
                                    if *over {
                                        if s.hovered_idx != Some(idx) {
                                            s.hovered_idx = Some(idx);
                                            cx.notify();
                                        }
                                    } else if s.hovered_idx == Some(idx) {
                                        s.hovered_idx = None;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                state_down.update(cx, |s, cx| {
                                    if s.active_idx != Some(idx) {
                                        s.active_idx = Some(idx);
                                        cx.notify();
                                    }
                                });
                            })
                            .on_click(move |_, window, cx| {
                                let next = if chosen == Some(star_num) && allow_clear {
                                    None
                                } else {
                                    Some(star_num as f32)
                                };
                                if !is_controlled {
                                    state_click.update(cx, |s, cx| {
                                        s.inner_star = next;
                                        if let Some(n) = next {
                                            s.burst_up_to = n as usize;
                                            s.burst_at = Some(Instant::now());
                                        }
                                        cx.notify();
                                    });
                                } else if let Some(n) = next {
                                    state_click.update(cx, |s, cx| {
                                        s.burst_up_to = n as usize;
                                        s.burst_at = Some(Instant::now());
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &cb_click {
                                    cb(next, window, cx);
                                }
                            })
                            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                                let now = chosen.unwrap_or(0);
                                if matches!(ev.keystroke.key.as_str(), "backspace" | "delete")
                                    && allow_clear
                                {
                                    cx.stop_propagation();
                                    if !is_controlled {
                                        state_key.update(cx, |s, cx| {
                                            s.inner_star = None;
                                            cx.notify();
                                        });
                                    }
                                    if let Some(cb) = &cb_key {
                                        cb(None, window, cx);
                                    }
                                    return;
                                }
                                let next_num = match ev.keystroke.key.as_str() {
                                    "home" => Some(1),
                                    "end" => Some(max),
                                    "right" | "up" => Some((now + 1).clamp(1, max)),
                                    "left" | "down" => Some(now.saturating_sub(1).clamp(1, max)),
                                    _ => None,
                                };
                                if let Some(n) = next_num {
                                    cx.stop_propagation();
                                    handles_c[n - 1].focus(window, cx);
                                    state_key.update(cx, |s, cx| {
                                        s.hovered_idx = None;
                                        if !is_controlled {
                                            s.inner_star = Some(n as f32);
                                        }
                                        s.burst_up_to = n;
                                        s.burst_at = Some(Instant::now());
                                        cx.notify();
                                    });
                                    if let Some(cb) = &cb_key {
                                        cb(Some(n as f32), window, cx);
                                    }
                                }
                            })
                    })
                    .when(disabled, |d| d.cursor(CursorStyle::Arrow))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                if is_focused {
                                    paint::paint_focus_ring(
                                        bounds,
                                        px(8.),
                                        focus_col,
                                        Scale {
                                            center: bounds.center(),
                                            factor: 1.,
                                        },
                                        window,
                                    );
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div().size(metrics.star_size).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_star(
                                        bounds,
                                        fill_amt,
                                        empty_col,
                                        star_col,
                                        Scale {
                                            center: bounds.center(),
                                            factor: glyph_scale,
                                        },
                                        window,
                                    );
                                },
                            )
                            .size_full(),
                        ),
                    )
            }))
            .into_any_element()
    }
}

impl Rating {
    #[allow(clippy::too_many_arguments)]
    fn render_thumbs(
        self,
        _theme: RiffTheme,
        look: RatingLook,
        metrics: RatingMetrics,
        reduce_motion: bool,
        frozen: bool,
        state_entity: gpui_kit::Entity<RatingController>,
        inner_thumb: Option<ThumbChoice>,
        hovered_idx: Option<usize>,
        active_idx: Option<usize>,
        focus_handles: Vec<FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui_kit::AnyElement {
        let is_controlled = self.thumb_value.is_some();
        let chosen = self.thumb_value.unwrap_or(inner_thumb);
        let disabled = self.disabled;
        let read_only = self.read_only;
        let allow_clear = self.allow_clear;
        let on_change = self.on_thumb_change;
        let labels = [self.up_label, self.down_label];
        let choices = [ThumbChoice::Up, ThumbChoice::Down];

        if read_only {
            let spoken = self.accessibility_label.unwrap_or_else(|| match chosen {
                Some(ThumbChoice::Up) => SharedString::from(format!("Rated: {}", labels[0])),
                Some(ThumbChoice::Down) => SharedString::from(format!("Rated: {}", labels[1])),
                None => SharedString::from("Not rated"),
            });
            return div()
                .id(self.id)
                .role(Role::Image)
                .aria_label(spoken)
                .flex()
                .items_center()
                .gap(px(2.))
                .when_some(self.width, |d, w| d.w(w))
                .children((0..2).map(|idx| {
                    let on = chosen == Some(choices[idx]);
                    let color = if on { look.ink } else { look.icon };
                    div()
                        .size(metrics.thumb_icon)
                        .when(!on, |d| d.opacity(READONLY_THUMB_OFF_OPACITY))
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_thumb(bounds, idx == 1, on, color, window);
                                },
                            )
                            .size_full(),
                        )
                }))
                .into_any_element();
        }

        let root_a11y = self
            .accessibility_label
            .unwrap_or_else(|| SharedString::from("Rate this response"));
        let state_up = state_entity.clone();

        div()
            .id(self.id.clone())
            .role(Role::RadioGroup)
            .aria_label(root_a11y)
            .flex()
            .items_center()
            .gap(px(2.))
            .when_some(self.width, |d, w| d.w(w))
            .when(disabled, |d| d.opacity(DISABLED_OPACITY))
            .when(!disabled, |d| {
                d.on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    state_up.update(cx, |s, cx| {
                        if s.active_idx.is_some() {
                            s.active_idx = None;
                            cx.notify();
                        }
                    });
                })
            })
            .children((0..2).map(|idx| {
                let choice = choices[idx];
                let on = chosen == Some(choice);
                let fh = focus_handles[idx].clone();
                let is_hovered = !disabled
                    && (hovered_idx == Some(idx)
                        || self.pin_state.is_some_and(|p| p.hovered_index == Some(idx)));
                let is_focused = !disabled
                    && ((fh.is_focused(window) && window.last_input_was_keyboard())
                        || self.pin_state.is_some_and(|p| p.focused_index == Some(idx)));
                let _ = active_idx;

                let hover_t = if frozen || reduce_motion {
                    if is_hovered { 1. } else { 0. }
                } else {
                    transition(
                        child_key(&self.id, "thumb-hover", idx),
                        if is_hovered { 1. } else { 0. },
                        Transition::new(COLOR_DURATION).easing(Easing::Ease),
                        window,
                        cx,
                    )
                };

                let bg = if on {
                    look.wash_on
                } else if hover_t > 0.01 {
                    look.wash.opacity(hover_t)
                } else {
                    Hsla::transparent_black()
                };
                let fg = if on {
                    look.ink
                } else {
                    mix(look.icon, look.ink, hover_t)
                };
                let focus_col = look.focus;
                let state_hover = state_entity.clone();
                let state_click = state_entity.clone();
                let state_key = state_entity.clone();
                let cb_click = on_change.clone();
                let handles_c = focus_handles.clone();
                let is_tab_stop = chosen.map_or(idx == 0, |c| c == choice);

                let btn = div()
                    .id(child_key(&self.id, "thumb", idx))
                    .role(Role::RadioButton)
                    .aria_toggled(if on {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                    .aria_label(labels[idx].clone())
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(metrics.thumb_btn)
                    .rounded(px(9.))
                    .bg(bg)
                    .when(!disabled, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .track_focus(&fh.tab_index(0).tab_stop(is_tab_stop))
                            .on_hover(move |over, _, cx| {
                                state_hover.update(cx, |s, cx| {
                                    if *over {
                                        if s.hovered_idx != Some(idx) {
                                            s.hovered_idx = Some(idx);
                                            cx.notify();
                                        }
                                    } else if s.hovered_idx == Some(idx) {
                                        s.hovered_idx = None;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_click(move |_, window, cx| {
                                let next = if on && allow_clear {
                                    None
                                } else {
                                    Some(choice)
                                };
                                if !is_controlled {
                                    state_click.update(cx, |s, cx| {
                                        s.inner_thumb = next;
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &cb_click {
                                    cb(next, window, cx);
                                }
                            })
                            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                                match ev.keystroke.key.as_str() {
                                    "left" | "right" | "up" | "down" => {
                                        cx.stop_propagation();
                                        let other = 1 - idx;
                                        handles_c[other].focus(window, cx);
                                    }
                                    "backspace" | "delete" if allow_clear => {
                                        cx.stop_propagation();
                                        if !is_controlled {
                                            state_key.update(cx, |s, cx| {
                                                s.inner_thumb = None;
                                                cx.notify();
                                            });
                                        }
                                    }
                                    _ => {}
                                }
                            })
                    })
                    .when(disabled, |d| d.cursor(CursorStyle::Arrow))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                if is_focused {
                                    paint::paint_focus_ring(
                                        bounds,
                                        px(9.),
                                        focus_col,
                                        Scale {
                                            center: bounds.center(),
                                            factor: 1.,
                                        },
                                        window,
                                    );
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div().size(metrics.thumb_icon).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_thumb(bounds, idx == 1, on, fg, window);
                                },
                            )
                            .size_full(),
                        ),
                    )
                    .into_any_element();

                if !disabled {
                    Tooltip::new(child_key(&self.id, "thumb-tip", idx))
                        .content(labels[idx].clone())
                        .prepare(window, cx)
                        .wrap_element(btn)
                        .into_any_element()
                } else {
                    btn
                }
            }))
            .into_any_element()
    }
}

fn paint_star(
    bounds: Bounds<Pixels>,
    fill_fraction: f32,
    empty_color: Hsla,
    fill_color: Hsla,
    scale: Scale,
    window: &mut Window,
) {
    let b = scale.bounds(bounds);
    let s = b.size.width.as_f32() / 24.;
    let pt = |vx: f32, vy: f32| point(b.origin.x + px(vx * s), b.origin.y + px(vy * s));
    draw_star_once(&pt, s, empty_color, window);

    let frac = fill_fraction.clamp(0., 1.);
    if frac > 0. {
        if frac >= 0.999 {
            draw_star_once(&pt, s, fill_color, window);
        } else {
            let clip = Bounds::new(b.origin, gpui_kit::size(b.size.width * frac, b.size.height));
            window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                draw_star_once(&pt, s, fill_color, window);
            });
        }
    }
}

fn draw_star_once(
    p: &impl Fn(f32, f32) -> Point<Pixels>,
    s: f32,
    color: Hsla,
    window: &mut Window,
) {
    let add_star = |b: &mut PathBuilder| {
        b.move_to(p(13.7276, 3.44418));
        b.line_to(p(15.4874, 6.99288));
        b.cubic_bezier_to(p(16.9073, 8.05143), p(15.7274, 7.48687), p(16.3673, 7.9607));
        b.line_to(p(20.0969, 8.58575));
        b.cubic_bezier_to(
            p(21.1468, 11.8925),
            p(22.1367, 8.92853),
            p(22.6167, 10.4206),
        );
        b.line_to(p(18.6671, 14.3927));
        b.cubic_bezier_to(
            p(18.1471, 16.2175),
            p(18.2471, 14.8161),
            p(18.0172, 15.6327),
        );
        b.line_to(p(18.8571, 19.3125));
        b.cubic_bezier_to(p(15.9774, 21.4296), p(19.417, 21.7623), p(18.1271, 22.71));
        b.line_to(p(12.9877, 19.6452));
        b.cubic_bezier_to(
            p(11.0079, 19.6452),
            p(12.4478, 19.3226),
            p(11.5579, 19.3226),
        );
        b.line_to(p(8.01827, 21.4296));
        b.cubic_bezier_to(p(5.13859, 19.3125), p(5.8785, 22.71), p(4.57865, 21.7522));
        b.line_to(p(5.84851, 16.2175));
        b.cubic_bezier_to(
            p(5.32856, 14.3927),
            p(5.97849, 15.6327),
            p(5.74852, 14.8161),
        );
        b.line_to(p(2.84884, 11.8925));
        b.cubic_bezier_to(p(3.89872, 8.58575), p(1.389, 10.4206), p(1.85895, 8.92853));
        b.line_to(p(7.08837, 8.05143));
        b.cubic_bezier_to(p(8.49821, 6.99288), p(7.61831, 7.9607), p(8.25824, 7.48687));
        b.line_to(p(10.258, 3.44418));
        b.cubic_bezier_to(
            p(13.7276, 3.44418),
            p(11.2179, 1.51861),
            p(12.7777, 1.51861),
        );
    };

    let mut fill = PathBuilder::fill();
    add_star(&mut fill);
    if let Ok(path) = fill.build() {
        window.paint_path(path, color);
    }
    let mut stroke = PathBuilder::stroke(px(1.5 * s));
    add_star(&mut stroke);
    if let Ok(path) = stroke.build() {
        window.paint_path(path, color);
    }
}

fn paint_thumb(bounds: Bounds<Pixels>, down: bool, solid: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| {
        let y = if down { 24. - vy } else { vy };
        point(bounds.origin.x + px(vx * s), bounds.origin.y + px(y * s))
    };

    // Cuff (left rounded rect) + hand silhouette mirrored vertically when `down`.
    let build_cuff = |b: &mut PathBuilder| {
        b.move_to(p(2., 12.5));
        b.cubic_bezier_to(p(4., 10.5), p(2., 11.395), p(2.895, 10.5));
        b.cubic_bezier_to(p(7., 13.5), p(5.657, 10.5), p(7., 11.843));
        b.line_to(p(7., 17.5));
        b.cubic_bezier_to(p(4., 20.5), p(7., 19.157), p(5.657, 20.5));
        b.cubic_bezier_to(p(2., 18.5), p(2.895, 20.5), p(2., 19.605));
        b.line_to(p(2., 12.5));
    };

    let build_hand = |b: &mut PathBuilder| {
        b.move_to(p(15.48, 7.81));
        b.line_to(p(15.21, 8.67));
        b.cubic_bezier_to(p(14.97, 10.0), p(14.99, 9.37), p(14.89, 9.72));
        b.cubic_bezier_to(p(15.39, 10.55), p(15.04, 10.23), p(15.19, 10.42));
        b.cubic_bezier_to(p(16.78, 10.71), p(15.64, 10.71), p(16.02, 10.71));
        b.line_to(p(17.18, 10.71));
        b.cubic_bezier_to(p(21.65, 11.47), p(19.75, 10.71), p(21.04, 10.71));
        b.cubic_bezier_to(p(21.83, 11.74), p(21.71, 11.55), p(21.78, 11.65));
        b.cubic_bezier_to(p(20.70, 16.02), p(22.30, 12.59), p(21.77, 13.74));
        b.cubic_bezier_to(p(18.34, 19.79), p(19.73, 18.12), p(19.24, 19.17));
        b.cubic_bezier_to(p(18.07, 19.95), p(18.25, 19.84), p(18.16, 19.90));
        b.cubic_bezier_to(p(13.58, 20.5), p(17.12, 20.5), p(15.94, 20.5));
        b.line_to(p(13.06, 20.5));
        b.cubic_bezier_to(p(7.89, 19.64), p(10.21, 20.5), p(8.78, 20.5));
        b.cubic_bezier_to(p(7., 14.62), p(7., 18.78), p(7., 17.39));
        b.line_to(p(7., 13.65));
        b.cubic_bezier_to(p(7.26, 10.80), p(7., 12.19), p(7., 11.47));
        b.cubic_bezier_to(p(9.00, 8.49), p(7.52, 10.13), p(8.01, 9.59));
        b.line_to(p(13.09, 3.96));
        b.cubic_bezier_to(p(13.29, 3.75), p(13.19, 3.85), p(13.25, 3.79));
        b.cubic_bezier_to(p(14.73, 3.84), p(13.71, 3.38), p(14.37, 3.42));
        b.cubic_bezier_to(p(14.90, 4.08), p(14.77, 3.89), p(14.82, 3.95));
        b.cubic_bezier_to(p(15.17, 4.47), p(15.04, 4.27), p(15.11, 4.37));
        b.cubic_bezier_to(p(15.61, 7.36), p(15.69, 5.34), p(15.85, 6.37));
        b.cubic_bezier_to(p(15.48, 7.81), p(15.58, 7.47), p(15.55, 7.58));
    };

    if solid {
        let mut cf = PathBuilder::fill();
        build_cuff(&mut cf);
        if let Ok(path) = cf.build() {
            window.paint_path(path, color);
        }
        let mut hf = PathBuilder::fill();
        build_hand(&mut hf);
        if let Ok(path) = hf.build() {
            window.paint_path(path, color);
        }
    }
    let mut cs = PathBuilder::stroke(px(1.5 * s));
    build_cuff(&mut cs);
    if let Ok(path) = cs.build() {
        window.paint_path(path, color);
    }
    let mut hs = PathBuilder::stroke(px(1.5 * s));
    build_hand(&mut hs);
    if let Ok(path) = hs.build() {
        window.paint_path(path, color);
    }
}

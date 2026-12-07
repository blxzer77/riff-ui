//! riff-uiux `SegmentedControl`: `Tray` and `Underline` segmented selector with
//! gliding directional stretch indicator, pointer drag selection, count/badge chips,
//! width-stable medium/semibold crossfade, and keyboard roving navigation.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Easing, Transition, transition};
use gpui_kit::{
    App, Bounds, Corners, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled, Window, canvas, div, point, prelude::FluentBuilder as _, px, quad, size, svg,
};

use crate::paint::{self, Fill, Scale, mix};
use crate::theme::RiffTheme;
use style::{
    COLOR_DURATION, DISABLED_OPACITY, LEAD_DURATION, OPTION_DISABLED_OPACITY, PRESS_DURATION,
    PRESSED_SCALE, SegLook, SegMetrics, TRAIL_DURATION,
};
pub use style::{SegmentedControlKind, SegmentedControlSize, SegmentedControlVariant};

/// An icon path for [`SegmentOption`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SegmentIcon(pub(crate) SharedString);

impl<T: gpui_kit::assets::IconNamed> From<T> for SegmentIcon {
    fn from(icon: T) -> Self {
        Self(icon.path())
    }
}

impl SegmentIcon {
    pub fn path(path: impl Into<SharedString>) -> Self {
        Self(path.into())
    }
}

/// One option in [`SegmentedControl`].
#[derive(Clone, Debug)]
pub struct SegmentOption {
    pub value: SharedString,
    pub label: Option<SharedString>,
    pub icon: Option<SegmentIcon>,
    pub count: Option<SharedString>,
    pub badge: Option<SharedString>,
    pub disabled: bool,
    pub accessibility_label: Option<SharedString>,
}

impl SegmentOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let lbl = label.into();
        Self {
            value: value.into(),
            label: (!lbl.is_empty()).then_some(lbl),
            icon: None,
            count: None,
            badge: None,
            disabled: false,
            accessibility_label: None,
        }
    }

    pub fn icon_only(value: impl Into<SharedString>, icon: impl Into<SegmentIcon>) -> Self {
        Self {
            value: value.into(),
            label: None,
            icon: Some(icon.into()),
            count: None,
            badge: None,
            disabled: false,
            accessibility_label: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<SegmentIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        let c = count.into();
        self.count = (!c.is_empty()).then_some(c);
        self
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        let b = badge.into();
        self.badge = (!b.is_empty()).then_some(b);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SegmentedControlPinState {
    pub hovered_index: Option<usize>,
    pub active: bool,
    pub focused_index: Option<usize>,
}

type ChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Segmented control matching `riff-uiux`'s `SegmentedControl`.
#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    options: Vec<SegmentOption>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    size: SegmentedControlSize,
    variant: SegmentedControlVariant,
    full_width: bool,
    kind: SegmentedControlKind,
    disabled: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    pin_state: Option<SegmentedControlPinState>,
    freeze_at: Option<Duration>,
}

impl SegmentedControl {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            options: Vec::new(),
            value: None,
            default_value: None,
            size: SegmentedControlSize::Md,
            variant: SegmentedControlVariant::Tray,
            full_width: false,
            kind: SegmentedControlKind::Radio,
            disabled: false,
            width: None,
            accessibility_label: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn options(mut self, options: impl IntoIterator<Item = SegmentOption>) -> Self {
        let mut seen = HashSet::new();
        self.options = options
            .into_iter()
            .filter(|o| seen.insert(o.value.clone()))
            .collect();
        self
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn default_value(mut self, default_value: impl Into<SharedString>) -> Self {
        self.default_value = Some(default_value.into());
        self
    }

    pub fn size(mut self, size: SegmentedControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: SegmentedControlVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn underline(mut self) -> Self {
        self.variant = SegmentedControlVariant::Underline;
        self
    }

    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    pub fn kind(mut self, kind: SegmentedControlKind) -> Self {
        self.kind = kind;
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

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: SegmentedControlPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

#[derive(Default)]
struct SegController {
    initialized: bool,
    inner_value: Option<SharedString>,
    last_active_idx: Option<usize>,
    dir: i8,
    pressed: bool,
    dragging: bool,
    hovered_idx: Option<usize>,
    focus_handles: Vec<FocusHandle>,
    track_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    opt_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
}

fn child_key(parent: &ElementId, prefix: &str, idx: usize) -> (ElementId, SharedString) {
    (
        parent.clone(),
        SharedString::from(format!("{prefix}-{idx}")),
    )
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.options.is_empty() {
            return div().id(self.id).into_any_element();
        }

        let theme = RiffTheme::global(cx).clone();
        let look = SegLook::from_theme(&theme);
        let metrics =
            SegMetrics::for_size(self.size, theme.radius.as_f32(), theme.radius_sm.as_f32());
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let state_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, _| SegController::default());

        let opt_count = self.options.len();
        let default_target = self.default_value.clone().or_else(|| {
            self.options
                .iter()
                .find(|o| !o.disabled)
                .map(|o| o.value.clone())
        });

        let (inner_value, pressed, hovered_idx, dir, focus_handles, track_bounds, opt_bounds) =
            state_entity.update(cx, |ctrl, cx| {
                if !ctrl.initialized {
                    ctrl.inner_value = default_target.clone();
                    ctrl.initialized = true;
                }
                while ctrl.focus_handles.len() < opt_count {
                    ctrl.focus_handles.push(cx.focus_handle());
                }
                ctrl.focus_handles.truncate(opt_count);
                ctrl.opt_bounds.borrow_mut().resize(opt_count, None);
                (
                    ctrl.inner_value.clone(),
                    ctrl.pressed,
                    ctrl.hovered_idx,
                    ctrl.dir,
                    ctrl.focus_handles.clone(),
                    ctrl.track_bounds.clone(),
                    ctrl.opt_bounds.clone(),
                )
            });

        let current_value = self.value.clone().or(inner_value);
        let active_idx = current_value
            .as_ref()
            .and_then(|v| self.options.iter().position(|o| &o.value == v));

        state_entity.update(cx, |ctrl, _| {
            if let (Some(prev), Some(next)) = (ctrl.last_active_idx, active_idx)
                && prev != next
            {
                ctrl.dir = if next > prev { 1 } else { -1 };
            }
            ctrl.last_active_idx = active_idx;
        });

        let is_underline = self.variant == SegmentedControlVariant::Underline;
        let opt_pad_x = if is_underline {
            if self.full_width { px(10.) } else { px(2.) }
        } else {
            metrics.pad_x
        };
        let opt_height = if is_underline {
            metrics.opt_h + px(6.)
        } else {
            metrics.opt_h
        };
        let opt_radius = if is_underline {
            px(6.)
        } else {
            (metrics.outer_radius - metrics.pad).max(px(0.))
        };
        let pill_active = !self.disabled && (pressed || self.pin_state.is_some_and(|p| p.active));
        let pill_scale_val = if frozen || reduce_motion || is_underline {
            if pill_active && !is_underline {
                PRESSED_SCALE
            } else {
                1.
            }
        } else {
            transition(
                (self.id.clone(), "pill-scale"),
                if pill_active { PRESSED_SCALE } else { 1. },
                Transition::new(PRESS_DURATION).easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let (target_left, target_right, has_pill) = match (active_idx, track_bounds.get()) {
            (Some(idx), Some(tb)) => {
                if let Some(ob) = opt_bounds.borrow().get(idx).and_then(|x| *x) {
                    (
                        (ob.left() - tb.left()).as_f32(),
                        (ob.right() - tb.left()).as_f32(),
                        true,
                    )
                } else {
                    (0., 0., false)
                }
            }
            _ => (0., 0., false),
        };

        let (left_dur, right_dur) = if dir > 0 {
            (TRAIL_DURATION, LEAD_DURATION)
        } else if dir < 0 {
            (LEAD_DURATION, TRAIL_DURATION)
        } else {
            (Duration::from_millis(380), Duration::from_millis(380))
        };
        let (pill_left, pill_right) = if !has_pill || frozen || reduce_motion {
            (target_left, target_right)
        } else {
            let l = transition(
                (self.id.clone(), "pill-left"),
                target_left,
                Transition::new(left_dur).easing(theme.ease.clone()),
                window,
                cx,
            );
            let r = transition(
                (self.id.clone(), "pill-right"),
                target_right,
                Transition::new(right_dur).easing(theme.ease.clone()),
                window,
                cx,
            );
            (l, r)
        };

        let look_pill = look.clone();
        let track_pre = track_bounds.clone();
        let track_paint = track_bounds.clone();
        let opt_bounds_paint = opt_bounds.clone();
        let pill_layer = canvas(
            move |bounds, _, _| {
                track_pre.set(Some(bounds));
            },
            move |bounds, _, window, _| {
                let (draw_left, draw_right) = if has_pill && !frozen && !reduce_motion {
                    (pill_left, pill_right)
                } else if let (Some(idx), Some(tb)) = (active_idx, track_paint.get()) {
                    if let Some(ob) = opt_bounds_paint.borrow().get(idx).and_then(|x| *x) {
                        (
                            (ob.left() - tb.left()).as_f32(),
                            (ob.right() - tb.left()).as_f32(),
                        )
                    } else {
                        return;
                    }
                } else {
                    return;
                };
                if draw_right <= draw_left {
                    return;
                }
                if is_underline {
                    let bar = Bounds::new(
                        point(
                            bounds.origin.x + px(draw_left),
                            bounds.origin.y + bounds.size.height - px(2.),
                        ),
                        size(px(draw_right - draw_left), px(2.)),
                    );
                    window.paint_quad(quad(
                        bar,
                        Corners {
                            top_left: px(2.),
                            top_right: px(2.),
                            bottom_left: px(0.),
                            bottom_right: px(0.),
                        },
                        look_pill.ink,
                        gpui_kit::Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        gpui_kit::BorderStyle::Solid,
                    ));
                } else {
                    let pill_bounds = Bounds::new(
                        point(bounds.origin.x + px(draw_left), bounds.origin.y),
                        size(px(draw_right - draw_left), bounds.size.height),
                    );
                    let scale = Scale {
                        center: pill_bounds.center(),
                        factor: pill_scale_val,
                    };
                    paint::paint_box(
                        pill_bounds,
                        opt_radius,
                        px(0.),
                        Fill::Solid(look_pill.pill),
                        Hsla::transparent_black(),
                        &look_pill.pill_shadows,
                        scale,
                        false,
                        window,
                    );
                }
            },
        )
        .absolute()
        .inset_0();

        let is_controlled = self.value.is_some();
        let root_disabled = self.disabled;
        let on_change = self.on_change;
        let option_meta: Vec<(SharedString, bool)> = self
            .options
            .iter()
            .map(|o| (o.value.clone(), o.disabled))
            .collect();
        let enabled_indices: Vec<usize> = option_meta
            .iter()
            .enumerate()
            .filter_map(|(i, (_, dis))| (!dis).then_some(i))
            .collect();

        let option_elements = self.options.into_iter().enumerate().map(|(idx, opt)| {
            let is_active = active_idx == Some(idx);
            let is_disabled = root_disabled || opt.disabled;
            let fh = focus_handles[idx].clone();
            let opt_hovered = !is_disabled
                && (hovered_idx == Some(idx)
                    || self.pin_state.is_some_and(|p| p.hovered_index == Some(idx)));
            let opt_focused = !is_disabled
                && ((fh.is_focused(window) && window.last_input_was_keyboard())
                    || self.pin_state.is_some_and(|p| p.focused_index == Some(idx)));

            let hover_t = if frozen || reduce_motion {
                if opt_hovered { 1. } else { 0. }
            } else {
                transition(
                    child_key(&self.id, "opt-hover", idx),
                    if opt_hovered { 1. } else { 0. },
                    Transition::new(COLOR_DURATION).easing(Easing::Ease),
                    window,
                    cx,
                )
            };
            let active_t = if frozen || reduce_motion {
                if is_active { 1. } else { 0. }
            } else {
                transition(
                    child_key(&self.id, "opt-active", idx),
                    if is_active { 1. } else { 0. },
                    Transition::new(COLOR_DURATION).easing(Easing::Ease),
                    window,
                    cx,
                )
            };

            let idle_color = mix(look.soft, look.text, hover_t);
            let fg_color = mix(idle_color, look.ink, active_t);

            let role = match self.kind {
                SegmentedControlKind::Radio => Role::RadioButton,
                SegmentedControlKind::Tabs => Role::Tab,
            };

            let bounds_pre = opt_bounds.clone();
            let focus_color = look.focus;
            let paint_overlay = canvas(
                move |bounds, _, _| {
                    if let Ok(mut list) = bounds_pre.try_borrow_mut()
                        && idx < list.len()
                    {
                        list[idx] = Some(bounds);
                    }
                },
                move |bounds, _, window, _| {
                    if opt_focused {
                        let ring = bounds.dilate(px(-2.));
                        window.paint_quad(quad(
                            ring,
                            Corners::all((opt_radius - px(2.)).max(px(0.))),
                            Hsla::transparent_black(),
                            gpui_kit::Edges::all(px(2.)),
                            focus_color,
                            gpui_kit::BorderStyle::Solid,
                        ));
                    }
                },
            )
            .absolute()
            .inset_0();

            let label_el = opt.label.clone().map(|lbl| {
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .opacity(0.)
                            .whitespace_nowrap()
                            .child(lbl.clone()),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_weight(if is_active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .whitespace_nowrap()
                            .child(lbl),
                    )
            });

            let state_click = state_entity.clone();
            let state_hover = state_entity.clone();
            let state_down = state_entity.clone();
            let state_key = state_entity.clone();
            let val = opt.value.clone();
            let val_down = opt.value.clone();
            let cb_click = on_change.clone();
            let cb_down = on_change.clone();
            let cb_key = on_change.clone();
            let enabled_clone = enabled_indices.clone();
            let handles_clone = focus_handles.clone();
            let meta_key = option_meta.clone();

            div()
                .id(child_key(&self.id, "opt", idx))
                .role(role)
                .aria_toggled(if is_active {
                    gpui_kit::accesskit::Toggled::True
                } else {
                    gpui_kit::accesskit::Toggled::False
                })
                .when_some(opt.accessibility_label, |d, a11y| d.aria_label(a11y))
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .when(self.full_width, |d| d.flex_1().min_w_0())
                .when(!self.full_width, |d| d.flex_none())
                .h(opt_height)
                .px(opt_pad_x)
                .rounded(opt_radius)
                .text_color(fg_color)
                .when(opt.disabled && !root_disabled, |d| {
                    d.opacity(OPTION_DISABLED_OPACITY)
                })
                .when(!is_disabled, |d| {
                    let is_tab_stop = is_active
                        || (active_idx.is_none() && enabled_indices.first() == Some(&idx));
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
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            let changed = state_down.update(cx, |s, cx| {
                                s.pressed = true;
                                s.dragging = true;
                                let changed = s.last_active_idx != Some(idx);
                                if !is_controlled {
                                    s.inner_value = Some(val_down.clone());
                                }
                                cx.notify();
                                changed
                            });
                            if changed && let Some(cb) = &cb_down {
                                cb(&val_down, window, cx);
                            }
                        })
                        .on_click(move |_, window, cx| {
                            let changed = state_click.update(cx, |s, cx| {
                                let changed =
                                    !is_controlled && s.inner_value.as_ref() != Some(&val);
                                if !is_controlled {
                                    s.inner_value = Some(val.clone());
                                }
                                cx.notify();
                                changed
                            });
                            if changed && let Some(cb) = &cb_click {
                                cb(&val, window, cx);
                            }
                        })
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            let Some(pos) = enabled_clone.iter().position(|&i| i == idx) else {
                                return;
                            };
                            let target_pos = match ev.keystroke.key.as_str() {
                                "right" | "down" => Some((pos + 1) % enabled_clone.len()),
                                "left" | "up" => {
                                    Some((pos + enabled_clone.len() - 1) % enabled_clone.len())
                                }
                                "home" => Some(0),
                                "end" => Some(enabled_clone.len() - 1),
                                _ => None,
                            };
                            if let Some(tp) = target_pos {
                                cx.stop_propagation();
                                let next_idx = enabled_clone[tp];
                                handles_clone[next_idx].focus(window, cx);
                                let next_val = meta_key[next_idx].0.clone();
                                let changed = state_key.update(cx, |s, cx| {
                                    let changed = s.last_active_idx != Some(next_idx);
                                    if !is_controlled {
                                        s.inner_value = Some(next_val.clone());
                                    }
                                    cx.notify();
                                    changed
                                });
                                if changed && let Some(cb) = &cb_key {
                                    cb(&next_val, window, cx);
                                }
                            }
                        })
                })
                .when(is_disabled, |d| d.cursor(CursorStyle::Arrow))
                .child(paint_overlay)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .when_some(opt.icon, |d, ic| {
                            d.child(
                                svg()
                                    .path(ic.0)
                                    .size(metrics.icon_size)
                                    .flex_none()
                                    .text_color(fg_color),
                            )
                        })
                        .when_some(label_el, |d, lbl| d.child(lbl))
                        .when_some(opt.count, |d, cnt| {
                            d.child(
                                div()
                                    .min_w(metrics.count_size)
                                    .h(metrics.count_size)
                                    .px(metrics.count_px)
                                    .rounded(px(9.))
                                    .bg(look.count_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(metrics.count_fs)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_features(paint::tabular_figures())
                                    .text_color(look.text)
                                    .child(cnt),
                            )
                        })
                        .when_some(opt.badge, |d, bdg| {
                            d.child(
                                div()
                                    .h(px(18.))
                                    .px(px(6.))
                                    .rounded(metrics.badge_radius)
                                    .bg(look.accent_soft)
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.accent)
                                    .whitespace_nowrap()
                                    .child(bdg),
                            )
                        }),
                )
        });

        let track_pad = if is_underline { px(0.) } else { metrics.pad };
        let track_gap = if is_underline && !self.full_width {
            metrics.underline_gap
        } else {
            px(0.)
        };

        let root_role = match self.kind {
            SegmentedControlKind::Radio => Role::RadioGroup,
            SegmentedControlKind::Tabs => Role::TabList,
        };

        let state_up = state_entity.clone();
        let state_move = state_entity.clone();
        let opt_bounds_move = opt_bounds.clone();
        let cb_move = on_change.clone();

        let track = div()
            .relative()
            .flex()
            .items_center()
            .gap(track_gap)
            .when(self.full_width, |d| d.w_full())
            .child(pill_layer)
            .children(option_elements);

        div()
            .id(self.id)
            .role(root_role)
            .when_some(self.accessibility_label, |d, a11y| d.aria_label(a11y))
            .relative()
            .flex()
            .when(self.full_width, |d| d.w_full())
            .when_some(self.width, |d, w| d.w(w))
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(metrics.font_size)
            .line_height(px(1.))
            .text_color(look.soft)
            .when(!is_underline, |d| {
                d.rounded(metrics.outer_radius).bg(look.tray)
            })
            .p(track_pad)
            .when(self.disabled, |d| d.opacity(DISABLED_OPACITY))
            .when(!self.disabled, |d| {
                d.on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                    let dragging = state_move.read(cx).dragging;
                    if !dragging {
                        return;
                    }
                    let x = ev.position.x;
                    if let Some(hit) = opt_bounds_move
                        .borrow()
                        .iter()
                        .position(|b| b.is_some_and(|r| x >= r.left() && x <= r.right()))
                        && let Some((hit_val, hit_dis)) = option_meta.get(hit)
                        && !*hit_dis
                    {
                        let hit_val = hit_val.clone();
                        let changed = state_move.update(cx, |s, cx| {
                            let changed = s.last_active_idx != Some(hit);
                            if !is_controlled {
                                s.inner_value = Some(hit_val.clone());
                            }
                            if changed {
                                cx.notify();
                            }
                            changed
                        });
                        if changed && let Some(cb) = &cb_move {
                            cb(&hit_val, window, cx);
                        }
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    state_up.update(cx, |s, cx| {
                        if s.pressed || s.dragging {
                            s.pressed = false;
                            s.dragging = false;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up_out(
                    MouseButton::Left,
                    move |_: &MouseUpEvent, _, cx| {
                        state_entity.update(cx, |s, cx| {
                            if s.pressed || s.dragging {
                                s.pressed = false;
                                s.dragging = false;
                                cx.notify();
                            }
                        });
                    },
                )
            })
            .when(is_underline, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(1.))
                        .bg(look.line),
                )
            })
            .child(track)
            .into_any_element()
    }
}

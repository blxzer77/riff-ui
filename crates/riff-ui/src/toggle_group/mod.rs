//! riff-uiux `ToggleGroup`: single- or multi-toggle toolbar in `Tray` or `Buttons`
//! variant with scale-in active layer, press feedback, roving arrow focus, and icon-only
//! tooltips, backed by [`gpui_base::toggle_group::ToggleGroup`].

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{self, Easing, Transition, transition};
use gpui_kit::{
    App, Axis, Corners, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseUpEvent,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled,
    Window, canvas, div, prelude::FluentBuilder as _, px, quad, svg,
};

use crate::paint::{self, Fill, Scale, mix};
use crate::theme::RiffTheme;
use crate::tooltip::Tooltip;
use style::{
    BOX_DURATION, COLOR_DURATION, DISABLED_OPACITY, ITEM_DISABLED_OPACITY, PILL_DURATION,
    PRESSED_SCALE, ToggleLook, ToggleMetrics,
};
pub use style::{ToggleGroupSize, ToggleGroupVariant};

/// An icon path for [`ToggleGroupItem`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToggleGroupIcon(pub(crate) SharedString);

impl<T: gpui_kit::assets::IconNamed> From<T> for ToggleGroupIcon {
    fn from(icon: T) -> Self {
        Self(icon.path())
    }
}

impl ToggleGroupIcon {
    pub fn path(path: impl Into<SharedString>) -> Self {
        Self(path.into())
    }
}

/// One item in [`ToggleGroup`].
#[derive(Clone, Debug)]
pub struct ToggleGroupItem {
    pub value: SharedString,
    pub label: Option<SharedString>,
    pub icon: Option<ToggleGroupIcon>,
    pub accessibility_label: Option<SharedString>,
    pub disabled: bool,
}

impl ToggleGroupItem {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let lbl = label.into();
        Self {
            value: value.into(),
            label: (!lbl.is_empty()).then_some(lbl),
            icon: None,
            accessibility_label: None,
            disabled: false,
        }
    }

    pub fn icon_only(value: impl Into<SharedString>, icon: impl Into<ToggleGroupIcon>) -> Self {
        Self {
            value: value.into(),
            label: None,
            icon: Some(icon.into()),
            accessibility_label: None,
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<ToggleGroupIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Selection mode of [`ToggleGroup`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToggleGroupType {
    #[default]
    Multiple,
    Single,
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToggleGroupPinState {
    pub hovered_index: Option<usize>,
    pub active_index: Option<usize>,
    pub focused_index: Option<usize>,
}

type MultiChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App) + 'static>;
type SingleChangeHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;

/// Toggle group matching `riff-uiux`'s `ToggleGroup`.
#[derive(IntoElement)]
pub struct ToggleGroup {
    id: ElementId,
    items: Vec<ToggleGroupItem>,
    kind: ToggleGroupType,
    values: Option<Vec<SharedString>>,
    default_values: Vec<SharedString>,
    single_value: Option<Option<SharedString>>,
    default_single_value: Option<SharedString>,
    size: ToggleGroupSize,
    variant: ToggleGroupVariant,
    disabled: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_values_change: Option<MultiChangeHandler>,
    on_single_change: Option<SingleChangeHandler>,
    pin_state: Option<ToggleGroupPinState>,
    freeze_at: Option<Duration>,
}

impl ToggleGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            kind: ToggleGroupType::Multiple,
            values: None,
            default_values: Vec::new(),
            single_value: None,
            default_single_value: None,
            size: ToggleGroupSize::Md,
            variant: ToggleGroupVariant::Tray,
            disabled: false,
            width: None,
            accessibility_label: None,
            on_values_change: None,
            on_single_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = ToggleGroupItem>) -> Self {
        let mut seen = HashSet::new();
        self.items = items
            .into_iter()
            .filter(|it| seen.insert(it.value.clone()))
            .collect();
        self
    }

    pub fn single(mut self) -> Self {
        self.kind = ToggleGroupType::Single;
        self
    }

    pub fn multiple(mut self) -> Self {
        self.kind = ToggleGroupType::Multiple;
        self
    }

    pub fn values(mut self, values: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.values = Some(values.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_values(
        mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_values = values.into_iter().map(Into::into).collect();
        self
    }

    pub fn value(mut self, value: Option<impl Into<SharedString>>) -> Self {
        self.kind = ToggleGroupType::Single;
        self.single_value = Some(value.map(Into::into));
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.kind = ToggleGroupType::Single;
        self.default_single_value = Some(value.into());
        self
    }

    pub fn size(mut self, size: ToggleGroupSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: ToggleGroupVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn buttons(mut self) -> Self {
        self.variant = ToggleGroupVariant::Buttons;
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

    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_values_change = Some(Rc::new(handler));
        self
    }

    pub fn on_single_change(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_single_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: ToggleGroupPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

#[derive(Default)]
struct ToggleGroupController {
    initialized: bool,
    inner_multi: Vec<SharedString>,
    inner_single: Option<SharedString>,
    hovered_idx: Option<usize>,
    active_idx: Option<usize>,
    focus_handles: Vec<FocusHandle>,
}

fn child_key(parent: &ElementId, prefix: &str, idx: usize) -> (ElementId, SharedString) {
    (
        parent.clone(),
        SharedString::from(format!("{prefix}-{idx}")),
    )
}

impl RenderOnce for ToggleGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.items.is_empty() {
            return div().id(self.id).into_any_element();
        }

        let theme = RiffTheme::global(cx).clone();
        let look = ToggleLook::from_theme(&theme);
        let metrics = ToggleMetrics::for_size(self.size, theme.radius.as_f32());
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let state_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, _| ToggleGroupController::default());

        let item_count = self.items.len();
        let default_multi = self.default_values.clone();
        let default_single = self.default_single_value.clone();
        let (inner_multi, inner_single, hovered_idx, active_idx, focus_handles) = state_entity
            .update(cx, |ctrl, cx| {
                if !ctrl.initialized {
                    ctrl.inner_multi = default_multi.clone();
                    ctrl.inner_single = default_single.clone();
                    ctrl.initialized = true;
                }
                while ctrl.focus_handles.len() < item_count {
                    ctrl.focus_handles.push(cx.focus_handle());
                }
                ctrl.focus_handles.truncate(item_count);
                (
                    ctrl.inner_multi.clone(),
                    ctrl.inner_single.clone(),
                    ctrl.hovered_idx,
                    ctrl.active_idx,
                    ctrl.focus_handles.clone(),
                )
            });

        let is_single = self.kind == ToggleGroupType::Single;
        let is_controlled = if is_single {
            self.single_value.is_some()
        } else {
            self.values.is_some()
        };
        let current_single = self.single_value.clone().unwrap_or(inner_single);
        let current_multi = self.values.clone().unwrap_or(inner_multi);

        let is_buttons = self.variant == ToggleGroupVariant::Buttons;
        let item_radius = if is_buttons {
            (metrics.radius - px(2.)).max(px(0.))
        } else {
            (metrics.radius - metrics.pad).max(px(0.))
        };
        let root_disabled = self.disabled;
        let enabled_indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| (!it.disabled).then_some(i))
            .collect();

        let on_multi = self.on_values_change;
        let on_single = self.on_single_change;

        let item_elements: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(idx, item)| {
                let pressed = if is_single {
                    current_single.as_ref() == Some(&item.value)
                } else {
                    current_multi.iter().any(|v| v == &item.value)
                };
                let is_disabled = root_disabled || item.disabled;
                let fh = focus_handles[idx].clone();
                let item_hovered = !is_disabled
                    && (hovered_idx == Some(idx)
                        || self.pin_state.is_some_and(|p| p.hovered_index == Some(idx)));
                let item_active = !is_disabled
                    && (active_idx == Some(idx)
                        || self.pin_state.is_some_and(|p| p.active_index == Some(idx)));
                let item_focused = !is_disabled
                    && ((fh.is_focused(window) && window.last_input_was_keyboard())
                        || self.pin_state.is_some_and(|p| p.focused_index == Some(idx)));

                let hover_t = if frozen || reduce_motion {
                    if item_hovered { 1. } else { 0. }
                } else {
                    transition(
                        child_key(&self.id, "tgl-hover", idx),
                        if item_hovered { 1. } else { 0. },
                        Transition::new(COLOR_DURATION).easing(Easing::Ease),
                        window,
                        cx,
                    )
                };
                let pressed_t = if frozen || reduce_motion {
                    if pressed { 1. } else { 0. }
                } else {
                    transition(
                        child_key(&self.id, "tgl-on", idx),
                        if pressed { 1. } else { 0. },
                        Transition::new(BOX_DURATION).easing(Easing::Ease),
                        window,
                        cx,
                    )
                };
                let pill_scale_t = if frozen || reduce_motion {
                    if pressed { 1. } else { 0.86 }
                } else {
                    transition(
                        child_key(&self.id, "tgl-pill-scale", idx),
                        if pressed { 1. } else { 0.86 },
                        Transition::new(PILL_DURATION).easing(theme.ease.clone()),
                        window,
                        cx,
                    )
                };
                let item_scale = if frozen || reduce_motion {
                    if item_active { PRESSED_SCALE } else { 1. }
                } else {
                    transition(
                        child_key(&self.id, "tgl-scale", idx),
                        if item_active { PRESSED_SCALE } else { 1. },
                        Transition::new(COLOR_DURATION).easing(theme.ease.clone()),
                        window,
                        cx,
                    )
                };

                let idle_fg = mix(look.text, look.hover_text, hover_t);
                let fg_color = mix(idle_fg, look.ink, pressed_t);
                let icon_only = item.label.is_none() && item.icon.is_some();
                let focus_color = look.focus;
                let look_item = look.clone();

                let bg_layer = canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let outer_scale = Scale {
                            center: bounds.center(),
                            factor: item_scale,
                        };
                        if is_buttons {
                            let chip_bg = mix(look_item.chip, look_item.chip_hover, hover_t);
                            let chip_edge = mix(look_item.line, look_item.line_strong, hover_t);
                            let shadows: Vec<_> = look_item
                                .chip_shadow
                                .iter()
                                .cloned()
                                .map(|mut s| {
                                    s.color = s.color.opacity(1. - pressed_t);
                                    s
                                })
                                .collect();
                            if pressed_t < 0.99 {
                                paint::paint_box(
                                    bounds,
                                    item_radius,
                                    px(1.),
                                    Fill::Solid(chip_bg.opacity(1. - pressed_t)),
                                    chip_edge.opacity(1. - pressed_t),
                                    &shadows,
                                    outer_scale,
                                    pressed_t > 0.,
                                    window,
                                );
                            }
                            if pressed_t > 0.01 {
                                let fill_scale = Scale {
                                    center: bounds.center(),
                                    factor: item_scale * pill_scale_t,
                                };
                                paint::paint_box(
                                    bounds,
                                    item_radius,
                                    px(1.),
                                    Fill::Solid(look_item.fill.opacity(pressed_t)),
                                    look_item.line_strong.opacity(pressed_t),
                                    &[],
                                    fill_scale,
                                    pressed_t < 0.99,
                                    window,
                                );
                            }
                        } else if pressed_t > 0.01 {
                            let pill_scale = Scale {
                                center: bounds.center(),
                                factor: item_scale * pill_scale_t,
                            };
                            let shadows: Vec<_> = look_item
                                .pill_shadows
                                .iter()
                                .cloned()
                                .map(|mut s| {
                                    s.color = s.color.opacity(pressed_t);
                                    s
                                })
                                .collect();
                            paint::paint_box(
                                bounds,
                                item_radius,
                                px(0.),
                                Fill::Solid(look_item.pill.opacity(pressed_t)),
                                Hsla::transparent_black(),
                                &shadows,
                                pill_scale,
                                pressed_t < 0.99,
                                window,
                            );
                        }

                        if item_focused {
                            if is_buttons {
                                paint::paint_focus_ring(
                                    bounds,
                                    item_radius,
                                    focus_color,
                                    outer_scale,
                                    window,
                                );
                            } else {
                                let ring = outer_scale.bounds(bounds).dilate(px(-2.));
                                window.paint_quad(quad(
                                    ring,
                                    Corners::all((item_radius - px(2.)).max(px(0.))),
                                    Hsla::transparent_black(),
                                    gpui_kit::Edges::all(px(2.)),
                                    focus_color,
                                    gpui_kit::BorderStyle::Solid,
                                ));
                            }
                        }
                    },
                )
                .absolute()
                .inset_0();

                let state_click = state_entity.clone();
                let state_hover = state_entity.clone();
                let state_down = state_entity.clone();
                let val_click = item.value.clone();
                let on_multi_c = on_multi.clone();
                let on_single_c = on_single.clone();
                let enabled_clone = enabled_indices.clone();
                let handles_clone = focus_handles.clone();
                let cur_single_c = current_single.clone();
                let cur_multi_c = current_multi.clone();

                let a11y_label = item
                    .accessibility_label
                    .clone()
                    .or_else(|| icon_only.then(|| item.value.clone()));

                let mut btn = div()
                    .id(child_key(&self.id, "item", idx))
                    .role(gpui_kit::Role::Button)
                    .aria_toggled(if pressed {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                    .when_some(a11y_label.clone(), |d, a11y| d.aria_label(a11y))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .min_w(metrics.height)
                    .h(metrics.height)
                    .when(icon_only, |d| d.w(metrics.height).px(px(0.)))
                    .when(!icon_only, |d| d.px(metrics.pad_x))
                    .rounded(item_radius)
                    .text_color(fg_color)
                    .when(item.disabled && !root_disabled, |d| {
                        d.opacity(ITEM_DISABLED_OPACITY)
                    })
                    .when(!is_disabled, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .track_focus(&fh.tab_index(0).tab_stop(true))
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
                                if is_single {
                                    let next = if cur_single_c.as_ref() == Some(&val_click) {
                                        None
                                    } else {
                                        Some(val_click.clone())
                                    };
                                    if !is_controlled {
                                        state_click.update(cx, |s, cx| {
                                            s.inner_single = next.clone();
                                            cx.notify();
                                        });
                                    }
                                    if let Some(cb) = &on_single_c {
                                        cb(next.as_deref(), window, cx);
                                    }
                                } else {
                                    let mut next = cur_multi_c.clone();
                                    if let Some(pos) = next.iter().position(|v| v == &val_click) {
                                        next.remove(pos);
                                    } else {
                                        next.push(val_click.clone());
                                    }
                                    if !is_controlled {
                                        state_click.update(cx, |s, cx| {
                                            s.inner_multi = next.clone();
                                            cx.notify();
                                        });
                                    }
                                    if let Some(cb) = &on_multi_c {
                                        cb(&next, window, cx);
                                    }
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
                                    handles_clone[enabled_clone[tp]].focus(window, cx);
                                }
                            })
                    })
                    .when(is_disabled, |d| d.cursor(CursorStyle::Arrow))
                    .child(bg_layer)
                    .when_some(item.icon, |d, ic| {
                        d.child(
                            svg()
                                .path(ic.0)
                                .size(metrics.icon_size)
                                .flex_none()
                                .text_color(fg_color),
                        )
                    })
                    .when_some(item.label, |d, lbl| {
                        d.child(div().whitespace_nowrap().child(lbl))
                    })
                    .into_any_element();

                if icon_only
                    && !is_disabled
                    && let Some(tip_text) = a11y_label
                {
                    let tip = Tooltip::new(child_key(&self.id, "tip", idx))
                        .content(tip_text)
                        .prepare(window, cx);
                    btn = tip.wrap_element(btn).into_any_element();
                }

                btn
            })
            .collect();

        let state_up = state_entity.clone();

        let mut group = base::ToggleGroup::new((self.id.clone(), "group"))
            .axis(Axis::Horizontal)
            .flex()
            .items_center()
            .min_w_0()
            .when_some(self.width, |g, w| g.w(w))
            .font_family(theme.font_family)
            .text_size(metrics.font_size)
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(20.))
            .text_color(look.text)
            .when(is_buttons, |g| g.flex_wrap().gap(metrics.gap))
            .when(!is_buttons, |g| {
                g.p(metrics.pad)
                    .rounded(metrics.radius)
                    .bg(look.tray)
                    .gap(px(0.))
            })
            .when(root_disabled, |g| g.opacity(DISABLED_OPACITY))
            .when(!root_disabled, |g| {
                g.on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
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
                        state_entity.update(cx, |s, cx| {
                            if s.active_idx.is_some() {
                                s.active_idx = None;
                                cx.notify();
                            }
                        });
                    },
                )
            })
            .children(item_elements);

        if let Some(a11y) = self.accessibility_label {
            group = group.aria_label(a11y);
        }

        group.into_any_element()
    }
}

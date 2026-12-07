//! riff-uiux `Select`: dropdown picker in `TextField`'s look with optional per-option icon
//! & description, viewport-aware popover placement, gliding row highlight, animated check,
//! and typeahead search, backed by [`gpui_base::Select`].

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::{self, LayoutDirection, Transition, transition};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Context, Corners, CursorStyle, DispatchPhase, Element,
    ElementId, Entity, FocusHandle, FontWeight, GlobalElementId, Hitbox, HitboxBehavior, Hsla,
    InspectorElementId, InteractiveElement as _, IntoElement, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, quad, size, svg,
};

use crate::field::{
    DISABLED_OPACITY, FieldLook, MESSAGE_LINE_HEIGHT, field_foot, field_head, message_enter,
    paint_field_box,
};
use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
pub use style::SelectSize;
use style::{
    DRIFT, ENTER_DURATION, GLOW_DURATION, MENU_MAX_HEIGHT, MENU_MIN_WIDTH, MENU_PADDING,
    MENU_RADIUS, OPTION_MIN_HEIGHT, OPTION_RADIUS, ROW_GAP, SelectLook, SelectMetrics,
    VIEWPORT_MARGIN,
};

/// Icon for [`SelectOption`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SelectIcon(pub(crate) SharedString);

impl<T: gpui_kit::assets::IconNamed> From<T> for SelectIcon {
    fn from(icon: T) -> Self {
        Self(icon.path())
    }
}

impl SelectIcon {
    pub fn path(path: impl Into<SharedString>) -> Self {
        Self(path.into())
    }
}

/// One option in [`Select`].
#[derive(Clone, Debug)]
pub struct SelectOption {
    pub value: SharedString,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub icon: Option<SelectIcon>,
    pub disabled: bool,
}

impl SelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            icon: None,
            disabled: false,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        let d = description.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn icon(mut self, icon: impl Into<SelectIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectPinState {
    pub hovered: bool,
    pub focused: bool,
    pub open: bool,
}

type ChangeHandler = Rc<dyn Fn(&str, &SelectOption, &mut Window, &mut App) + 'static>;

/// Single-choice select picker matching `riff-uiux`'s `Select`.
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    options: Vec<SelectOption>,
    value: Option<Option<SharedString>>,
    default_value: Option<SharedString>,
    placeholder: SharedString,
    label: Option<SharedString>,
    optional: bool,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    invalid: bool,
    size: SelectSize,
    disabled: bool,
    required: bool,
    open: Option<bool>,
    default_open: bool,
    inline: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    pin_state: Option<SelectPinState>,
    freeze_at: Option<Duration>,
}

impl Select {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            options: Vec::new(),
            value: None,
            default_value: None,
            placeholder: SharedString::from("Choose…"),
            label: None,
            optional: false,
            hint: None,
            error: None,
            invalid: false,
            size: SelectSize::Md,
            disabled: false,
            required: false,
            open: None,
            default_open: false,
            inline: false,
            width: None,
            accessibility_label: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn options(mut self, options: impl IntoIterator<Item = SelectOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    pub fn value(mut self, value: Option<impl Into<SharedString>>) -> Self {
        self.value = Some(value.map(Into::into));
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        let h = hint.into();
        self.hint = (!h.is_empty()).then_some(h);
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

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn size(mut self, size: SelectSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, default_open: bool) -> Self {
        self.default_open = default_open;
        self
    }

    #[doc(hidden)]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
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
        handler: impl Fn(&str, &SelectOption, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: SelectPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

struct SelectController {
    trigger_focus: FocusHandle,
    list_focus: FocusHandle,
    initialized: bool,
    controlled: bool,
    own_value: Option<SharedString>,
    open: bool,
    open_since: Option<Instant>,
    active_idx: Option<usize>,
    hovered: bool,
    typeahead: String,
    typeahead_at: Instant,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    list_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    row_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
}

impl SelectController {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            trigger_focus: cx.focus_handle().tab_stop(true),
            list_focus: cx.focus_handle().tab_stop(false),
            initialized: false,
            controlled: false,
            own_value: None,
            open: false,
            open_since: None,
            active_idx: None,
            hovered: false,
            typeahead: String::new(),
            typeahead_at: Instant::now(),
            last_message_key: None,
            message_since: None,
            trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            list_bounds: Rc::new(Cell::new(None)),
            row_bounds: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

fn opt_key(parent: &ElementId, prefix: &str, idx: usize) -> (ElementId, SharedString) {
    (
        parent.clone(),
        SharedString::from(format!("{prefix}-{idx}")),
    )
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let field_look = FieldLook::from_theme(&theme);
        let look = SelectLook::from_theme(&theme);
        let metrics = SelectMetrics::for_size(self.size, theme.radius.as_f32());
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let ctrl_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| SelectController::new(cx));

        let is_controlled = self.value.is_some();
        let effective_invalid = self.invalid || self.error.is_some();
        let message: Option<(bool, SharedString)> = if let Some(err) = &self.error {
            Some((true, err.clone()))
        } else {
            self.hint.as_ref().map(|h| (false, h.clone()))
        };
        let opt_count = self.options.len();
        let def_val = self.default_value.clone();
        let def_open = self.default_open;

        let (
            trigger_focus,
            list_focus,
            own_value,
            state_open,
            open_since,
            active_idx,
            hovered,
            message_since,
            trigger_bounds,
            list_bounds,
            row_bounds,
        ) = ctrl_entity.update(cx, |ctrl, _| {
            ctrl.controlled = is_controlled;
            if !ctrl.initialized {
                ctrl.own_value = def_val.clone();
                ctrl.open = def_open;
                ctrl.initialized = true;
                ctrl.last_message_key = message.clone();
            } else {
                if message != ctrl.last_message_key && message.is_some() {
                    ctrl.message_since = Some(Instant::now());
                }
                ctrl.last_message_key = message.clone();
            }
            ctrl.row_bounds.borrow_mut().resize(opt_count, None);
            (
                ctrl.trigger_focus.clone(),
                ctrl.list_focus.clone(),
                ctrl.own_value.clone(),
                ctrl.open,
                ctrl.open_since,
                ctrl.active_idx,
                ctrl.hovered,
                ctrl.message_since,
                ctrl.trigger_bounds.clone(),
                ctrl.list_bounds.clone(),
                ctrl.row_bounds.clone(),
            )
        });

        let current_value = self.value.clone().unwrap_or(own_value);
        let chosen_idx = current_value
            .as_ref()
            .and_then(|v| self.options.iter().position(|o| &o.value == v));
        let chosen_opt = chosen_idx.map(|i| self.options[i].clone());

        let is_open = !self.disabled
            && (self.open.unwrap_or(state_open) || self.pin_state.is_some_and(|p| p.open));
        let trigger_hovered =
            !self.disabled && (hovered || self.pin_state.is_some_and(|p| p.hovered));
        let trigger_focused = !self.disabled
            && ((trigger_focus.is_focused(window) && window.last_input_was_keyboard())
                || self.pin_state.is_some_and(|p| p.focused));

        let (msg_opacity, msg_offset_y) =
            message_enter(message_since, frozen, reduce_motion, window);

        let enter_t = if !is_open || frozen || reduce_motion {
            1.
        } else if let Some(since) = open_since {
            let p = (since.elapsed().as_secs_f32() / ENTER_DURATION.as_secs_f32()).clamp(0., 1.);
            if p < 1. {
                window.request_animation_frame();
            }
            1. - (1. - p).powi(3)
        } else {
            1.
        };

        let dim = |c: Hsla| {
            if self.disabled {
                c.opacity(DISABLED_OPACITY)
            } else {
                c
            }
        };

        let head_focus = trigger_focus.clone();
        let head = field_head(
            self.label.clone(),
            false,
            self.optional,
            &field_look,
            self.disabled,
            Some(Box::new(move |window, cx| head_focus.focus(window, cx))),
        );
        let foot = field_foot(
            message.map(|(_, t)| t),
            effective_invalid,
            None,
            MESSAGE_LINE_HEIGHT,
            msg_opacity,
            msg_offset_y,
            &field_look,
            self.disabled,
        );

        let chosen_icon = chosen_opt.as_ref().and_then(|o| o.icon.clone());
        let display_text = chosen_opt
            .as_ref()
            .map(|o| o.label.clone())
            .unwrap_or_else(|| self.placeholder.clone());
        let is_empty = chosen_opt.is_none();

        let trig_look = field_look.clone();
        let trig_radius = metrics.radius;
        let trig_disabled = self.disabled;
        let trig_focus_ring = field_look.focus;
        let trig_chevron_col = dim(field_look.muted);
        let ctrl_trig_h = ctrl_entity.clone();
        let ctrl_trig_click = ctrl_entity.clone();
        let ctrl_trig_key = ctrl_entity.clone();
        let opts_key = self.options.clone();
        let on_change_key = self.on_change.clone();
        let first_enabled = self.options.iter().position(|o| !o.disabled);

        let trigger = div()
            .id((self.id.clone(), "trigger"))
            .relative()
            .w_full()
            .min_w_0()
            .h(metrics.height)
            .pl(metrics.pad_left)
            .pr(metrics.pad_right)
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(metrics.font_size)
            .line_height(px(20.))
            .when(self.disabled, |d| d.cursor(CursorStyle::Arrow))
            .when(!self.disabled, |d| {
                d.cursor(CursorStyle::PointingHand)
                    .track_focus(&trigger_focus)
                    .on_hover(move |over, _, cx| {
                        ctrl_trig_h.update(cx, |s, cx| {
                            if s.hovered != *over {
                                s.hovered = *over;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        let fh = ctrl_trig_click.read(cx).trigger_focus.clone();
                        fh.focus(window, cx);
                        ctrl_trig_click.update(cx, |s, cx| {
                            s.open = !s.open;
                            if s.open {
                                s.open_since = Some(Instant::now());
                                s.active_idx = chosen_idx.or(first_enabled);
                            }
                            cx.notify();
                        });
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let currently_open = ctrl_trig_key.read(cx).open;
                        let key = ev.keystroke.key.as_str();
                        let enabled_idx: Vec<usize> = opts_key
                            .iter()
                            .enumerate()
                            .filter_map(|(i, o)| (!o.disabled).then_some(i))
                            .collect();
                        if enabled_idx.is_empty() {
                            return;
                        }
                        match key {
                            "down" | "up" | "enter" | "space" if !currently_open => {
                                cx.stop_propagation();
                                ctrl_trig_key.update(cx, |s, cx| {
                                    s.open = true;
                                    s.open_since = Some(Instant::now());
                                    s.active_idx = chosen_idx.or(Some(enabled_idx[0]));
                                    cx.notify();
                                });
                            }
                            "down" => {
                                cx.stop_propagation();
                                ctrl_trig_key.update(cx, |s, cx| {
                                    let cur = s
                                        .active_idx
                                        .and_then(|a| enabled_idx.iter().position(|&e| e == a));
                                    let next = match cur {
                                        Some(p) => enabled_idx[(p + 1).min(enabled_idx.len() - 1)],
                                        None => enabled_idx[0],
                                    };
                                    s.active_idx = Some(next);
                                    cx.notify();
                                });
                            }
                            "up" => {
                                cx.stop_propagation();
                                ctrl_trig_key.update(cx, |s, cx| {
                                    let cur = s
                                        .active_idx
                                        .and_then(|a| enabled_idx.iter().position(|&e| e == a));
                                    let next = match cur {
                                        Some(p) => enabled_idx[p.saturating_sub(1)],
                                        None => enabled_idx[0],
                                    };
                                    s.active_idx = Some(next);
                                    cx.notify();
                                });
                            }
                            "home" if currently_open => {
                                cx.stop_propagation();
                                ctrl_trig_key.update(cx, |s, cx| {
                                    s.active_idx = Some(enabled_idx[0]);
                                    cx.notify();
                                });
                            }
                            "end" if currently_open => {
                                cx.stop_propagation();
                                ctrl_trig_key.update(cx, |s, cx| {
                                    s.active_idx = enabled_idx.last().copied();
                                    cx.notify();
                                });
                            }
                            "enter" | "space" if currently_open => {
                                cx.stop_propagation();
                                let picked = ctrl_trig_key
                                    .read(cx)
                                    .active_idx
                                    .and_then(|i| opts_key.get(i))
                                    .filter(|o| !o.disabled)
                                    .cloned();
                                if let Some(opt) = picked {
                                    ctrl_trig_key.update(cx, |s, cx| {
                                        if !s.controlled {
                                            s.own_value = Some(opt.value.clone());
                                        }
                                        s.open = false;
                                        cx.notify();
                                    });
                                    if let Some(cb) = &on_change_key {
                                        cb(&opt.value, &opt, window, cx);
                                    }
                                }
                            }
                            "escape" if currently_open => {
                                cx.stop_propagation();
                                ctrl_trig_key.update(cx, |s, cx| {
                                    s.open = false;
                                    cx.notify();
                                });
                            }
                            _ => {
                                if let Some(ch) = ev.keystroke.key_char.as_deref()
                                    && ch.chars().all(|c| !c.is_control())
                                {
                                    ctrl_trig_key.update(cx, |s, cx| {
                                        if s.typeahead_at.elapsed() > Duration::from_millis(700) {
                                            s.typeahead.clear();
                                        }
                                        s.typeahead.push_str(&ch.to_lowercase());
                                        s.typeahead_at = Instant::now();
                                        if let Some(hit) = opts_key.iter().position(|o| {
                                            !o.disabled
                                                && o.label.to_lowercase().starts_with(&s.typeahead)
                                        }) {
                                            if currently_open {
                                                s.active_idx = Some(hit);
                                            } else {
                                                let opt = &opts_key[hit];
                                                if !s.controlled {
                                                    s.own_value = Some(opt.value.clone());
                                                }
                                                if let Some(cb) = &on_change_key {
                                                    cb(&opt.value, opt, window, cx);
                                                }
                                            }
                                            cx.notify();
                                        }
                                    });
                                }
                            }
                        }
                    })
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint_field_box(
                            bounds,
                            trig_radius,
                            &trig_look,
                            trig_disabled,
                            false,
                            effective_invalid,
                            is_open,
                            trigger_hovered,
                            window,
                        );
                        if trigger_focused {
                            paint::paint_focus_ring(
                                bounds,
                                trig_radius,
                                trig_focus_ring,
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
            .when_some(chosen_icon, |d, ic| {
                d.child(
                    svg()
                        .path(ic.0)
                        .size(px(16.))
                        .flex_none()
                        .text_color(dim(field_look.muted)),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(if is_empty {
                        dim(field_look.faint)
                    } else {
                        dim(field_look.ink)
                    })
                    .child(display_text),
            )
            .child(
                div().size(px(14.)).flex_none().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint_chevron(bounds, is_open, trig_chevron_col, window);
                        },
                    )
                    .size_full(),
                ),
            )
            .into_any_element();

        let popup = if is_open && !self.options.is_empty() {
            let active_row = active_idx.or(chosen_idx).or(first_enabled);
            let (glow_top, glow_h, has_glow) = match (active_row, list_bounds.get()) {
                (Some(idx), Some(lb)) => {
                    if let Some(rb) = row_bounds.borrow().get(idx).and_then(|x| *x) {
                        (
                            (rb.top() - lb.top()).as_f32(),
                            rb.size.height.as_f32(),
                            true,
                        )
                    } else {
                        (0., 0., false)
                    }
                }
                _ => (0., 0., false),
            };
            let (anim_glow_y, anim_glow_h) = if !has_glow || frozen || reduce_motion {
                (glow_top, glow_h)
            } else {
                let y = transition(
                    (self.id.clone(), "sel-glow-y"),
                    glow_top,
                    Transition::new(GLOW_DURATION).easing(theme.ease.clone()),
                    window,
                    cx,
                );
                let h = transition(
                    (self.id.clone(), "sel-glow-h"),
                    glow_h,
                    Transition::new(GLOW_DURATION).easing(theme.ease.clone()),
                    window,
                    cx,
                );
                (y, h)
            };

            let lb_pre = list_bounds.clone();
            let lb_paint = list_bounds.clone();
            let rb_paint = row_bounds.clone();
            let glow_col = look.glow;
            let glow_layer = canvas(
                move |bounds, _, _| {
                    lb_pre.set(Some(bounds));
                },
                move |bounds, _, window, _| {
                    let (gy, gh) = if has_glow && !frozen && !reduce_motion {
                        (anim_glow_y, anim_glow_h)
                    } else if let (Some(idx), Some(lb)) = (active_row, lb_paint.get()) {
                        if let Some(rb) = rb_paint.borrow().get(idx).and_then(|x| *x) {
                            ((rb.top() - lb.top()).as_f32(), rb.size.height.as_f32())
                        } else {
                            return;
                        }
                    } else {
                        return;
                    };
                    if gh <= 0. {
                        return;
                    }
                    let gbounds = Bounds::new(
                        point(bounds.left() + MENU_PADDING, bounds.top() + px(gy)),
                        size(bounds.size.width - MENU_PADDING * 2., px(gh)),
                    );
                    window.paint_quad(quad(
                        gbounds,
                        Corners::all(OPTION_RADIUS),
                        glow_col,
                        gpui_kit::Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        gpui_kit::BorderStyle::Solid,
                    ));
                },
            )
            .absolute()
            .inset_0();

            let on_change_opt = self.on_change.clone();
            let row_elements = self.options.into_iter().enumerate().map(|(idx, opt)| {
                let selected = chosen_idx == Some(idx);
                let opt_dis = opt.disabled;
                let rb_pre = row_bounds.clone();
                let ctrl_h = ctrl_entity.clone();
                let ctrl_c = ctrl_entity.clone();
                let cb_c = on_change_opt.clone();
                let opt_c = opt.clone();
                let check_col = field_look.ink;

                div()
                    .id(opt_key(&self.id, "opt", idx))
                    .role(Role::ListItem)
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_h(OPTION_MIN_HEIGHT)
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(OPTION_RADIUS)
                    .when(opt_dis, |d| d.cursor(CursorStyle::Arrow))
                    .when(!opt_dis, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .on_hover(move |over, _, cx| {
                                if *over {
                                    ctrl_h.update(cx, |s, cx| {
                                        if s.active_idx != Some(idx) {
                                            s.active_idx = Some(idx);
                                            cx.notify();
                                        }
                                    });
                                }
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(move |_, window, cx| {
                                ctrl_c.update(cx, |s, cx| {
                                    if !s.controlled {
                                        s.own_value = Some(opt_c.value.clone());
                                    }
                                    s.open = false;
                                    cx.notify();
                                });
                                if let Some(cb) = &cb_c {
                                    cb(&opt_c.value, &opt_c, window, cx);
                                }
                            })
                    })
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                if let Ok(mut list) = rb_pre.try_borrow_mut()
                                    && idx < list.len()
                                {
                                    list[idx] = Some(bounds);
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .when_some(opt.icon, |d, ic| {
                        d.child(
                            svg()
                                .path(ic.0)
                                .size(px(16.))
                                .flex_none()
                                .when(opt_dis, |s| s.opacity(0.5))
                                .text_color(field_look.muted),
                        )
                    })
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
                                    .text_size(px(13.5))
                                    .line_height(px(20.))
                                    .when(selected, |d| d.font_weight(FontWeight::MEDIUM))
                                    .text_color(if opt_dis {
                                        field_look.faint
                                    } else {
                                        field_look.ink
                                    })
                                    .child(opt.label),
                            )
                            .when_some(opt.description, |d, desc| {
                                d.child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .text_color(field_look.muted)
                                        .child(desc),
                                )
                            }),
                    )
                    .child(div().size(px(14.)).flex_none().when(selected, |d| {
                        d.child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_check(bounds, check_col, window);
                                },
                            )
                            .size_full(),
                        )
                    }))
            });

            let card = div()
                .id((self.id.clone(), "list"))
                .role(Role::List)
                .relative()
                .flex()
                .flex_col()
                .p(MENU_PADDING)
                .max_h(MENU_MAX_HEIGHT)
                .rounded(MENU_RADIUS)
                .bg(look.menu)
                .shadow(look.menu_shadows)
                .opacity(enter_t)
                .overflow_y_scroll()
                .child(glow_layer)
                .children(row_elements)
                .into_any_element();
            Some(card)
        } else {
            None
        };

        let root_a11y = self.accessibility_label.or(self.label);
        let ctrl_open_cb = ctrl_entity.clone();
        let ctrl_dismiss = ctrl_entity.clone();

        let body = SelectHostElement {
            id: self.id.clone(),
            trigger,
            popup,
            inline: self.inline,
            enter_t,
            trigger_bounds,
            controller: ctrl_entity,
        };

        let mut base_sel = base::Select::new((self.id.clone(), "base"))
            .open(is_open)
            .disabled(self.disabled)
            .focus_handle(&trigger_focus)
            .content_focus_handle(&list_focus)
            .on_open_change(move |next, _, cx| {
                ctrl_open_cb.update(cx, |s, cx| {
                    s.open = next;
                    if next {
                        s.open_since = Some(Instant::now());
                    }
                    cx.notify();
                });
            })
            .on_dismiss(move |_, cx| {
                ctrl_dismiss.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            })
            .w_full()
            .flex()
            .flex_col()
            .gap(ROW_GAP)
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(dim(field_look.ink))
            .when_some(self.width, |d, w| d.w(w))
            .when(self.disabled, |d| d.opacity(DISABLED_OPACITY))
            .when_some(head, |d, h| d.child(h))
            .child(body)
            .when_some(foot, |d, f| d.child(f));

        if let Some(a11y) = root_a11y {
            base_sel = base_sel.accessibility_label(a11y);
        }
        if let Some(opt) = chosen_opt {
            base_sel = base_sel.accessibility_value(opt.label.clone());
        }

        base_sel.into_any_element()
    }
}

struct SelectHostElement {
    id: ElementId,
    trigger: AnyElement,
    popup: Option<AnyElement>,
    inline: bool,
    enter_t: f32,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    controller: Entity<SelectController>,
}

impl IntoElement for SelectHostElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct SelectHostPrepaint {
    trigger_hitbox: Hitbox,
    inline_popup: Option<AnyElement>,
}

impl Element for SelectHostElement {
    type RequestLayoutState = ();
    type PrepaintState = SelectHostPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "host").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let tid = self.trigger.request_layout(window, cx);
        (tid, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> SelectHostPrepaint {
        self.trigger.prepaint(window, cx);
        self.trigger_bounds.set(bounds);
        let trigger_hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        let inline_popup = if let Some(pop) = self.popup.take() {
            let anchored = AnchoredSelectPopup {
                id: self.id.clone(),
                card: Some(pop),
                trigger_bounds: self.trigger_bounds.clone(),
                enter_t: self.enter_t,
                inline: self.inline,
                controller: self.controller.clone(),
            }
            .into_any_element();
            if self.inline {
                let mut el = anchored;
                let avail = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
                el.layout_as_root(avail, window, cx);
                el.prepaint_at(point(px(0.), px(0.)), window, cx);
                Some(el)
            } else {
                window.defer_draw(anchored, point(px(0.), px(0.)), 1000, None);
                None
            }
        } else {
            None
        };

        SelectHostPrepaint {
            trigger_hitbox,
            inline_popup,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut SelectHostPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.trigger.paint(window, cx);
        if let Some(mut pop) = prepaint.inline_popup.take() {
            pop.paint(window, cx);
            return;
        }
        let trigger_hb = prepaint.trigger_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || ev.button != MouseButton::Left {
                return;
            }
            if ctrl.read(cx).open && !trigger_hb.is_hovered(window) {
                ctrl.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            }
        });
    }
}

struct AnchoredSelectPopup {
    id: ElementId,
    card: Option<AnyElement>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    enter_t: f32,
    inline: bool,
    controller: Entity<SelectController>,
}

impl IntoElement for AnchoredSelectPopup {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct AnchoredSelectPrepaint {
    card: AnyElement,
    popup_hitbox: Hitbox,
}

impl Element for AnchoredSelectPopup {
    type RequestLayoutState = ();
    type PrepaintState = AnchoredSelectPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "popup-anchor").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (
            window.request_layout(gpui_kit::Style::default(), [], cx),
            (),
        )
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> AnchoredSelectPrepaint {
        let tb = self.trigger_bounds.get();
        let target_w = tb.size.width.max(MENU_MIN_WIDTH);
        let mut card = div()
            .w(target_w)
            .child(self.card.take().expect("card"))
            .into_any_element();
        let avail = size(
            AvailableSpace::Definite(target_w),
            AvailableSpace::MinContent,
        );
        let popup_size = card.layout_as_root(avail, window, cx);
        let viewport = if self.inline {
            Bounds::new(
                point(px(-1_000_000.), px(-1_000_000.)),
                size(px(2_000_000.), px(2_000_000.)),
            )
        } else {
            Bounds::new(point(px(0.), px(0.)), window.viewport_size())
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let placed = overlay::place_side_with(
            tb,
            popup_size,
            viewport,
            OverlaySide::Bottom,
            OverlayAlign::Start,
            px(4.),
            VIEWPORT_MARGIN,
            rtl,
            PlaceOptions {
                flip_align: false,
                flip_align_beside: false,
                prefer_bottom_fallback: true,
            },
        );
        let drift = placed.side.enter_drift(self.enter_t, DRIFT);
        let origin = placed.origin + drift;
        card.prepaint_at(origin, window, cx);
        let popup_hitbox =
            window.insert_hitbox(Bounds::new(origin, popup_size), HitboxBehavior::BlockMouse);
        AnchoredSelectPrepaint { card, popup_hitbox }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut AnchoredSelectPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hb = prepaint.popup_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && ev.button == MouseButton::Left
                && hb.is_hovered(window)
            {
                let _ = &ctrl;
                cx.stop_propagation();
            }
        });
        prepaint.card.paint(window, cx);
    }
}

fn paint_chevron(bounds: Bounds<Pixels>, open: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| {
        let y = if open { 24. - vy } else { vy };
        point(bounds.origin.x + px(vx * s), bounds.origin.y + px(y * s))
    };
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(7., 10.));
    b.line_to(p(12., 15.));
    b.line_to(p(17., 10.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_check(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2.0 * s));
    b.move_to(p(5., 12.5));
    b.line_to(p(9.5, 17.));
    b.line_to(p(19., 7.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

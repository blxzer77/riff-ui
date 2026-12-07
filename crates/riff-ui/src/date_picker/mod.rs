//! riff-uiux `DatePicker`: single-day picker in `TextField`'s look opening a 6-week calendar card
//! with today marker, min/max & custom disabled dates, `week_starts_on`, and full keyboard grid
//! navigation, backed by [`gpui_base::DatePicker`].

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::{self, LayoutDirection, Transition, transition};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, CursorStyle, DispatchPhase, Element, ElementId,
    Entity, FocusHandle, FontWeight, GlobalElementId, Hitbox, HitboxBehavior, Hsla,
    InspectorElementId, InteractiveElement as _, IntoElement, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, size, svg,
};

use crate::civil::{CivilDate, approximate_today, weekday_narrow_headers};
use crate::field::{
    DISABLED_OPACITY, FieldLook, MESSAGE_LINE_HEIGHT, field_foot, field_head, message_enter,
    paint_field_box,
};
use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
pub use style::DatePickerSize;
use style::{
    CARD_PAD, CARD_RADIUS, CELL_SIZE, DRIFT, DatePickerLook, DatePickerMetrics, ENTER_DURATION,
    ROW_GAP, VIEWPORT_MARGIN,
};

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DatePickerPinState {
    pub hovered: bool,
    pub focused: bool,
    pub open: bool,
}

type ChangeCb = Rc<dyn Fn(CivilDate, &mut Window, &mut App)>;
type DateDisabledFn = Rc<dyn Fn(CivilDate) -> bool>;

/// Single-day calendar picker styled to match [`crate::text_field::TextField`].
#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    value: Option<Option<CivilDate>>,
    default_value: Option<CivilDate>,
    min: Option<CivilDate>,
    max: Option<CivilDate>,
    is_date_disabled: Option<DateDisabledFn>,
    week_starts_on: u8,
    today: Option<CivilDate>,
    placeholder: SharedString,
    label: Option<SharedString>,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    optional: bool,
    size: DatePickerSize,
    disabled: bool,
    invalid: bool,
    default_open: bool,
    open: Option<bool>,
    inline: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeCb>,
    pin_state: Option<DatePickerPinState>,
    freeze_at: Option<Duration>,
}

struct DatePickerController {
    focus_handle: FocusHandle,
    day_focus: FocusHandle,
    initialized: bool,
    own_value: Option<CivilDate>,
    open: bool,
    open_since: Option<Instant>,
    view_month: CivilDate,
    focused_day: CivilDate,
    hovered: bool,
    hovered_nav: Option<i8>,
    hovered_day: Option<CivilDate>,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl DatePicker {
    /// Creates a new date picker.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_value: None,
            min: None,
            max: None,
            is_date_disabled: None,
            week_starts_on: 0,
            today: None,
            placeholder: SharedString::from("Pick a date"),
            label: None,
            hint: None,
            error: None,
            optional: false,
            size: DatePickerSize::Md,
            disabled: false,
            invalid: false,
            default_open: false,
            open: None,
            inline: false,
            width: None,
            accessibility_label: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    /// Controlled selected date (`Some(None)` explicitly clears).
    pub fn value(mut self, date: Option<CivilDate>) -> Self {
        self.value = Some(date);
        self
    }

    /// Initial selected date when uncontrolled.
    pub fn default_value(mut self, date: CivilDate) -> Self {
        self.default_value = Some(date);
        self
    }

    /// Earliest selectable day.
    pub fn min(mut self, min: CivilDate) -> Self {
        self.min = Some(min);
        self
    }

    /// Latest selectable day.
    pub fn max(mut self, max: CivilDate) -> Self {
        self.max = Some(max);
        self
    }

    /// Predicate disabling specific days (e.g., weekends).
    pub fn is_date_disabled(mut self, f: impl Fn(CivilDate) -> bool + 'static) -> Self {
        self.is_date_disabled = Some(Rc::new(f));
        self
    }

    /// First weekday column (`0` = Sunday … `6` = Saturday).
    pub fn week_starts_on(mut self, day: u8) -> Self {
        self.week_starts_on = day % 7;
        self
    }

    /// Reference "today" date shown with the dot marker.
    pub fn today(mut self, today: CivilDate) -> Self {
        self.today = Some(today);
        self
    }

    /// Placeholder text when no date is chosen.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Label above the field.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Supporting hint line below the field.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Error text below the field (also sets invalid styling).
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Shows `"Optional"` next to the label.
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    /// Field height & typography preset.
    pub fn size(mut self, size: DatePickerSize) -> Self {
        self.size = size;
        self
    }

    /// Disables the trigger.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Forces invalid styling without an error string.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Opens the calendar card on first render.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Controlled open state.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Renders popup inline within the host element bounds (for Compare captures).
    #[doc(hidden)]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Sets explicit outer width.
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Accessible name when no visible label is rendered.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Invoked when the user picks a day.
    pub fn on_change(mut self, f: impl Fn(CivilDate, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: DatePickerPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    #[doc(hidden)]
    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }

    fn is_blocked(&self, d: CivilDate) -> bool {
        if let Some(lo) = self.min
            && d < lo
        {
            return true;
        }
        if let Some(hi) = self.max
            && d > hi
        {
            return true;
        }
        self.is_date_disabled.as_ref().is_some_and(|f| f(d))
    }
}

fn step_month_allowed(
    month: CivilDate,
    dir: i32,
    min: Option<CivilDate>,
    max: Option<CivilDate>,
) -> bool {
    let target = month.start_of_month().add_months(dir);
    if dir < 0
        && let Some(lo) = min
    {
        return target.end_of_month() >= lo;
    }
    if dir > 0
        && let Some(hi) = max
    {
        return target.start_of_month() <= hi;
    }
    true
}

fn day_key(base: &ElementId, idx: usize) -> ElementId {
    (base.clone(), SharedString::from(format!("dpk-day-{idx}"))).into()
}

impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = DatePickerLook::from_theme(&theme);
        let field_look = FieldLook::from_theme(&theme);
        let metrics = DatePickerMetrics::for_size(self.size, &theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let today = self.today.unwrap_or_else(approximate_today);
        let max_eff = match (self.min, self.max) {
            (Some(lo), Some(hi)) if hi < lo => None,
            _ => self.max,
        };
        let initial_day = self
            .value
            .flatten()
            .or(self.default_value)
            .unwrap_or(today)
            .clamp(self.min, max_eff);
        let def_val = self.default_value;
        let def_open = self.default_open;

        let effective_invalid = self.invalid || self.error.as_ref().is_some_and(|e| !e.is_empty());
        let error_msg = self.error.clone().filter(|e| !e.is_empty());
        let message: Option<(bool, SharedString)> = if let Some(err) = &error_msg {
            Some((true, err.clone()))
        } else {
            self.hint.as_ref().map(|h| (false, h.clone()))
        };

        let ctrl_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| DatePickerController {
                focus_handle: cx.focus_handle().tab_stop(true),
                day_focus: cx.focus_handle().tab_stop(false),
                initialized: false,
                own_value: def_val,
                open: def_open,
                open_since: None,
                view_month: initial_day.start_of_month(),
                focused_day: initial_day,
                hovered: false,
                hovered_nav: None,
                hovered_day: None,
                last_message_key: None,
                message_since: None,
                trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            });

        let (
            trigger_focus,
            day_focus,
            own_val,
            state_open,
            open_since,
            view_month,
            focused_day,
            hovered,
            hovered_nav,
            hovered_day,
            msg_since,
            trigger_bounds,
        ) = ctrl_entity.update(cx, |ctrl, _| {
            if !ctrl.initialized {
                ctrl.own_value = def_val;
                ctrl.open = def_open;
                ctrl.view_month = initial_day.start_of_month();
                ctrl.focused_day = initial_day;
                ctrl.last_message_key = message.clone();
                ctrl.initialized = true;
            }
            if message != ctrl.last_message_key {
                ctrl.last_message_key = message.clone();
                if message.is_some() {
                    ctrl.message_since = Some(Instant::now());
                }
            }
            (
                ctrl.focus_handle.clone(),
                ctrl.day_focus.clone(),
                ctrl.own_value,
                ctrl.open,
                ctrl.open_since,
                ctrl.view_month,
                ctrl.focused_day,
                ctrl.hovered,
                ctrl.hovered_nav,
                ctrl.hovered_day,
                ctrl.message_since,
                ctrl.trigger_bounds.clone(),
            )
        });

        let is_controlled = self.value.is_some();
        let chosen = self.value.unwrap_or(own_val);
        let is_open = !self.disabled
            && (self.open.unwrap_or(state_open) || self.pin_state.is_some_and(|p| p.open));
        let trigger_hovered =
            !self.disabled && (hovered || self.pin_state.is_some_and(|p| p.hovered));
        let trigger_focused = !self.disabled
            && ((trigger_focus.is_focused(window) && window.last_input_was_keyboard())
                || self.pin_state.is_some_and(|p| p.focused));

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

        let chevron_rot = if frozen || reduce_motion {
            if is_open { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "chev"),
                if is_open { 1. } else { 0. },
                Transition::new(Duration::from_millis(240)).easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let (msg_opacity, msg_offset_y) = message_enter(msg_since, frozen, reduce_motion, window);
        let is_disabled = self.disabled;
        let dim = move |c: Hsla| {
            if is_disabled {
                c.opacity(DISABLED_OPACITY)
            } else {
                c
            }
        };

        let head = field_head(
            self.label.clone(),
            false,
            self.optional,
            &field_look,
            self.disabled,
            None,
        );
        let foot = field_foot(
            message.as_ref().map(|(_, m)| m.clone()),
            error_msg.is_some(),
            None,
            MESSAGE_LINE_HEIGHT,
            msg_opacity,
            msg_offset_y,
            &field_look,
            self.disabled,
        );

        let display_text = chosen
            .map(|d| SharedString::from(d.format_weekday_short_year()))
            .unwrap_or_else(|| self.placeholder.clone());
        let is_empty = chosen.is_none();

        let trig_look = field_look.clone();
        let trig_radius = metrics.radius;
        let trig_focus_ring = look.focus;
        let chev_col = dim(look.icon);
        let ctrl_trig_h = ctrl_entity.clone();
        let ctrl_trig_click = ctrl_entity.clone();
        let ctrl_trig_key = ctrl_entity.clone();

        let trigger = div()
            .id((self.id.clone(), "trigger"))
            .role(Role::ComboBox)
            .aria_expanded(is_open)
            .relative()
            .w_full()
            .h(metrics.height)
            .min_w_0()
            .pl(metrics.pad_x)
            .pr(metrics.pad_x - px(2.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(metrics.font_size)
            .text_color(if is_empty {
                dim(field_look.faint)
            } else {
                dim(field_look.ink)
            })
            .when(self.disabled, |d| d.cursor(CursorStyle::Arrow))
            .when(!self.disabled, |d| {
                d.track_focus(&trigger_focus)
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |over, _, cx| {
                        ctrl_trig_h.update(cx, |s, cx| {
                            if s.hovered != *over {
                                s.hovered = *over;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let base_day = chosen.unwrap_or(today).clamp(self.min, max_eff);
                        ctrl_trig_click.update(cx, |s, cx| {
                            s.open = !s.open;
                            if s.open {
                                s.open_since = Some(Instant::now());
                                s.focused_day = base_day;
                                s.view_month = base_day.start_of_month();
                                s.day_focus.focus(window, cx);
                            }
                            cx.notify();
                        });
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let key = ev.keystroke.key.as_str();
                        if !is_open && matches!(key, "down" | "up" | "enter" | "space") {
                            cx.stop_propagation();
                            let base_day = chosen.unwrap_or(today).clamp(self.min, max_eff);
                            ctrl_trig_key.update(cx, |s, cx| {
                                s.open = true;
                                s.open_since = Some(Instant::now());
                                s.focused_day = base_day;
                                s.view_month = base_day.start_of_month();
                                s.day_focus.focus(window, cx);
                                cx.notify();
                            });
                        } else if is_open && key == "escape" {
                            cx.stop_propagation();
                            ctrl_trig_key.update(cx, |s, cx| {
                                s.open = false;
                                s.focus_handle.focus(window, cx);
                                cx.notify();
                            });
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
                            is_disabled,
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
            .child(
                svg()
                    .path("icons/calendar.svg")
                    .size(px(16.))
                    .flex_none()
                    .text_color(dim(look.icon)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_features(paint::tabular_figures())
                    .child(display_text),
            )
            .child(
                div().size(px(16.)).flex_none().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint_chevron(bounds, chevron_rot, chev_col, window);
                        },
                    )
                    .size_full(),
                ),
            )
            .into_any_element();

        let popup = if is_open {
            let can_prev = step_month_allowed(view_month, -1, self.min, max_eff);
            let can_next = step_month_allowed(view_month, 1, self.min, max_eff);
            let weekdays = weekday_narrow_headers(self.week_starts_on);
            let month_weeks = crate::civil::month_grid_6x7(view_month, self.week_starts_on);

            let ctrl_prev_h = ctrl_entity.clone();
            let ctrl_prev_c = ctrl_entity.clone();
            let ctrl_next_h = ctrl_entity.clone();
            let ctrl_next_c = ctrl_entity.clone();
            let ctrl_grid_k = ctrl_entity.clone();
            let on_change = self.on_change.clone();
            let min_c = self.min;
            let max_c = max_eff;
            let dis_fn = self.is_date_disabled.clone();

            let nav_btn = |is_next: bool,
                           allowed: bool,
                           ctrl_h: Entity<DatePickerController>,
                           ctrl_c: Entity<DatePickerController>| {
                let hover_id = if is_next { 1i8 } else { -1i8 };
                let is_hov = allowed && hovered_nav == Some(hover_id);
                let col = if allowed {
                    if is_hov { look.ink } else { look.icon }
                } else {
                    look.icon.opacity(0.35)
                };
                div()
                    .id((self.id.clone(), if is_next { "next-m" } else { "prev-m" }))
                    .role(Role::Button)
                    .aria_label(if is_next {
                        "Next month"
                    } else {
                        "Previous month"
                    })
                    .size(px(30.))
                    .flex_none()
                    .rounded(px(9.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(is_hov, |d| d.bg(look.hover))
                    .when(allowed, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .on_hover(move |over, _, cx| {
                                ctrl_h.update(cx, |s, cx| {
                                    s.hovered_nav = if *over { Some(hover_id) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                ctrl_c.update(cx, |s, cx| {
                                    s.view_month = s
                                        .view_month
                                        .start_of_month()
                                        .add_months(if is_next { 1 } else { -1 });
                                    cx.notify();
                                });
                            })
                    })
                    .child(
                        div().size(px(16.)).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_nav_arrow(bounds, is_next, col, window);
                                },
                            )
                            .size_full(),
                        ),
                    )
            };

            let weekday_row = div()
                .flex()
                .items_center()
                .children(weekdays.into_iter().map(|wd| {
                    div()
                        .w(CELL_SIZE)
                        .h(px(26.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.subtle)
                        .child(wd)
                }));

            let mut week_rows = Vec::with_capacity(6);
            for (wi, week) in month_weeks.into_iter().enumerate() {
                let mut row_cells = Vec::with_capacity(7);
                for (di, d) in week.into_iter().enumerate() {
                    let slot_idx = wi * 7 + di;
                    let is_chosen = chosen == Some(d);
                    let is_today = d == today;
                    let is_outside = d.year != view_month.year || d.month != view_month.month;
                    let blocked = self.is_blocked(d);
                    let is_hov = !blocked && !is_chosen && hovered_day == Some(d);
                    let show_kbd_focus = day_focus.is_focused(window)
                        && window.last_input_was_keyboard()
                        && focused_day == d;

                    let fg = if is_chosen {
                        look.on_accent
                    } else if blocked {
                        look.faint
                    } else if is_outside {
                        look.subtle
                    } else {
                        look.ink
                    };
                    let focus_col = look.focus;
                    let ctrl_dh = ctrl_entity.clone();
                    let ctrl_dc = ctrl_entity.clone();
                    let cb_pick = self.on_change.clone();

                    row_cells.push(
                        div().size(CELL_SIZE).p(px(2.)).child(
                            div()
                                .id(day_key(&self.id, slot_idx))
                                .role(Role::Button)
                                .aria_label(SharedString::from(d.format_long()))
                                .aria_toggled(is_chosen.into())
                                .relative()
                                .size_full()
                                .rounded(px(9.))
                                .when(is_chosen, |el| el.bg(look.accent))
                                .when(is_hov, |el| el.bg(look.hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.5))
                                .font_weight(if is_chosen || is_today {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .font_features(paint::tabular_figures())
                                .text_color(fg)
                                .when(!blocked, |el| {
                                    el.cursor(CursorStyle::PointingHand)
                                        .on_hover(move |over, _, cx| {
                                            ctrl_dh.update(cx, |s, cx| {
                                                s.hovered_day = if *over { Some(d) } else { None };
                                                cx.notify();
                                            });
                                        })
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, window, cx| {
                                            ctrl_dc.update(cx, |s, cx| {
                                                if !is_controlled {
                                                    s.own_value = Some(d);
                                                }
                                                s.focused_day = d;
                                                s.open = false;
                                                s.focus_handle.focus(window, cx);
                                                cx.notify();
                                            });
                                            if let Some(cb) = &cb_pick {
                                                cb(d, window, cx);
                                            }
                                        })
                                })
                                .child(format!("{}", d.day))
                                .when(is_today, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .bottom(px(4.))
                                            .left_1_2()
                                            .ml(px(-1.5))
                                            .size(px(3.))
                                            .rounded(px(999.))
                                            .bg(fg.opacity(if is_chosen { 0.85 } else { 0.55 })),
                                    )
                                })
                                .when(show_kbd_focus, |el| {
                                    el.child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, window, _| {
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
                                            },
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                }),
                        ),
                    );
                }
                week_rows.push(div().flex().items_center().children(row_cells));
            }

            let card = div()
                .id((self.id.clone(), "panel"))
                .w(px(34. * 7. + 20.))
                .p(CARD_PAD)
                .rounded(CARD_RADIUS)
                .bg(look.card)
                .shadow(look.pop_shadows)
                .opacity(enter_t)
                .track_focus(&day_focus)
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let key = ev.keystroke.key.as_str();
                    let shift = ev.keystroke.modifiers.shift;
                    let cur = ctrl_grid_k.read(cx).focused_day;
                    let mut next = None;
                    match key {
                        "left" => next = Some(cur.add_days(-1)),
                        "right" => next = Some(cur.add_days(1)),
                        "up" => next = Some(cur.add_days(-7)),
                        "down" => next = Some(cur.add_days(7)),
                        "pageup" => next = Some(cur.add_months(if shift { -12 } else { -1 })),
                        "pagedown" => next = Some(cur.add_months(if shift { 12 } else { 1 })),
                        "escape" => {
                            cx.stop_propagation();
                            ctrl_grid_k.update(cx, |s, cx| {
                                s.open = false;
                                s.focus_handle.focus(window, cx);
                                cx.notify();
                            });
                            return;
                        }
                        "enter" | "space" => {
                            cx.stop_propagation();
                            let blocked = min_c.is_some_and(|lo| cur < lo)
                                || max_c.is_some_and(|hi| cur > hi)
                                || dis_fn.as_ref().is_some_and(|f| f(cur));
                            if !blocked {
                                ctrl_grid_k.update(cx, |s, cx| {
                                    if !is_controlled {
                                        s.own_value = Some(cur);
                                    }
                                    s.open = false;
                                    s.focus_handle.focus(window, cx);
                                    cx.notify();
                                });
                                if let Some(cb) = &on_change {
                                    cb(cur, window, cx);
                                }
                            }
                            return;
                        }
                        _ => {}
                    }
                    if let Some(d) = next {
                        cx.stop_propagation();
                        let clamped = d.clamp(min_c, max_c);
                        ctrl_grid_k.update(cx, |s, cx| {
                            s.focused_day = clamped;
                            s.view_month = clamped.start_of_month();
                            cx.notify();
                        });
                    }
                })
                .child(
                    div()
                        .h(px(30.))
                        .mb(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(nav_btn(false, can_prev, ctrl_prev_h, ctrl_prev_c))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_center()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.strong)
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(view_month.format_month_year()),
                        )
                        .child(nav_btn(true, can_next, ctrl_next_h, ctrl_next_c)),
                )
                .child(weekday_row)
                .children(week_rows)
                .into_any_element();

            Some(card)
        } else {
            None
        };

        let host = DatePickerHostElement {
            id: self.id.clone(),
            trigger,
            popup,
            inline: self.inline,
            enter_t,
            trigger_bounds,
            controller: ctrl_entity.clone(),
        };

        let ctrl_open = ctrl_entity;
        base::DatePicker::new((self.id.clone(), "base"), &trigger_focus)
            .open(is_open)
            .disabled(self.disabled)
            .on_open_change(move |next, window, cx| {
                ctrl_open.update(cx, |s, cx| {
                    s.open = next;
                    if next {
                        s.open_since = Some(Instant::now());
                    } else {
                        s.focus_handle.focus(window, cx);
                    }
                    cx.notify();
                });
            })
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(ROW_GAP)
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(dim(look.ink))
            .when_some(self.width, |d, w| d.w(w))
            .when(self.disabled, |d| d.opacity(DISABLED_OPACITY))
            .when_some(self.accessibility_label.or(self.label), |d, l| {
                d.aria_label(l)
            })
            .when_some(head, |d, h| d.child(h))
            .child(host)
            .when_some(foot, |d, f| d.child(f))
            .into_any_element()
    }
}

struct DatePickerHostElement {
    id: ElementId,
    trigger: AnyElement,
    popup: Option<AnyElement>,
    inline: bool,
    enter_t: f32,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    controller: Entity<DatePickerController>,
}

impl IntoElement for DatePickerHostElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct DatePickerHostPrepaint {
    trigger_hitbox: Hitbox,
    inline_popup: Option<AnyElement>,
}

impl Element for DatePickerHostElement {
    type RequestLayoutState = ();
    type PrepaintState = DatePickerHostPrepaint;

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
        (self.trigger.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> DatePickerHostPrepaint {
        self.trigger.prepaint(window, cx);
        self.trigger_bounds.set(bounds);
        let trigger_hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        let inline_popup = if let Some(pop) = self.popup.take() {
            let anchored = AnchoredDatePopup {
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

        DatePickerHostPrepaint {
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
        prepaint: &mut DatePickerHostPrepaint,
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

struct AnchoredDatePopup {
    id: ElementId,
    card: Option<AnyElement>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    enter_t: f32,
    inline: bool,
    controller: Entity<DatePickerController>,
}

impl IntoElement for AnchoredDatePopup {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct AnchoredDatePrepaint {
    card: AnyElement,
    popup_hitbox: Hitbox,
}

impl Element for AnchoredDatePopup {
    type RequestLayoutState = ();
    type PrepaintState = AnchoredDatePrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "dpk-pop-anchor").into())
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
    ) -> AnchoredDatePrepaint {
        let tb = self.trigger_bounds.get();
        let mut card = self.card.take().expect("card");
        let avail = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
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
            px(6.),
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
        AnchoredDatePrepaint { card, popup_hitbox }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut AnchoredDatePrepaint,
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

fn paint_chevron(bounds: Bounds<Pixels>, open_t: f32, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let flip = -1. + 2. * (1. - open_t);
    let p = |vx: f32, vy: f32| {
        let cy = 12. + (vy - 12.) * flip;
        point(bounds.origin.x + px(vx * s), bounds.origin.y + px(cy * s))
    };
    let mut b = PathBuilder::stroke(px(1.8 * s));
    b.move_to(p(6., 9.));
    b.line_to(p(12., 15.));
    b.line_to(p(18., 9.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_nav_arrow(bounds: Bounds<Pixels>, right: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.8 * s));
    if right {
        b.move_to(p(9., 6.));
        b.line_to(p(15., 12.));
        b.line_to(p(9., 18.));
    } else {
        b.move_to(p(15., 6.));
        b.line_to(p(9., 12.));
        b.line_to(p(15., 18.));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

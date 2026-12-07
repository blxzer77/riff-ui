//! riff-uiux `TimePicker`: editable time-of-day field with flexible time parsing (`930`,
//! `9:30 pm`, `21.30`), 12h/24h formatting, min/max & step-interval listbox with gliding
//! active highlight and drawn check mark.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::base::{LayoutDirection, Transition, transition};
use gpui_kit::{
    AnyElement, App, AppContext as _, AvailableSpace, Bounds, Context, Corners, CursorStyle,
    DispatchPhase, Element, ElementId, Entity, Focusable as _, FontWeight, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    LayoutId, MouseButton, MouseDownEvent, ParentElement as _, PathBuilder, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled, Subscription, Window, canvas, div,
    point, prelude::FluentBuilder as _, px, quad, size, svg,
};

use crate::field::{
    DISABLED_OPACITY, FieldLook, MESSAGE_LINE_HEIGHT, field_foot, field_head, message_enter,
    paint_field_box,
};
use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::tabular_figures;
use crate::theme::RiffTheme;
use style::{
    DRIFT, ENTER_DURATION, GLOW_DURATION, LIST_MAX_HEIGHT, LIST_MIN_WIDTH, LIST_PAD, LIST_RADIUS,
    OPTION_HEIGHT, OPTION_RADIUS, ROW_GAP, TimePickerLook, TimePickerMetrics, VIEWPORT_MARGIN,
};
pub use style::{HourCycle, TimePickerSize};

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimePickerPinState {
    pub hovered: bool,
    pub focused: bool,
    pub open: bool,
}

type ChangeCb = Rc<dyn Fn(Option<&str>, &mut Window, &mut App)>;

/// Editable combobox time-of-day picker styled to match [`crate::text_field::TextField`].
#[derive(IntoElement)]
pub struct TimePicker {
    id: ElementId,
    value: Option<Option<SharedString>>,
    default_value: Option<SharedString>,
    step: u16,
    min: Option<SharedString>,
    max: Option<SharedString>,
    hour_cycle: HourCycle,
    placeholder: Option<SharedString>,
    label: Option<SharedString>,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    optional: bool,
    size: TimePickerSize,
    disabled: bool,
    invalid: bool,
    default_open: bool,
    open: Option<bool>,
    inline: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeCb>,
    pin_state: Option<TimePickerPinState>,
    freeze_at: Option<Duration>,
}

struct TimePickerController {
    input: Entity<InputState>,
    _sub: Subscription,
    initialized: bool,
    controlled: bool,
    own_mins: Option<u16>,
    open: bool,
    open_since: Option<Instant>,
    active_idx: Option<usize>,
    hovered: bool,
    last_placeholder: SharedString,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    list_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    row_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
    times: Vec<u16>,
    hour_cycle: HourCycle,
    min_mins: Option<u16>,
    max_mins: Option<u16>,
    on_change: Option<ChangeCb>,
}

/// Parses `"HH:mm"` into minutes after midnight (`0..1440`).
pub fn parse_hhmm(s: &str) -> Option<u16> {
    let mut parts = s.trim().split(':');
    let h: u16 = parts.next()?.parse().ok()?;
    let m_part = parts.next()?;
    if m_part.len() < 2 {
        return None;
    }
    let m: u16 = m_part.get(..2)?.parse().ok()?;
    if h < 24 && m < 60 {
        Some(h * 60 + m)
    } else {
        None
    }
}

/// Formats minutes after midnight as `"HH:mm"`.
pub fn format_hhmm(mins: u16) -> String {
    let mins = mins.min(1439);
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

/// Formats minutes for display in either 12-hour or 24-hour cycle.
pub fn format_display_time(mins: u16, cycle: HourCycle) -> String {
    let h24 = (mins / 60) % 24;
    let m = mins % 60;
    match cycle {
        HourCycle::H24 => format!("{h24:02}:{m:02}"),
        HourCycle::H12 => {
            let period = if h24 >= 12 { "PM" } else { "AM" };
            let h12 = match h24 % 12 {
                0 => 12,
                v => v,
            };
            format!("{h12}:{m:02} {period}")
        }
    }
}

/// Flexible parser supporting `"9"`, `"930"`, `"9:30"`, `"9:30 pm"`, `"21.30"`, `"9h30"`.
pub fn parse_flexible_time(text: &str) -> Option<u16> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    let (body, period) = if let Some(rest) = t.strip_suffix("am") {
        (rest.trim(), Some(false))
    } else if let Some(rest) = t.strip_suffix("pm") {
        (rest.trim(), Some(true))
    } else if let Some(rest) = t.strip_suffix('a') {
        (rest.trim(), Some(false))
    } else if let Some(rest) = t.strip_suffix('p') {
        (rest.trim(), Some(true))
    } else {
        (t.as_str(), None)
    };

    let (h, m): (u16, u16) = if let Some((hs, ms)) = body.split_once([':', '.', 'h']) {
        let h = hs.trim().parse().ok()?;
        let m = ms.trim().parse().ok()?;
        (h, m)
    } else if body.len() >= 3 && body.len() <= 4 && body.bytes().all(|b| b.is_ascii_digit()) {
        let split = body.len() - 2;
        let h = body[..split].parse().ok()?;
        let m = body[split..].parse().ok()?;
        (h, m)
    } else if body.len() <= 2 && body.bytes().all(|b| b.is_ascii_digit()) {
        (body.parse().ok()?, 0)
    } else {
        return None;
    };

    if m > 59 {
        return None;
    }
    let h24 = match period {
        Some(is_pm) => {
            if !(1..=12).contains(&h) {
                return None;
            }
            (h % 12) + if is_pm { 12 } else { 0 }
        }
        None => {
            if h == 24 && m == 0 {
                0
            } else if h > 23 {
                return None;
            } else {
                h
            }
        }
    };
    Some(h24 * 60 + m)
}

fn generate_times(min_m: u16, max_m: u16, step: u16) -> Vec<u16> {
    let step = step.clamp(1, 240);
    let mut out = Vec::new();
    let mut cur = min_m;
    while cur <= max_m && out.len() < 1440 {
        out.push(cur);
        cur = match cur.checked_add(step) {
            Some(next) if next < 1440 => next,
            _ => break,
        };
    }
    out
}

impl TimePickerController {
    fn sync_input_text(&self, text: String, window: &mut Window, cx: &mut App) {
        self.input.update(cx, |inp, cx| {
            inp.set_value(text, window, cx);
        });
    }

    fn pick_index(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(&mins) = self.times.get(idx) {
            if !self.controlled {
                self.own_mins = Some(mins);
            }
            self.active_idx = Some(idx);
            self.open = false;
            self.sync_input_text(format_display_time(mins, self.hour_cycle), window, cx);
            let formatted = format_hhmm(mins);
            if let Some(cb) = &self.on_change {
                cb(Some(&formatted), window, cx);
            }
            cx.notify();
        }
    }

    fn settle_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.input.read(cx).value().to_string();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            let had = self.own_mins.is_some();
            if !self.controlled {
                self.own_mins = None;
            }
            self.sync_input_text(String::new(), window, cx);
            if had && let Some(cb) = &self.on_change {
                cb(None, window, cx);
            }
            return;
        }
        if let Some(parsed) = parse_flexible_time(trimmed) {
            let lo = self.min_mins.unwrap_or(0);
            let hi = self.max_mins.unwrap_or(1439);
            if parsed >= lo && parsed <= hi {
                if !self.controlled {
                    self.own_mins = Some(parsed);
                }
                self.sync_input_text(format_display_time(parsed, self.hour_cycle), window, cx);
                let formatted = format_hhmm(parsed);
                if let Some(cb) = &self.on_change {
                    cb(Some(&formatted), window, cx);
                }
                return;
            }
        }
        // Revert invalid or out-of-range text back to last good value.
        let revert = self
            .own_mins
            .map(|m| format_display_time(m, self.hour_cycle))
            .unwrap_or_default();
        self.sync_input_text(revert, window, cx);
    }
}

impl TimePicker {
    /// Creates a new time picker.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_value: None,
            step: 15,
            min: None,
            max: None,
            hour_cycle: HourCycle::H12,
            placeholder: None,
            label: None,
            hint: None,
            error: None,
            optional: false,
            size: TimePickerSize::Md,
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

    /// Controlled `"HH:mm"` value.
    pub fn value(mut self, value: Option<impl Into<SharedString>>) -> Self {
        self.value = Some(value.map(Into::into));
        self
    }

    /// Initial `"HH:mm"` value when uncontrolled.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    /// Minute step between list items (default `15`).
    pub fn step(mut self, minutes: u16) -> Self {
        self.step = minutes;
        self
    }

    /// Earliest selectable `"HH:mm"`.
    pub fn min(mut self, min: impl Into<SharedString>) -> Self {
        self.min = Some(min.into());
        self
    }

    /// Latest selectable `"HH:mm"`.
    pub fn max(mut self, max: impl Into<SharedString>) -> Self {
        self.max = Some(max.into());
        self
    }

    /// 12-hour or 24-hour display cycle.
    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.hour_cycle = cycle;
        self
    }

    /// Placeholder text when empty (defaults to `"9:00 AM"` or `"09:00"`).
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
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
    pub fn size(mut self, size: TimePickerSize) -> Self {
        self.size = size;
        self
    }

    /// Disables the field.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Forces invalid styling without an error string.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Opens the time list on first render.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Controlled open state.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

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

    /// Accessible label when no visible label is shown.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called with `Some("HH:mm")` or `None`.
    pub fn on_change(mut self, f: impl Fn(Option<&str>, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: TimePickerPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    #[doc(hidden)]
    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

fn opt_key(base: &ElementId, idx: usize) -> ElementId {
    (base.clone(), SharedString::from(format!("tpk-opt-{idx}"))).into()
}

impl RenderOnce for TimePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = TimePickerLook::from_theme(&theme);
        let field_look = FieldLook::from_theme(&theme);
        let metrics = TimePickerMetrics::for_size(self.size, &theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let min_mins = self.min.as_deref().and_then(parse_hhmm);
        let raw_max = self.max.as_deref().and_then(parse_hhmm);
        let max_mins = match (min_mins, raw_max) {
            (Some(lo), Some(hi)) if hi < lo => None,
            _ => raw_max,
        };
        let times = generate_times(min_mins.unwrap_or(0), max_mins.unwrap_or(1439), self.step);

        let default_mins = self.default_value.as_deref().and_then(parse_hhmm);
        let controlled_mins = self
            .value
            .as_ref()
            .map(|o| o.as_deref().and_then(parse_hhmm));
        let is_controlled = controlled_mins.is_some();

        let placeholder_str = self
            .placeholder
            .clone()
            .unwrap_or_else(|| SharedString::from(format_display_time(9 * 60, self.hour_cycle)));

        let effective_invalid = self.invalid || self.error.as_ref().is_some_and(|e| !e.is_empty());
        let error_msg = self.error.clone().filter(|e| !e.is_empty());
        let message: Option<(bool, SharedString)> = if let Some(err) = &error_msg {
            Some((true, err.clone()))
        } else {
            self.hint.as_ref().map(|h| (false, h.clone()))
        };

        let def_open = self.default_open;
        let hour_cycle = self.hour_cycle;

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx));
            let self_weak = cx.weak_entity();
            let sub = window.subscribe(
                &input,
                cx,
                move |inp, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => {
                        let txt = inp.read(cx).value().to_string();
                        if let Some(m) = parse_flexible_time(&txt) {
                            _ = self_weak.update(cx, |this: &mut TimePickerController, cx| {
                                if let Some(idx) = this.times.iter().position(|&t| t >= m) {
                                    this.active_idx = Some(idx);
                                    cx.notify();
                                }
                            });
                        }
                    }
                    InputEvent::PressEnter { .. } => {
                        _ = self_weak.update(cx, |this: &mut TimePickerController, cx| {
                            if this.open
                                && let Some(idx) = this.active_idx
                            {
                                this.pick_index(idx, window, cx);
                            } else {
                                this.settle_text(window, cx);
                            }
                        });
                    }
                    InputEvent::Blur => {
                        _ = self_weak.update(cx, |this, cx| {
                            this.settle_text(window, cx);
                            this.open = false;
                            cx.notify();
                        });
                    }
                    _ => {}
                },
            );
            TimePickerController {
                input,
                _sub: sub,
                initialized: false,
                controlled: is_controlled,
                own_mins: default_mins,
                open: def_open,
                open_since: None,
                active_idx: None,
                hovered: false,
                last_placeholder: SharedString::default(),
                last_message_key: None,
                message_since: None,
                trigger_bounds: Rc::new(Cell::new(Bounds::default())),
                list_bounds: Rc::new(Cell::new(None)),
                row_bounds: Rc::new(RefCell::new(Vec::new())),
                times: Vec::new(),
                hour_cycle,
                min_mins,
                max_mins,
                on_change: None,
            }
        });

        let on_change_cb = self.on_change.clone();
        let (
            input_entity,
            own_mins,
            state_open,
            open_since,
            active_idx_state,
            hovered,
            msg_since,
            trigger_bounds,
            list_bounds,
            row_bounds,
        ) = ctrl_entity.update(cx, |ctrl, cx| {
            ctrl.controlled = is_controlled;
            ctrl.hour_cycle = hour_cycle;
            ctrl.min_mins = min_mins;
            ctrl.max_mins = max_mins;
            ctrl.times = times.clone();
            ctrl.on_change = on_change_cb;

            if !ctrl.initialized {
                ctrl.own_mins = default_mins;
                ctrl.open = def_open;
                let init_m = controlled_mins.flatten().or(default_mins);
                let init_text = init_m
                    .map(|m| format_display_time(m, hour_cycle))
                    .unwrap_or_default();
                ctrl.input.update(cx, |inp, cx| {
                    inp.set_value(init_text, window, cx);
                });
                ctrl.active_idx = init_m.and_then(|m| times.iter().position(|&t| t == m));
                ctrl.last_message_key = message.clone();
                ctrl.initialized = true;
            }
            if message != ctrl.last_message_key {
                ctrl.last_message_key = message.clone();
                if message.is_some() {
                    ctrl.message_since = Some(Instant::now());
                }
            }
            ctrl.row_bounds.borrow_mut().resize(times.len(), None);
            (
                ctrl.input.clone(),
                ctrl.own_mins,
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

        let chosen_mins = controlled_mins.unwrap_or(own_mins);
        let is_open = !self.disabled
            && (self.open.unwrap_or(state_open) || self.pin_state.is_some_and(|p| p.open));
        let input_focus = input_entity.focus_handle(cx);
        let box_hovered = !self.disabled && (hovered || self.pin_state.is_some_and(|p| p.hovered));
        let box_focused = !self.disabled
            && (input_focus.is_focused(window) || self.pin_state.is_some_and(|p| p.focused));

        let is_disabled = self.disabled;
        let editor_mult = if is_disabled {
            DISABLED_OPACITY / 0.5
        } else {
            1.
        };
        let fg = field_look.ink.opacity(editor_mult);
        let editor_style = InputEditorStyle {
            foreground: fg,
            muted_foreground: field_look.faint.opacity(editor_mult),
            caret: fg,
            selection: look.focus.opacity(0.28),
            ..Default::default()
        };
        let a11y = InputAccessibility::new(Some(Role::ComboBox))
            .with_label(self.accessibility_label.clone().or(self.label.clone()))
            .with_placeholder((!placeholder_str.is_empty()).then(|| placeholder_str.clone()))
            .with_value_exposed(true);

        ctrl_entity.update(cx, |ctrl, cx| {
            let ph_changed = ctrl.last_placeholder != placeholder_str;
            if ph_changed {
                ctrl.last_placeholder = placeholder_str.clone();
            }
            ctrl.input.update(cx, |inp, cx| {
                inp.set_disabled(is_disabled, cx);
                if ph_changed {
                    inp.set_placeholder(placeholder_str.clone(), window, cx);
                }
                inp.set_editor_style(editor_style);
                inp.set_accessibility(a11y);
            });
        });

        let enter_t: f32 = if !is_open || frozen || reduce_motion {
            1.
        } else if let Some(since) = open_since {
            let p: f32 =
                (since.elapsed().as_secs_f32() / ENTER_DURATION.as_secs_f32()).clamp(0., 1.);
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
                (self.id.clone(), "tpk-chev"),
                if is_open { 1. } else { 0. },
                Transition::new(Duration::from_millis(240)).easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let (msg_opacity, msg_offset_y) = message_enter(msg_since, frozen, reduce_motion, window);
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

        let input_el = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .text_size(metrics.font_size)
            .line_height(px(20.))
            .font_features(tabular_figures())
            .text_color(fg)
            .child(Input::new(&input_entity));

        let box_look = field_look.clone();
        let box_radius = metrics.radius;
        let chev_col = dim(look.icon);
        let ctrl_bh = ctrl_entity.clone();
        let ctrl_bd = ctrl_entity.clone();
        let ctrl_bk = ctrl_entity.clone();
        let ctrl_tog = ctrl_entity.clone();
        let click_focus = input_focus.clone();
        let tog_focus = input_focus.clone();
        let times_k_len = times.len();

        let tog_hovered = !self.disabled && self.pin_state.is_some_and(|p| p.hovered);
        let tog_glow = look.glow;
        let tog_ink = dim(look.ink);

        let field_box = div()
            .id((self.id.clone(), "box"))
            .relative()
            .w_full()
            .h(metrics.height)
            .min_w_0()
            .pl(metrics.pad_x)
            .pr(metrics.pad_x - px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor(if self.disabled {
                CursorStyle::Arrow
            } else {
                CursorStyle::IBeam
            })
            .when(!self.disabled, |d| {
                d.on_hover(move |over, _, cx| {
                    ctrl_bh.update(cx, |s, cx| {
                        if s.hovered != *over {
                            s.hovered = *over;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    click_focus.focus(window, cx);
                    ctrl_bd.update(cx, |s, cx| {
                        if !s.open {
                            s.open = true;
                            s.open_since = Some(Instant::now());
                            cx.notify();
                        }
                    });
                })
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let key = ev.keystroke.key.as_str();
                    match key {
                        "down" | "up" if times_k_len > 0 => {
                            cx.stop_propagation();
                            let delta: isize = if key == "down" { 1 } else { -1 };
                            ctrl_bk.update(cx, |s, cx| {
                                if !s.open {
                                    s.open = true;
                                    s.open_since = Some(Instant::now());
                                    if s.active_idx.is_none() {
                                        s.active_idx = Some(0);
                                    }
                                } else {
                                    let cur = s.active_idx.unwrap_or(0) as isize;
                                    let next =
                                        (cur + delta).rem_euclid(times_k_len as isize) as usize;
                                    s.active_idx = Some(next);
                                }
                                cx.notify();
                            });
                        }
                        "pageup" | "pagedown" if times_k_len > 0 => {
                            cx.stop_propagation();
                            let jump = (60 / self.step.max(1)) as isize;
                            let delta = if key == "pagedown" { jump } else { -jump };
                            ctrl_bk.update(cx, |s, cx| {
                                let cur = s.active_idx.unwrap_or(0) as isize;
                                let next = cur
                                    .saturating_add(delta)
                                    .clamp(0, (times_k_len - 1) as isize)
                                    as usize;
                                s.active_idx = Some(next);
                                cx.notify();
                            });
                        }
                        "escape" => {
                            cx.stop_propagation();
                            ctrl_bk.update(cx, |s, cx| {
                                if s.open {
                                    s.open = false;
                                } else {
                                    let revert = s
                                        .own_mins
                                        .map(|m| format_display_time(m, s.hour_cycle))
                                        .unwrap_or_default();
                                    s.sync_input_text(revert, window, cx);
                                }
                                cx.notify();
                            });
                        }
                        _ => {}
                    }
                })
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint_field_box(
                            bounds,
                            box_radius,
                            &box_look,
                            is_disabled,
                            false,
                            effective_invalid,
                            box_focused || is_open,
                            box_hovered,
                            window,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                svg()
                    .path("icons/clock.svg")
                    .size(px(16.))
                    .flex_none()
                    .text_color(dim(look.icon)),
            )
            .child(input_el)
            .child(
                div()
                    .id((self.id.clone(), "toggle"))
                    .role(Role::Button)
                    .aria_label(if is_open { "Hide times" } else { "Show times" })
                    .size(px(26.))
                    .flex_none()
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(tog_hovered, |d| d.bg(tog_glow))
                    .when(!self.disabled, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(tog_glow).text_color(tog_ink))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                tog_focus.focus(window, cx);
                                ctrl_tog.update(cx, |s, cx| {
                                    s.open = !s.open;
                                    if s.open {
                                        s.open_since = Some(Instant::now());
                                    }
                                    cx.notify();
                                });
                            })
                    })
                    .child(
                        div().size(px(14.)).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    paint_chevron(bounds, chevron_rot, chev_col, window);
                                },
                            )
                            .size_full(),
                        ),
                    ),
            )
            .into_any_element();

        let popup = if is_open {
            let active_idx = active_idx_state
                .or_else(|| chosen_mins.and_then(|m| times.iter().position(|&t| t == m)));
            let (glow_top, glow_h, has_glow) = match (active_idx, list_bounds.get()) {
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
            let (anim_y, anim_h) = if !has_glow || frozen || reduce_motion {
                (glow_top, glow_h)
            } else {
                let y = transition(
                    (self.id.clone(), "tpk-glow-y"),
                    glow_top,
                    Transition::new(GLOW_DURATION).easing(theme.ease.clone()),
                    window,
                    cx,
                );
                let h = transition(
                    (self.id.clone(), "tpk-glow-h"),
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
                        (anim_y, anim_h)
                    } else if let (Some(idx), Some(lb)) = (active_idx, lb_paint.get()) {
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
                        point(bounds.left() + LIST_PAD, bounds.top() + px(gy)),
                        size(bounds.size.width - LIST_PAD * 2., px(gh)),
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

            let row_els = times.iter().enumerate().map(|(idx, &m)| {
                let selected = chosen_mins == Some(m);
                let rb_pre = row_bounds.clone();
                let ctrl_h = ctrl_entity.clone();
                let ctrl_c = ctrl_entity.clone();
                let check_col = look.ink;

                div()
                    .id(opt_key(&self.id, idx))
                    .role(Role::ListItem)
                    .relative()
                    .h(OPTION_HEIGHT)
                    .px(px(10.))
                    .rounded(OPTION_RADIUS)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor(CursorStyle::PointingHand)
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
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        ctrl_c.update(cx, |s, cx| {
                            s.pick_index(idx, window, cx);
                        });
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
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.5))
                            .font_weight(if selected {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .font_features(tabular_figures())
                            .text_color(look.ink)
                            .child(format_display_time(m, hour_cycle)),
                    )
                    .when(selected, |d| {
                        d.child(
                            div().size(px(16.)).flex_none().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        paint_check(bounds, check_col, window);
                                    },
                                )
                                .size_full(),
                            ),
                        )
                    })
            });

            let list_card = div()
                .id((self.id.clone(), "list"))
                .role(Role::List)
                .relative()
                .p(LIST_PAD)
                .max_h(LIST_MAX_HEIGHT)
                .overflow_y_scroll()
                .rounded(LIST_RADIUS)
                .bg(look.menu)
                .shadow(look.pop_shadows)
                .opacity(enter_t)
                .child(glow_layer)
                .children(row_els)
                .into_any_element();

            Some(list_card)
        } else {
            None
        };

        let host = TimePickerHostElement {
            id: self.id.clone(),
            field: field_box,
            popup,
            inline: self.inline,
            enter_t,
            trigger_bounds,
            controller: ctrl_entity,
        };

        div()
            .id(self.id)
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
            .when_some(head, |d, h| d.child(h))
            .child(host)
            .when_some(foot, |d, f| d.child(f))
            .into_any_element()
    }
}

struct TimePickerHostElement {
    id: ElementId,
    field: AnyElement,
    popup: Option<AnyElement>,
    inline: bool,
    enter_t: f32,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    controller: Entity<TimePickerController>,
}

impl IntoElement for TimePickerHostElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct TimePickerHostPrepaint {
    field_hitbox: Hitbox,
    inline_popup: Option<AnyElement>,
}

impl Element for TimePickerHostElement {
    type RequestLayoutState = ();
    type PrepaintState = TimePickerHostPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "tpk-host").into())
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
        (self.field.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> TimePickerHostPrepaint {
        self.field.prepaint(window, cx);
        self.trigger_bounds.set(bounds);
        let field_hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        let inline_popup = if let Some(pop) = self.popup.take() {
            let anchored = AnchoredTimePopup {
                id: self.id.clone(),
                list: Some(pop),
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

        TimePickerHostPrepaint {
            field_hitbox,
            inline_popup,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut TimePickerHostPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.field.paint(window, cx);
        if let Some(mut pop) = prepaint.inline_popup.take() {
            pop.paint(window, cx);
            return;
        }
        let field_hb = prepaint.field_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || ev.button != MouseButton::Left {
                return;
            }
            if ctrl.read(cx).open && !field_hb.is_hovered(window) {
                ctrl.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            }
        });
    }
}

struct AnchoredTimePopup {
    id: ElementId,
    list: Option<AnyElement>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    enter_t: f32,
    inline: bool,
    controller: Entity<TimePickerController>,
}

impl IntoElement for AnchoredTimePopup {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct AnchoredTimePrepaint {
    list: AnyElement,
    popup_hitbox: Hitbox,
}

impl Element for AnchoredTimePopup {
    type RequestLayoutState = ();
    type PrepaintState = AnchoredTimePrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "tpk-pop-anchor").into())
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
    ) -> AnchoredTimePrepaint {
        let tb = self.trigger_bounds.get();
        let target_w = tb.size.width.max(LIST_MIN_WIDTH);
        let mut list = div()
            .w(target_w)
            .child(self.list.take().expect("list"))
            .into_any_element();
        let avail = size(
            AvailableSpace::Definite(target_w),
            AvailableSpace::MinContent,
        );
        let popup_size = list.layout_as_root(avail, window, cx);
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
        list.prepaint_at(origin, window, cx);
        let popup_hitbox =
            window.insert_hitbox(Bounds::new(origin, popup_size), HitboxBehavior::BlockMouse);
        AnchoredTimePrepaint { list, popup_hitbox }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut AnchoredTimePrepaint,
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
        prepaint.list.paint(window, cx);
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

fn paint_check(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2.0 * s));
    b.move_to(p(5., 14.));
    b.line_to(p(8.5, 17.5));
    b.line_to(p(19., 6.5));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

//! riff-uiux `NumberInput`: numeric stepper field with prefix/unit affixes, locale grouping
//! & decimal/percent formatting, grid-snapped `−`/`+` buttons with hold-to-repeat, and
//! keyboard `Up`/`Down`/`PageUp`/`PageDown`/`Home`/`End` stepping, backed by `gpui_base::input`.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::base::{Transition, transition};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle,
    Focusable as _, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseUpEvent, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, Task, TextRun, Window, canvas, div,
    font, point, prelude::FluentBuilder as _, px, svg,
};

use crate::field::{
    DISABLED_OPACITY, FieldLook, MESSAGE_LINE_HEIGHT, field_foot, field_head, message_enter,
    nudge_offset, paint_field_box,
};
use crate::paint::{self, Scale, format_grouped};
use crate::theme::RiffTheme;
pub use style::NumberInputSize;
use style::{
    AFFIX_ICON_SIZE, BOX_GAP, NumberLook, NumberMetrics, PRESS_SCALE, REPEAT_INITIAL_DELAY,
    REPEAT_INTERVAL, ROW_GAP, STEP_DISABLED_OPACITY, STEP_ICON_SIZE, STEP_PRESS_DURATION,
};

/// Prefix content shown before the numeric value (`"$"` or a 16px SVG icon).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumberInputPrefix {
    Text(SharedString),
    Icon(SharedString),
}

impl From<&'static str> for NumberInputPrefix {
    fn from(value: &'static str) -> Self {
        Self::Text(value.into())
    }
}

impl From<String> for NumberInputPrefix {
    fn from(value: String) -> Self {
        Self::Text(value.into())
    }
}

impl From<SharedString> for NumberInputPrefix {
    fn from(value: SharedString) -> Self {
        Self::Text(value)
    }
}

impl NumberInputPrefix {
    pub fn icon(path: impl Into<SharedString>) -> Self {
        Self::Icon(path.into())
    }
}

/// Number formatting options matching `Intl.NumberFormatOptions` subsets used by `NumberInput`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NumberFormatOptions {
    pub min_fraction_digits: Option<usize>,
    pub max_fraction_digits: Option<usize>,
    pub percent: bool,
    pub use_grouping: bool,
}

impl NumberFormatOptions {
    pub fn decimals(min: usize, max: usize) -> Self {
        Self {
            min_fraction_digits: Some(min),
            max_fraction_digits: Some(max),
            percent: false,
            use_grouping: true,
        }
    }

    pub fn percent() -> Self {
        Self {
            min_fraction_digits: Some(0),
            max_fraction_digits: Some(2),
            percent: true,
            use_grouping: true,
        }
    }
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NumberInputPinState {
    pub hovered: bool,
    pub focused: bool,
    pub minus_hovered: bool,
    pub plus_hovered: bool,
}

type ValueChangeHandler = Rc<dyn Fn(Option<f64>, &mut Window, &mut App) + 'static>;

/// Numeric input matching `riff-uiux`'s `NumberInput`.
#[derive(IntoElement)]
pub struct NumberInput {
    id: ElementId,
    value: Option<Option<f64>>,
    default_value: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    step: f64,
    large_step: Option<f64>,
    unit: Option<SharedString>,
    prefix: Option<NumberInputPrefix>,
    format: NumberFormatOptions,
    label: Option<SharedString>,
    optional: bool,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    invalid: bool,
    size: NumberInputSize,
    placeholder: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_value_change: Option<ValueChangeHandler>,
    pin_state: Option<NumberInputPinState>,
    freeze_at: Option<Duration>,
}

impl NumberInput {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_value: None,
            min: None,
            max: None,
            step: 1.0,
            large_step: None,
            unit: None,
            prefix: None,
            format: NumberFormatOptions {
                min_fraction_digits: None,
                max_fraction_digits: None,
                percent: false,
                use_grouping: true,
            },
            label: None,
            optional: false,
            hint: None,
            error: None,
            invalid: false,
            size: NumberInputSize::Md,
            placeholder: None,
            disabled: false,
            read_only: false,
            width: None,
            accessibility_label: None,
            on_value_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn value(mut self, value: Option<f64>) -> Self {
        self.value = Some(value);
        self
    }

    pub fn default_value(mut self, value: f64) -> Self {
        self.default_value = Some(value);
        self
    }

    pub fn min(mut self, min: f64) -> Self {
        self.min = Some(min);
        self
    }

    pub fn max(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        if step > 0. && step.is_finite() {
            self.step = step;
        }
        self
    }

    pub fn large_step(mut self, large_step: f64) -> Self {
        if large_step > 0. && large_step.is_finite() {
            self.large_step = Some(large_step);
        }
        self
    }

    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        let u = unit.into();
        self.unit = (!u.is_empty()).then_some(u);
        self
    }

    pub fn prefix(mut self, prefix: impl Into<NumberInputPrefix>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    pub fn format(mut self, format: NumberFormatOptions) -> Self {
        self.format = format;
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

    pub fn size(mut self, size: NumberInputSize) -> Self {
        self.size = size;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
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

    pub fn on_value_change(
        mut self,
        handler: impl Fn(Option<f64>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: NumberInputPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

pub(crate) fn step_precision(step: f64) -> usize {
    let s = format!("{step}");
    s.split_once('.')
        .map_or(0, |(_, dec)| dec.trim_end_matches('0').len())
}

pub(crate) fn round_to_step(value: f64, step: f64) -> f64 {
    let decimals = step_precision(step);
    let factor = 10_f64.powi(decimals as i32);
    (value * factor).round() / factor
}

pub(crate) fn nudge_value(
    current: Option<f64>,
    dir: i32,
    by: f64,
    step: f64,
    min: Option<f64>,
    max: Option<f64>,
) -> f64 {
    let lo = min.unwrap_or(f64::NEG_INFINITY);
    let hi = max.unwrap_or(f64::INFINITY);
    let clamp = |v: f64| v.clamp(lo, hi);
    let origin = if lo.is_finite() { lo } else { 0. };

    match current {
        None => clamp(origin),
        Some(base) => {
            if (by - step).abs() > 1e-12 {
                let raw = origin + ((base + f64::from(dir) * by - origin) / step).round() * step;
                clamp(round_to_step(raw, step))
            } else {
                let k = (base - origin) / by;
                let snapped = if dir > 0 {
                    (k + 1e-9).floor() + 1.0
                } else {
                    (k - 1e-9).ceil() - 1.0
                };
                clamp(round_to_step(origin + snapped * by, by))
            }
        }
    }
}

pub(crate) fn format_number(value: f64, fmt: NumberFormatOptions) -> String {
    let display = if fmt.percent { value * 100. } else { value };
    let min_d = fmt.min_fraction_digits.unwrap_or(0);
    let max_d = fmt
        .max_fraction_digits
        .unwrap_or(if min_d > 0 { min_d } else { 3 });
    let formatted = format!("{display:.prec$}", prec = max_d);
    let (neg, unsigned) = if let Some(rest) = formatted.strip_prefix('-') {
        (true, rest)
    } else {
        (false, formatted.as_str())
    };
    let (int_part, frac_part) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let mut trimmed_frac = frac_part.trim_end_matches('0').to_owned();
    while trimmed_frac.len() < min_d {
        trimmed_frac.push('0');
    }
    let grouped_int = if fmt.use_grouping {
        let n: u64 = int_part.parse().unwrap_or(0);
        format_grouped(n)
    } else {
        int_part.to_owned()
    };
    let sign = if neg && (grouped_int != "0" || !trimmed_frac.is_empty()) {
        "-"
    } else {
        ""
    };
    let pct = if fmt.percent { "%" } else { "" };
    if trimmed_frac.is_empty() {
        format!("{sign}{grouped_int}{pct}")
    } else {
        format!("{sign}{grouped_int}.{trimmed_frac}{pct}")
    }
}

pub(crate) fn parse_number(raw: &str, percent: bool) -> Result<Option<f64>, ()> {
    let compact: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',' && *c != '\u{00a0}')
        .collect();
    if compact.is_empty() {
        return Ok(None);
    }
    let neg = compact.starts_with('-')
        || compact.starts_with('−')
        || compact.ends_with('-')
        || (compact.starts_with('(') && compact.ends_with(')'));
    let digits: String = compact
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if digits.is_empty() || digits == "." || digits.matches('.').count() > 1 {
        return Err(());
    }
    let parsed: f64 = digits.parse().map_err(|_| ())?;
    if !parsed.is_finite() {
        return Err(());
    }
    let signed = if neg { -parsed } else { parsed };
    Ok(Some(if percent { signed / 100. } else { signed }))
}

struct NumberController {
    input: Entity<InputState>,
    minus_focus: FocusHandle,
    plus_focus: FocusHandle,
    initialized: bool,
    controlled: bool,
    own_num: Option<f64>,
    editing: bool,
    min: Option<f64>,
    max: Option<f64>,
    step: f64,
    large_step: f64,
    format: NumberFormatOptions,
    disabled: bool,
    read_only: bool,
    hovered: bool,
    minus_hovered: bool,
    plus_hovered: bool,
    minus_active: bool,
    plus_active: bool,
    repeat_task: Option<Task<()>>,
    was_invalid: bool,
    nudge_since: Option<Instant>,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
    suppress_change: Rc<Cell<bool>>,
    last_placeholder: SharedString,
    on_value_change: Option<ValueChangeHandler>,
    _sub: Subscription,
}

impl NumberController {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let suppress = Rc::new(Cell::new(false));
        let suppress_c = suppress.clone();
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    if suppress_c.replace(false) {
                        return;
                    }
                    this.editing = true;
                    cx.notify();
                }
                InputEvent::Blur => {
                    this.commit(window, cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.commit(window, cx);
                    cx.notify();
                }
                InputEvent::Focus => {
                    cx.notify();
                }
            },
        );
        Self {
            input,
            minus_focus: cx.focus_handle().tab_stop(true),
            plus_focus: cx.focus_handle().tab_stop(true),
            initialized: false,
            controlled: false,
            own_num: None,
            editing: false,
            min: None,
            max: None,
            step: 1.,
            large_step: 10.,
            format: NumberFormatOptions::default(),
            disabled: false,
            read_only: false,
            hovered: false,
            minus_hovered: false,
            plus_hovered: false,
            minus_active: false,
            plus_active: false,
            repeat_task: None,
            was_invalid: false,
            nudge_since: None,
            last_message_key: None,
            message_since: None,
            suppress_change: suppress,
            last_placeholder: SharedString::default(),
            on_value_change: None,
            _sub: sub,
        }
    }

    fn current_num(&self, prop_value: Option<Option<f64>>) -> Option<f64> {
        prop_value.unwrap_or(self.own_num).filter(|v| v.is_finite())
    }

    fn set_text_silent(&self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| {
            s.set_value(text, window, cx);
        });
        self.suppress_change.set(false);
    }

    fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        self.editing = false;
        let raw = self.input.read(cx).value().to_string();
        match parse_number(&raw, self.format.percent) {
            Ok(None) => {
                if !self.controlled {
                    self.own_num = None;
                }
                self.set_text_silent(String::new(), window, cx);
                if let Some(cb) = &self.on_value_change {
                    cb(None, window, cx);
                }
            }
            Ok(Some(v)) => {
                let lo = self.min.unwrap_or(f64::NEG_INFINITY);
                let hi = self.max.unwrap_or(f64::INFINITY);
                let clamped = round_to_step(v, self.step).clamp(lo, hi);
                let prev = self.own_num;
                if !self.controlled {
                    self.own_num = Some(clamped);
                }
                self.set_text_silent(format_number(clamped, self.format), window, cx);
                if prev != Some(clamped)
                    && let Some(cb) = &self.on_value_change
                {
                    cb(Some(clamped), window, cx);
                }
            }
            Err(()) => {
                let restored = self
                    .own_num
                    .map(|n| format_number(n, self.format))
                    .unwrap_or_default();
                self.set_text_silent(restored, window, cx);
            }
        }
    }

    fn nudge(&mut self, dir: i32, by: f64, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.read_only {
            return;
        }
        let base = if self.editing {
            parse_number(&self.input.read(cx).value(), self.format.percent)
                .ok()
                .flatten()
                .or(self.own_num)
        } else {
            self.own_num
        };
        let next = nudge_value(base, dir, by, self.step, self.min, self.max);
        let changed = self.own_num != Some(next) || self.editing;
        self.editing = false;
        if !self.controlled {
            self.own_num = Some(next);
        }
        self.set_text_silent(format_number(next, self.format), window, cx);
        if changed && let Some(cb) = &self.on_value_change {
            cb(Some(next), window, cx);
        }
        cx.notify();
    }

    fn start_repeat(&mut self, dir: i32, window: &mut Window, cx: &mut Context<Self>) {
        self.nudge(dir, self.step, window, cx);
        let win_handle = window.window_handle();
        let step_val = self.step;
        let task = cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(REPEAT_INITIAL_DELAY).await;
            loop {
                let cont = weak
                    .update(cx, |this, _| {
                        let still = if dir < 0 {
                            this.minus_active
                        } else {
                            this.plus_active
                        };
                        still && !this.disabled && !this.read_only
                    })
                    .unwrap_or(false);
                if !cont {
                    break;
                }
                _ = win_handle.update(cx, |_, window, app_cx| {
                    _ = weak.update(app_cx, |this, cx| {
                        this.nudge(dir, step_val, window, cx);
                    });
                });
                cx.background_executor().timer(REPEAT_INTERVAL).await;
            }
        });
        self.repeat_task = Some(task);
    }
}

impl RenderOnce for NumberInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let field_look = FieldLook::from_theme(&theme);
        let look = NumberLook::from_theme(&theme);
        let metrics = NumberMetrics::for_size(self.size, theme.radius.as_f32());
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            NumberController::new(window, cx)
        });

        let effective_invalid = self.invalid || self.error.is_some();
        let message: Option<(bool, SharedString)> = if let Some(err) = &self.error {
            Some((true, err.clone()))
        } else {
            self.hint.as_ref().map(|h| (false, h.clone()))
        };

        let large_step = self.large_step.unwrap_or(self.step * 10.);
        let placeholder_str = self.placeholder.clone().unwrap_or_default();
        let is_controlled = self.value.is_some();

        let (
            input_entity,
            minus_focus,
            plus_focus,
            displayed_num,
            hovered,
            minus_hovered,
            plus_hovered,
            minus_active,
            plus_active,
            nudge_since,
            message_since,
        ) = ctrl_entity.update(cx, |ctrl, cx| {
            ctrl.controlled = is_controlled;
            ctrl.min = self.min;
            ctrl.max = self.max;
            ctrl.step = self.step;
            ctrl.large_step = large_step;
            ctrl.format = self.format;
            ctrl.disabled = self.disabled;
            ctrl.read_only = self.read_only;
            ctrl.on_value_change = self.on_value_change.clone();

            if !ctrl.initialized {
                let initial = self.value.unwrap_or(self.default_value);
                ctrl.own_num = initial;
                ctrl.initialized = true;
                ctrl.was_invalid = effective_invalid;
                ctrl.last_message_key = message.clone();
                if let Some(n) = initial {
                    let s = format_number(n, self.format);
                    ctrl.input.update(cx, |inp, cx| {
                        inp.set_value(s, window, cx);
                    });
                }
            } else {
                if let Some(prop_v) = self.value
                    && !ctrl.editing
                    && prop_v != ctrl.own_num
                {
                    ctrl.own_num = prop_v;
                    let text = prop_v
                        .map(|n| format_number(n, self.format))
                        .unwrap_or_default();
                    ctrl.set_text_silent(text, window, cx);
                }
                if effective_invalid && !ctrl.was_invalid {
                    ctrl.nudge_since = Some(Instant::now());
                }
                ctrl.was_invalid = effective_invalid;
                if message != ctrl.last_message_key && message.is_some() {
                    ctrl.message_since = Some(Instant::now());
                }
                ctrl.last_message_key = message.clone();
            }

            if ctrl.last_placeholder != placeholder_str {
                ctrl.last_placeholder = placeholder_str.clone();
                ctrl.input.update(cx, |inp, cx| {
                    inp.set_placeholder(placeholder_str.clone(), window, cx);
                });
            }

            ctrl.input.update(cx, |inp, cx| {
                inp.set_disabled(self.disabled, cx);
                inp.set_readonly(self.read_only, cx);
            });

            (
                ctrl.input.clone(),
                ctrl.minus_focus.clone(),
                ctrl.plus_focus.clone(),
                ctrl.current_num(self.value),
                ctrl.hovered,
                ctrl.minus_hovered,
                ctrl.plus_hovered,
                ctrl.minus_active,
                ctrl.plus_active,
                ctrl.nudge_since,
                ctrl.message_since,
            )
        });

        let input_focus = input_entity.focus_handle(cx);
        let box_hovered = !self.disabled && (hovered || self.pin_state.is_some_and(|p| p.hovered));
        let box_focused = !self.disabled
            && (input_focus.is_focused(window) || self.pin_state.is_some_and(|p| p.focused));

        let at_min = self
            .min
            .is_some_and(|lo| displayed_num.is_some_and(|n| n <= lo));
        let at_max = self
            .max
            .is_some_and(|hi| displayed_num.is_some_and(|n| n >= hi));
        let minus_dis = self.disabled || self.read_only || at_min;
        let plus_dis = self.disabled || self.read_only || at_max;

        let dx = nudge_offset(nudge_since, frozen, reduce_motion, window);
        let (msg_opacity, msg_offset_y) =
            message_enter(message_since, frozen, reduce_motion, window);

        let dim = |c: Hsla| {
            if self.disabled {
                c.opacity(DISABLED_OPACITY)
            } else {
                c
            }
        };
        let editor_mult = if self.disabled {
            DISABLED_OPACITY / 0.5
        } else {
            1.
        };
        let fg = field_look.ink.opacity(editor_mult);
        let editor_style = InputEditorStyle {
            foreground: fg,
            muted_foreground: field_look.faint.opacity(editor_mult),
            caret: fg,
            selection: field_look.focus.opacity(0.28),
            ..Default::default()
        };
        let a11y = InputAccessibility::new(Some(Role::TextInput))
            .with_label(self.accessibility_label.or(self.label.clone()))
            .with_placeholder((!placeholder_str.is_empty()).then(|| placeholder_str.clone()))
            .with_value_exposed(true);
        ctrl_entity.update(cx, |ctrl, cx| {
            ctrl.input.update(cx, |inp, _| {
                inp.set_editor_style(editor_style);
                inp.set_accessibility(a11y);
            });
        });

        let cur_text = input_entity.read(cx).value();
        let shown_len_text = if cur_text.is_empty() {
            placeholder_str
        } else {
            cur_text
        };
        let unit_present = self.unit.is_some();
        let input_width = if unit_present {
            let mut f = font(theme.font_family.clone());
            f.features = paint::tabular_figures();
            let run = TextRun {
                len: shown_len_text.len(),
                font: f,
                color: field_look.ink,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(
                shown_len_text.clone(),
                metrics.font_size,
                &[run],
                None,
            );
            Some((shaped.width + px(1.)).max(px(14.)))
        } else {
            None
        };

        let mut input_el = div()
            .h_full()
            .flex()
            .items_center()
            .text_size(metrics.font_size)
            .line_height(px(20.))
            .text_color(fg)
            .font_features(paint::tabular_figures())
            .child(Input::new(&input_entity));

        if let Some(w) = input_width {
            input_el = input_el.w(w).flex_initial().min_w(px(14.));
        } else {
            input_el = input_el.flex_1().min_w(px(14.));
        }

        let box_look = field_look.clone();
        let box_radius = metrics.radius;
        let box_disabled = self.disabled;
        let box_readonly = self.read_only;

        let mut step_btn = |is_plus: bool,
                            fh: FocusHandle,
                            btn_hovered: bool,
                            btn_active: bool,
                            btn_disabled: bool| {
            let m_hovered = !btn_disabled
                && (btn_hovered
                    || self.pin_state.is_some_and(|p| {
                        if is_plus {
                            p.plus_hovered
                        } else {
                            p.minus_hovered
                        }
                    }));
            let m_focused =
                !btn_disabled && fh.is_focused(window) && window.last_input_was_keyboard();
            let press_scale = if frozen || reduce_motion {
                if btn_active && !btn_disabled {
                    PRESS_SCALE
                } else {
                    1.
                }
            } else {
                transition(
                    (self.id.clone(), if is_plus { "plus-s" } else { "minus-s" }),
                    if btn_active && !btn_disabled {
                        PRESS_SCALE
                    } else {
                        1.
                    },
                    Transition::new(STEP_PRESS_DURATION).easing(theme.ease.clone()),
                    window,
                    cx,
                )
            };
            let bg = if btn_active && !btn_disabled {
                dim(look.press)
            } else if m_hovered {
                dim(field_look.wash)
            } else {
                Hsla::transparent_black()
            };
            let fg = if m_hovered || (btn_active && !btn_disabled) {
                dim(field_look.ink)
            } else {
                dim(field_look.muted)
            };
            let focus_col = field_look.focus;
            let ctrl_h = ctrl_entity.clone();
            let ctrl_d = ctrl_entity.clone();
            let ctrl_u = ctrl_entity.clone();
            let dir = if is_plus { 1 } else { -1 };

            div()
                .id((self.id.clone(), if is_plus { "plus" } else { "minus" }))
                .role(Role::Button)
                .aria_label(if is_plus { "Increase" } else { "Decrease" })
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(metrics.btn_size)
                .rounded(metrics.btn_radius)
                .bg(bg)
                .when(btn_disabled && !self.disabled, |d| {
                    d.opacity(STEP_DISABLED_OPACITY)
                })
                .when(!btn_disabled, |d| {
                    d.cursor(CursorStyle::PointingHand)
                        .track_focus(&fh.tab_stop(false))
                        .on_hover(move |over, _, cx| {
                            ctrl_h.update(cx, |s, cx| {
                                let slot = if is_plus {
                                    &mut s.plus_hovered
                                } else {
                                    &mut s.minus_hovered
                                };
                                if *slot != *over {
                                    *slot = *over;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            cx.stop_propagation();
                            ctrl_d.update(cx, |s, cx| {
                                if is_plus {
                                    s.plus_active = true;
                                } else {
                                    s.minus_active = true;
                                }
                                s.start_repeat(dir, window, cx);
                            });
                        })
                        .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                            ctrl_u.update(cx, |s, cx| {
                                if is_plus {
                                    s.plus_active = false;
                                } else {
                                    s.minus_active = false;
                                }
                                s.repeat_task = None;
                                cx.notify();
                            });
                        })
                })
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            if m_focused {
                                let ring = bounds.dilate(px(-2.));
                                window.paint_quad(gpui_kit::quad(
                                    ring,
                                    gpui_kit::Corners::all(
                                        (metrics.btn_radius - px(2.)).max(px(0.)),
                                    ),
                                    Hsla::transparent_black(),
                                    gpui_kit::Edges::all(px(2.)),
                                    focus_col,
                                    gpui_kit::BorderStyle::Solid,
                                ));
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(
                    div().size(STEP_ICON_SIZE).child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let sc = Scale {
                                    center: bounds.center(),
                                    factor: press_scale,
                                };
                                paint_step_glyph(sc.bounds(bounds), is_plus, fg, window);
                            },
                        )
                        .size_full(),
                    ),
                )
        };

        let head_focus = input_focus.clone();
        let head = field_head(
            self.label,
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

        let ctrl_box_h = ctrl_entity.clone();
        let ctrl_box_k = ctrl_entity.clone();
        let ctrl_box_up = ctrl_entity.clone();
        let click_focus = input_focus.clone();

        let input_box = div()
            .id((self.id.clone(), "nmi-box"))
            .relative()
            .w_full()
            .min_w_0()
            .h(metrics.height)
            .pl(metrics.pad_left)
            .pr(metrics.pad_right)
            .flex()
            .items_center()
            .gap(BOX_GAP)
            .when(self.disabled, |d| d.cursor(CursorStyle::Arrow))
            .when(!self.disabled && self.read_only, |d| {
                d.cursor(CursorStyle::Arrow)
            })
            .when(!self.disabled && !self.read_only, |d| {
                d.cursor(CursorStyle::IBeam)
                    .on_hover(move |over, _, cx| {
                        ctrl_box_h.update(cx, |s, cx| {
                            if s.hovered != *over {
                                s.hovered = *over;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        click_focus.focus(window, cx);
                    })
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if self.disabled || self.read_only {
                    return;
                }
                match ev.keystroke.key.as_str() {
                    "up" => {
                        cx.stop_propagation();
                        ctrl_box_k.update(cx, |s, cx| s.nudge(1, s.step, window, cx));
                    }
                    "down" => {
                        cx.stop_propagation();
                        ctrl_box_k.update(cx, |s, cx| s.nudge(-1, s.step, window, cx));
                    }
                    "pageup" => {
                        cx.stop_propagation();
                        ctrl_box_k.update(cx, |s, cx| s.nudge(1, s.large_step, window, cx));
                    }
                    "pagedown" => {
                        cx.stop_propagation();
                        ctrl_box_k.update(cx, |s, cx| s.nudge(-1, s.large_step, window, cx));
                    }
                    "home" => {
                        if let Some(lo) = self.min {
                            cx.stop_propagation();
                            ctrl_box_k.update(cx, |s, cx| {
                                s.editing = false;
                                if !s.controlled {
                                    s.own_num = Some(lo);
                                }
                                s.set_text_silent(format_number(lo, s.format), window, cx);
                                if let Some(cb) = &s.on_value_change {
                                    cb(Some(lo), window, cx);
                                }
                                cx.notify();
                            });
                        }
                    }
                    "end" => {
                        if let Some(hi) = self.max {
                            cx.stop_propagation();
                            ctrl_box_k.update(cx, |s, cx| {
                                s.editing = false;
                                if !s.controlled {
                                    s.own_num = Some(hi);
                                }
                                s.set_text_silent(format_number(hi, s.format), window, cx);
                                if let Some(cb) = &s.on_value_change {
                                    cb(Some(hi), window, cx);
                                }
                                cx.notify();
                            });
                        }
                    }
                    "escape" => {
                        ctrl_box_k.update(cx, |s, cx| {
                            if s.editing {
                                cx.stop_propagation();
                                s.editing = false;
                                let text = s
                                    .own_num
                                    .map(|n| format_number(n, s.format))
                                    .unwrap_or_default();
                                s.set_text_silent(text, window, cx);
                                cx.notify();
                            }
                        });
                    }
                    _ => {}
                }
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint_field_box(
                            bounds,
                            box_radius,
                            &box_look,
                            box_disabled,
                            box_readonly,
                            effective_invalid,
                            box_focused,
                            box_hovered,
                            window,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when_some(self.prefix, |d, pfx| match pfx {
                NumberInputPrefix::Text(t) => d.child(
                    div()
                        .flex_none()
                        .mr(px(-2.))
                        .text_size(metrics.font_size)
                        .text_color(dim(field_look.muted))
                        .whitespace_nowrap()
                        .child(t),
                ),
                NumberInputPrefix::Icon(p) => d.child(
                    svg()
                        .path(p)
                        .size(AFFIX_ICON_SIZE)
                        .flex_none()
                        .text_color(dim(field_look.muted)),
                ),
            })
            .child(input_el)
            .when_some(self.unit, |d, u| {
                d.child(
                    div()
                        .flex_initial()
                        .min_w_0()
                        .text_size(metrics.font_size)
                        .text_color(dim(field_look.muted))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(u),
                )
            })
            .when(!self.read_only, |d| {
                d.child(
                    div()
                        .ml_auto()
                        .pl(px(4.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(2.))
                        .child(step_btn(
                            false,
                            minus_focus,
                            minus_hovered,
                            minus_active,
                            minus_dis,
                        ))
                        .child(step_btn(
                            true,
                            plus_focus,
                            plus_hovered,
                            plus_active,
                            plus_dis,
                        )),
                )
            });

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(ROW_GAP)
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(dim(field_look.ink))
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when(!self.disabled, |d| {
                d.on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    ctrl_box_up.update(cx, |s, cx| {
                        s.minus_active = false;
                        s.plus_active = false;
                        s.repeat_task = None;
                        cx.notify();
                    });
                })
            })
            .when_some(head, |d, h| d.child(h))
            .child(
                div()
                    .w_full()
                    .when(dx != px(0.), |d| d.ml(dx).mr(-dx))
                    .child(input_box),
            )
            .when_some(foot, |d, f| d.child(f))
    }
}

fn paint_step_glyph(bounds: Bounds<Pixels>, plus: bool, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 16.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.6 * s));
    b.move_to(p(4., 8.));
    b.line_to(p(12., 8.));
    if plus {
        b.move_to(p(8., 4.));
        b.line_to(p(8., 12.));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

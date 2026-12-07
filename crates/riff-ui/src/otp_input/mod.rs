//! riff-uiux `OtpInput`: one-time verification code cells with gliding active ring,
//! blinking caret, paste normalization, verifying shimmer, error message, morphed success pill,
//! and resend countdown, paired with [`gpui_base::otp_input::OtpState`].

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::{Transition, transition};
use gpui_kit::{
    App, Bounds, Corners, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled,
    Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _,
    px, quad, size,
};

use crate::paint::{self, Fill, Scale};
use crate::theme::RiffTheme;
use style::{
    BLINK_PERIOD, BOX_GAP, DISABLED_OPACITY, MAX_BOX_SIZE, OtpLook, RING_DURATION, SEP_HEIGHT,
    SEP_WIDTH, SHIMMER_PERIOD,
};
pub use style::{OtpAlign, OtpSeparator, OtpStatus};

const MAX_LENGTH: usize = 24;

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtpInputPinState {
    pub focused: bool,
    pub active_index: Option<usize>,
    pub resend_ready: bool,
}

type ChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
type CompleteHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
type ResendHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Verification code input matching `riff-uiux`'s `OtpInput`.
#[derive(IntoElement)]
pub struct OtpInput {
    id: ElementId,
    length: usize,
    separator: OtpSeparator,
    numeric: bool,
    value: Option<SharedString>,
    default_value: SharedString,
    status: OtpStatus,
    error_message: SharedString,
    clear_on_error: bool,
    success_label: SharedString,
    resend_in: Option<u32>,
    align: OtpAlign,
    disabled: bool,
    auto_focus: bool,
    width: Option<Pixels>,
    accessibility_label: SharedString,
    on_change: Option<ChangeHandler>,
    on_complete: Option<CompleteHandler>,
    on_resend: Option<ResendHandler>,
    pin_state: Option<OtpInputPinState>,
    freeze_at: Option<Duration>,
}

impl OtpInput {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            length: 6,
            separator: OtpSeparator::None,
            numeric: true,
            value: None,
            default_value: SharedString::default(),
            status: OtpStatus::Idle,
            error_message: SharedString::from("That code didn't work. Try again."),
            clear_on_error: true,
            success_label: SharedString::from("Verified"),
            resend_in: None,
            align: OtpAlign::Start,
            disabled: false,
            auto_focus: false,
            width: None,
            accessibility_label: SharedString::from("Verification code"),
            on_change: None,
            on_complete: None,
            on_resend: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn length(mut self, length: usize) -> Self {
        self.length = length.clamp(1, MAX_LENGTH);
        self
    }

    pub fn separator(mut self, sep: OtpSeparator) -> Self {
        self.separator = sep;
        self
    }

    pub fn numeric(mut self, numeric: bool) -> Self {
        self.numeric = numeric;
        self
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = value.into();
        self
    }

    pub fn status(mut self, status: OtpStatus) -> Self {
        self.status = status;
        self
    }

    pub fn error_message(mut self, msg: impl Into<SharedString>) -> Self {
        self.error_message = msg.into();
        self
    }

    pub fn clear_on_error(mut self, clear: bool) -> Self {
        self.clear_on_error = clear;
        self
    }

    pub fn success_label(mut self, label: impl Into<SharedString>) -> Self {
        self.success_label = label.into();
        self
    }

    pub fn resend_in(mut self, seconds: u32) -> Self {
        self.resend_in = Some(seconds);
        self
    }

    pub fn align(mut self, align: OtpAlign) -> Self {
        self.align = align;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = label.into();
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_complete(mut self, handler: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_complete = Some(Rc::new(handler));
        self
    }

    pub fn on_resend(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_resend = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: OtpInputPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

struct OtpController {
    focus_handle: FocusHandle,
    resend_focus: FocusHandle,
    initialized: bool,
    did_auto_focus: bool,
    inner_code: String,
    active_slot: Option<usize>,
    resend_started: Option<Instant>,
    resend_seconds: u32,
    anim_started: Instant,
    slots_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    slot_bounds: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
}

/// Normalizes full-width and Arabic-Indic digits and strips separators.
pub(crate) fn sanitize_code(raw: &str, numeric: bool, max_len: usize) -> String {
    raw.chars()
        .filter_map(|c| {
            let mapped = match c {
                '０'..='９' => char::from_u32(('0' as u32) + (c as u32 - '０' as u32))?,
                '\u{0660}'..='\u{0669}' => char::from_u32(('0' as u32) + (c as u32 - 0x0660))?,
                '\u{06f0}'..='\u{06f9}' => char::from_u32(('0' as u32) + (c as u32 - 0x06f0))?,
                _ => c,
            };
            if numeric {
                mapped.is_ascii_digit().then_some(mapped)
            } else if mapped.is_ascii_alphanumeric() {
                Some(mapped.to_ascii_uppercase())
            } else {
                None
            }
        })
        .take(max_len)
        .collect()
}

pub(crate) fn format_clock(secs: u32) -> String {
    if secs >= 86400 {
        format!("{}d {}h", secs / 86400, (secs % 86400) / 3600)
    } else if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn sep_breaks(len: usize, sep: OtpSeparator) -> Vec<usize> {
    match sep {
        OtpSeparator::None => Vec::new(),
        OtpSeparator::Middle if len >= 2 => vec![len / 2],
        OtpSeparator::Middle => Vec::new(),
        OtpSeparator::Every(step) if step > 0 => (step..len).step_by(step).collect(),
        OtpSeparator::Every(_) => Vec::new(),
    }
}

fn slot_key(parent: &ElementId, prefix: &str, idx: usize) -> (ElementId, SharedString) {
    (
        parent.clone(),
        SharedString::from(format!("{prefix}-{idx}")),
    )
}

impl RenderOnce for OtpInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = OtpLook::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();
        let len = self.length;
        let numeric = self.numeric;
        let def_code = sanitize_code(&self.default_value, numeric, len);

        let state_entity = window.use_keyed_state(self.id.clone(), cx, |_, cx| OtpController {
            focus_handle: cx.focus_handle().tab_stop(true),
            resend_focus: cx.focus_handle().tab_stop(true),
            initialized: false,
            did_auto_focus: false,
            inner_code: def_code.clone(),
            active_slot: None,
            resend_started: None,
            resend_seconds: 30,
            anim_started: Instant::now(),
            slots_bounds: Rc::new(Cell::new(None)),
            slot_bounds: Rc::new(RefCell::new(vec![None; len])),
        });

        let resend_init = self.resend_in.unwrap_or(30);
        let (
            focus_handle,
            resend_focus,
            inner_code,
            active_slot,
            resend_rem,
            slots_bounds,
            slot_bounds,
            anim_started,
        ) = state_entity.update(cx, |ctrl, cx| {
            if !ctrl.initialized {
                ctrl.inner_code = def_code.clone();
                ctrl.resend_seconds = resend_init;
                ctrl.resend_started = self.resend_in.map(|_| Instant::now());
                ctrl.initialized = true;
            }
            if self.auto_focus && !ctrl.did_auto_focus && !self.disabled && !frozen {
                ctrl.did_auto_focus = true;
                ctrl.focus_handle.focus(window, cx);
            }
            ctrl.slot_bounds.borrow_mut().resize(len, None);
            let rem = if let Some(start) = ctrl.resend_started {
                let elapsed = start.elapsed().as_secs() as u32;
                ctrl.resend_seconds.saturating_sub(elapsed)
            } else {
                0
            };
            (
                ctrl.focus_handle.clone(),
                ctrl.resend_focus.clone(),
                ctrl.inner_code.clone(),
                ctrl.active_slot,
                rem,
                ctrl.slots_bounds.clone(),
                ctrl.slot_bounds.clone(),
                ctrl.anim_started,
            )
        });

        let is_controlled = self.value.is_some();
        let code = sanitize_code(
            self.value
                .as_ref()
                .map_or(inner_code.as_str(), |v| v.as_ref()),
            numeric,
            len,
        );
        let chars: Vec<char> = code.chars().collect();
        let locked =
            self.disabled || matches!(self.status, OtpStatus::Verifying | OtpStatus::Success);
        let focused = !locked
            && (focus_handle.is_focused(window) || self.pin_state.is_some_and(|p| p.focused));
        let show_ring =
            !locked && !self.disabled && (focused || (!chars.is_empty() && chars.len() < len));
        let active_idx = self
            .pin_state
            .and_then(|p| p.active_index)
            .or(active_slot)
            .unwrap_or_else(|| chars.len().min(len - 1))
            .min(len - 1);

        let breaks = sep_breaks(len, self.separator);
        let narrow = self.width.is_some_and(|w| w <= px(360.));
        let box_gap = if narrow { 6. } else { BOX_GAP };
        let sep_w = if narrow { px(8.) } else { SEP_WIDTH };
        let sep_span = if breaks.is_empty() {
            0.
        } else {
            breaks.len() as f32 * (sep_w.as_f32() + box_gap)
        };
        let box_w = if let Some(w) = self.width {
            MAX_BOX_SIZE
                .min(((w.as_f32() - (len - 1) as f32 * box_gap - sep_span) / len as f32).max(20.))
        } else {
            MAX_BOX_SIZE
        };
        let box_h = box_w * 1.18;
        let box_r = box_w * 0.24;
        let box_fs = box_w * 0.46;
        let slots_total_w =
            len as f32 * box_w + (len.saturating_sub(1)) as f32 * box_gap + sep_span;

        let now_phase = self.freeze_at.unwrap_or_else(|| anim_started.elapsed());
        if !frozen
            && !reduce_motion
            && (self.status == OtpStatus::Verifying || (focused && chars.get(active_idx).is_none()))
        {
            window.request_animation_frame();
        }
        if !frozen && self.resend_in.is_some() && resend_rem > 0 {
            window.request_animation_frame();
        }

        let is_success = self.status == OtpStatus::Success;
        let is_error = self.status == OtpStatus::Error;
        let is_verifying = self.status == OtpStatus::Verifying;

        let (ring_left, ring_width, has_ring) = if show_ring && !is_success {
            match (
                slots_bounds.get(),
                slot_bounds.borrow().get(active_idx).and_then(|x| *x),
            ) {
                (Some(sb), Some(ab)) => (
                    (ab.left() - sb.left()).as_f32(),
                    ab.size.width.as_f32(),
                    true,
                ),
                _ => (0., 0., false),
            }
        } else {
            (0., 0., false)
        };

        let anim_ring_x = if !has_ring || frozen || reduce_motion {
            ring_left
        } else {
            transition(
                (self.id.clone(), "ring-x"),
                ring_left,
                Transition::new(RING_DURATION).easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let look_ring = look.clone();
        let sb_pre = slots_bounds.clone();
        let sb_paint = slots_bounds.clone();
        let slot_paint = slot_bounds.clone();
        let active_empty = chars.get(active_idx).is_none();
        let caret_opacity = if !focused || !active_empty || is_success || is_verifying {
            0.
        } else if reduce_motion || frozen {
            if frozen {
                let p = (now_phase.as_secs_f32() / BLINK_PERIOD.as_secs_f32()) % 1.;
                0.5 + 0.5 * (p * std::f32::consts::TAU).cos()
            } else {
                1.
            }
        } else {
            let p = (now_phase.as_secs_f32() / BLINK_PERIOD.as_secs_f32()) % 1.;
            0.5 + 0.5 * (p * std::f32::consts::TAU).cos()
        };

        let ring_layer = canvas(
            move |bounds, _, _| {
                sb_pre.set(Some(bounds));
            },
            move |bounds, _, window, _| {
                if !show_ring || is_success {
                    return;
                }
                let (draw_x, draw_w) = if has_ring && !frozen && !reduce_motion {
                    (anim_ring_x, ring_width)
                } else if let (Some(sb), Some(ab)) = (
                    sb_paint.get(),
                    slot_paint.borrow().get(active_idx).and_then(|x| *x),
                ) {
                    ((ab.left() - sb.left()).as_f32(), ab.size.width.as_f32())
                } else {
                    return;
                };
                if draw_w <= 0. {
                    return;
                }
                let ring_bounds = Bounds::new(
                    point(bounds.origin.x + px(draw_x), bounds.origin.y),
                    size(px(draw_w), bounds.size.height),
                );
                let halo_col = if is_error {
                    look_ring.danger_halo
                } else {
                    look_ring.halo
                };
                let ring_col = if is_error {
                    look_ring.danger
                } else {
                    look_ring.ink
                };
                paint::paint_box(
                    ring_bounds,
                    px(box_r),
                    px(1.5),
                    Fill::Solid(Hsla::transparent_black()),
                    ring_col,
                    &[crate::theme::css_shadow(0., 0., 4., halo_col)],
                    Scale {
                        center: ring_bounds.center(),
                        factor: 1.,
                    },
                    true,
                    window,
                );
                if caret_opacity > 0.01 {
                    let caret_h = bounds.size.height * 0.4;
                    let caret = Bounds::new(
                        point(
                            ring_bounds.center().x - px(0.75),
                            ring_bounds.center().y - caret_h * 0.5,
                        ),
                        size(px(1.5), caret_h),
                    );
                    window.paint_quad(quad(
                        caret,
                        Corners::all(px(1.)),
                        ring_col.opacity(caret_opacity),
                        gpui_kit::Edges::all(px(0.)),
                        Hsla::transparent_black(),
                        gpui_kit::BorderStyle::Solid,
                    ));
                }
            },
        )
        .absolute()
        .inset_0();

        let on_change = self.on_change;
        let on_complete = self.on_complete;
        let on_resend = self.on_resend;

        let slot_children = if is_success {
            Vec::new()
        } else {
            let mut items = Vec::with_capacity(len + breaks.len());
            for idx in 0..len {
                if breaks.contains(&idx) {
                    items.push(
                        div()
                            .w(sep_w)
                            .h(SEP_HEIGHT)
                            .flex_none()
                            .rounded(px(1.))
                            .bg(look.faint)
                            .into_any_element(),
                    );
                }
                let ch = chars.get(idx).copied();
                let chars_len = chars.len();
                let filled = ch.is_some();
                let slot_bg = if is_verifying {
                    look.wait
                } else if filled {
                    look.card
                } else {
                    look.bg
                };
                let slot_border = if is_error {
                    look.danger_line
                } else if filled && !is_verifying {
                    look.line_strong
                } else {
                    look.line
                };
                let fg = if is_verifying { look.text } else { look.ink };
                let sb_ref = slot_bounds.clone();
                let state_slot = state_entity.clone();
                let fh_slot = focus_handle.clone();

                let shimmer_phase = if is_verifying && !reduce_motion {
                    let delay = Duration::from_millis((idx as u64) * 70);
                    let elapsed = now_phase.saturating_sub(delay);
                    let t = (elapsed.as_secs_f32() / SHIMMER_PERIOD.as_secs_f32()) % 1.;
                    Some((t / 0.55).clamp(0., 1.))
                } else {
                    None
                };
                let shine = look.shine;

                items.push(
                    div()
                        .id(slot_key(&self.id, "slot", idx))
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .w(px(box_w))
                        .h(px(box_h))
                        .overflow_hidden()
                        .rounded(px(box_r))
                        .bg(slot_bg)
                        .border_1()
                        .border_color(slot_border)
                        .text_size(px(box_fs))
                        .font_weight(FontWeight::MEDIUM)
                        .font_features(paint::tabular_figures())
                        .text_color(fg)
                        .when(!locked, |d| {
                            d.cursor(CursorStyle::IBeam).on_mouse_down(
                                MouseButton::Left,
                                move |_, window, cx| {
                                    fh_slot.focus(window, cx);
                                    state_slot.update(cx, |s, cx| {
                                        s.active_slot = Some(idx.min(chars_len));
                                        cx.notify();
                                    });
                                },
                            )
                        })
                        .when(locked, |d| d.cursor(CursorStyle::Arrow))
                        .child(
                            canvas(
                                move |bounds, _, _| {
                                    if let Ok(mut list) = sb_ref.try_borrow_mut()
                                        && idx < list.len()
                                    {
                                        list[idx] = Some(bounds);
                                    }
                                },
                                move |bounds, _, window, _| {
                                    if let Some(p) = shimmer_phase
                                        && p < 1.
                                    {
                                        let x = -1.2 + 2.4 * p;
                                        let strip_w = bounds.size.width * 0.6;
                                        let strip = Bounds::new(
                                            point(
                                                bounds.origin.x + bounds.size.width * x,
                                                bounds.origin.y,
                                            ),
                                            size(strip_w, bounds.size.height),
                                        );
                                        window.paint_quad(quad(
                                            strip,
                                            Corners::all(px(0.)),
                                            linear_gradient(
                                                100.,
                                                linear_color_stop(Hsla::transparent_black(), 0.),
                                                linear_color_stop(shine, 0.5),
                                            ),
                                            gpui_kit::Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            gpui_kit::BorderStyle::Solid,
                                        ));
                                    }
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .when_some(ch, |d, c| d.child(c.to_string()))
                        .into_any_element(),
                );
            }
            items
        };

        let slots_row = if is_success {
            let check_color = look.success;
            div()
                .w(px(slots_total_w))
                .h(px(box_h))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .h(px(36.))
                        .px(px(14.))
                        .rounded(px(999.))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.line_strong)
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div().size(px(17.)).flex_none().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        paint_success_check(bounds, check_color, window);
                                    },
                                )
                                .size_full(),
                            ),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(20.))
                                .text_color(look.ink)
                                .child(self.success_label),
                        ),
                )
                .into_any_element()
        } else {
            let state_key = state_entity.clone();
            let cb_change = on_change.clone();
            let cb_complete = on_complete.clone();
            let cur_code = code.clone();

            div()
                .id((self.id.clone(), "slots"))
                .role(Role::TextInput)
                .aria_label(SharedString::from(format!(
                    "{}, {len} {}",
                    self.accessibility_label,
                    if numeric { "digits" } else { "characters" }
                )))
                .relative()
                .flex()
                .items_center()
                .gap(px(box_gap))
                .when(!locked, |d| {
                    d.track_focus(&focus_handle).on_key_down(
                        move |ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform {
                                if ev.keystroke.key == "v"
                                    && let Some(item) = cx.read_from_clipboard()
                                    && let Some(text) = item.text()
                                {
                                    cx.stop_propagation();
                                    let pasted = sanitize_code(&text, numeric, len);
                                    if !pasted.is_empty() {
                                        let next_chars: Vec<char> = pasted.chars().collect();
                                        let next: String = next_chars.iter().collect();
                                        state_key.update(cx, |s, cx| {
                                            if !is_controlled {
                                                s.inner_code = next.clone();
                                            }
                                            s.active_slot = Some(next_chars.len().min(len - 1));
                                            cx.notify();
                                        });
                                        if let Some(cb) = &cb_change {
                                            cb(&next, window, cx);
                                        }
                                        if next_chars.len() == len
                                            && let Some(cb) = &cb_complete
                                        {
                                            cb(&next, window, cx);
                                        }
                                    }
                                }
                                return;
                            }

                            let mut buf: Vec<char> = cur_code.chars().collect();
                            let slot = state_key
                                .read(cx)
                                .active_slot
                                .unwrap_or_else(|| buf.len().min(len - 1))
                                .min(len - 1);

                            match ev.keystroke.key.as_str() {
                                "backspace" => {
                                    cx.stop_propagation();
                                    if !buf.is_empty() {
                                        let rm = if slot < buf.len() {
                                            slot
                                        } else {
                                            buf.len() - 1
                                        };
                                        buf.remove(rm);
                                        let next: String = buf.iter().collect();
                                        state_key.update(cx, |s, cx| {
                                            if !is_controlled {
                                                s.inner_code = next.clone();
                                            }
                                            s.active_slot = Some(rm.min(buf.len()));
                                            cx.notify();
                                        });
                                        if let Some(cb) = &cb_change {
                                            cb(&next, window, cx);
                                        }
                                    }
                                }
                                "left" => {
                                    cx.stop_propagation();
                                    state_key.update(cx, |s, cx| {
                                        s.active_slot = Some(slot.saturating_sub(1));
                                        cx.notify();
                                    });
                                }
                                "right" => {
                                    cx.stop_propagation();
                                    state_key.update(cx, |s, cx| {
                                        s.active_slot =
                                            Some((slot + 1).min(buf.len()).min(len - 1));
                                        cx.notify();
                                    });
                                }
                                "home" => {
                                    cx.stop_propagation();
                                    state_key.update(cx, |s, cx| {
                                        s.active_slot = Some(0);
                                        cx.notify();
                                    });
                                }
                                "end" => {
                                    cx.stop_propagation();
                                    state_key.update(cx, |s, cx| {
                                        s.active_slot = Some(buf.len().min(len - 1));
                                        cx.notify();
                                    });
                                }
                                _ => {
                                    let raw_ch = ev
                                        .keystroke
                                        .key_char
                                        .as_deref()
                                        .or(Some(ev.keystroke.key.as_str()))
                                        .unwrap_or("");
                                    let clean = sanitize_code(raw_ch, numeric, 1);
                                    if let Some(ch) = clean.chars().next() {
                                        cx.stop_propagation();
                                        if slot < buf.len() {
                                            buf[slot] = ch;
                                        } else if buf.len() < len {
                                            buf.push(ch);
                                        }
                                        let next: String = buf.iter().take(len).collect();
                                        let next_slot = (slot + 1).min(len - 1);
                                        state_key.update(cx, |s, cx| {
                                            if !is_controlled {
                                                s.inner_code = next.clone();
                                            }
                                            s.active_slot = Some(next_slot);
                                            cx.notify();
                                        });
                                        if let Some(cb) = &cb_change {
                                            cb(&next, window, cx);
                                        }
                                        if buf.len() == len
                                            && let Some(cb) = &cb_complete
                                        {
                                            cb(&next, window, cx);
                                        }
                                    }
                                }
                            }
                        },
                    )
                })
                .children(slot_children)
                .child(ring_layer)
                .into_any_element()
        };

        let center = self.align == OtpAlign::Center;
        let show_resend_ready = self.pin_state.is_some_and(|p| p.resend_ready) || resend_rem == 0;
        let alert_color = look.danger;

        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .when(center, |d| d.items_center())
            .when(!center, |d| d.items_start())
            .min_w_0()
            .when_some(self.width, |d, w| d.w(w))
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .text_color(look.text)
            .when(self.disabled, |d| d.opacity(DISABLED_OPACITY))
            .child(slots_row)
            .when(is_error, |d| {
                d.child(
                    div()
                        .pt(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .text_color(look.text)
                        .child(
                            div().size(px(15.)).flex_none().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        paint_alert_icon(bounds, alert_color, window);
                                    },
                                )
                                .size_full(),
                            ),
                        )
                        .child(self.error_message),
                )
            })
            .when(self.resend_in.is_some() && !is_success, |d| {
                let state_res = state_entity.clone();
                let focus_col = look.focus;
                let rf = resend_focus.clone();
                let resend_focused = rf.is_focused(window) && window.last_input_was_keyboard();

                d.child(
                    div()
                        .mt(px(14.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(13.))
                        .font_features(paint::tabular_figures())
                        .text_color(look.muted)
                        .child("Didn't get a code?")
                        .when(!show_resend_ready, |row| {
                            row.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child("Resend in")
                                    .child(
                                        div().text_color(look.text).child(format_clock(resend_rem)),
                                    ),
                            )
                        })
                        .when(show_resend_ready, |row| {
                            row.child(
                                div()
                                    .id((self.id.clone(), "resend"))
                                    .role(Role::Button)
                                    .relative()
                                    .rounded(px(4.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if self.disabled {
                                        look.muted
                                    } else {
                                        look.accent
                                    })
                                    .when(!self.disabled, |btn| {
                                        btn.cursor(CursorStyle::PointingHand)
                                            .track_focus(&rf)
                                            .on_click(move |_, window, cx| {
                                                state_res.update(cx, |s, cx| {
                                                    s.resend_started = Some(Instant::now());
                                                    cx.notify();
                                                });
                                                if let Some(cb) = &on_resend {
                                                    cb(window, cx);
                                                }
                                            })
                                    })
                                    .child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, window, _| {
                                                if resend_focused {
                                                    paint::paint_focus_ring(
                                                        bounds,
                                                        px(4.),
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
                                    .child("Resend code"),
                            )
                        }),
                )
            })
            .into_any_element()
    }
}

fn paint_success_check(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2.4 * s));
    b.move_to(p(5.5, 12.5));
    b.line_to(p(9.5, 16.5));
    b.line_to(p(18.5, 8.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_alert_icon(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 24.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(2. * s));
    let k = 0.552_284_7 * 9.;
    b.move_to(p(21., 12.));
    b.cubic_bezier_to(p(12., 21.), p(21., 12. + k), p(12. + k, 21.));
    b.cubic_bezier_to(p(3., 12.), p(12. - k, 21.), p(3., 12. + k));
    b.cubic_bezier_to(p(12., 3.), p(3., 12. - k), p(12. - k, 3.));
    b.cubic_bezier_to(p(21., 12.), p(12. + k, 3.), p(21., 12. - k));
    b.move_to(p(12., 8.));
    b.line_to(p(12., 12.5));
    b.move_to(p(12., 16.));
    b.line_to(p(12., 16.2));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

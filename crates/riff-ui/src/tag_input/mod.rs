//! riff-uiux `TagInput`: multi-value chip input with paste splitting, validation messages,
//! duplicate flash, optional avatar initials, armed backspace removal, and arrow-key chip navigation.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle,
    Focusable as _, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, Window, canvas, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::field::{
    CounterTone, DISABLED_OPACITY, FieldLook, field_foot, field_head, message_enter,
    paint_field_box,
};
use crate::paint::{self, Scale, mix};
use crate::theme::RiffTheme;
use style::{
    AVATAR_SIZE, BOX_GAP, BOX_MAX_HEIGHT, BOX_MIN_HEIGHT, BOX_PAD_X, BOX_PAD_Y, CHIP_FONT_SIZE,
    CHIP_HEIGHT, CHIP_RADIUS, FLASH_DURATION, REMOVE_BTN_SIZE, ROW_GAP, TagLook,
};

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TagInputPinState {
    pub hovered: bool,
    pub focused: bool,
    pub armed_last: bool,
}

type ChangeHandler = Rc<dyn Fn(&[String], &mut Window, &mut App) + 'static>;
type ValidateFn = Rc<dyn Fn(&str) -> Result<(), String> + 'static>;
type NormalizeFn = Rc<dyn Fn(&str) -> String + 'static>;

/// Multi-tag input matching `riff-uiux`'s `TagInput`.
#[derive(IntoElement)]
pub struct TagInput {
    id: ElementId,
    value: Option<Vec<String>>,
    default_value: Vec<String>,
    label: Option<SharedString>,
    optional: bool,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    invalid: bool,
    placeholder: SharedString,
    split_on_space: bool,
    max: Option<usize>,
    avatar: bool,
    disabled: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    validate: Option<ValidateFn>,
    normalize: Option<NormalizeFn>,
    on_change: Option<ChangeHandler>,
    pin_state: Option<TagInputPinState>,
    freeze_at: Option<Duration>,
}

impl TagInput {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_value: Vec::new(),
            label: None,
            optional: false,
            hint: None,
            error: None,
            invalid: false,
            placeholder: SharedString::from("Add…"),
            split_on_space: false,
            max: None,
            avatar: false,
            disabled: false,
            width: None,
            accessibility_label: None,
            validate: None,
            normalize: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn value(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.value = Some(tags.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_value(mut self, tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.default_value = tags.into_iter().map(Into::into).collect();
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

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn split_on_space(mut self, split: bool) -> Self {
        self.split_on_space = split;
        self
    }

    pub fn max(mut self, max: usize) -> Self {
        self.max = Some(max);
        self
    }

    pub fn avatar(mut self, avatar: bool) -> Self {
        self.avatar = avatar;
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

    pub fn validate(mut self, f: impl Fn(&str) -> Result<(), String> + 'static) -> Self {
        self.validate = Some(Rc::new(f));
        self
    }

    pub fn normalize(mut self, f: impl Fn(&str) -> String + 'static) -> Self {
        self.normalize = Some(Rc::new(f));
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&[String], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: TagInputPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

pub(crate) fn split_tag_parts(text: &str, split_on_space: bool) -> Vec<String> {
    let is_sep =
        |c: char| c == ',' || c == ';' || c == '\n' || (split_on_space && c.is_whitespace());
    text.split(is_sep)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

struct TagController {
    input: Entity<InputState>,
    chip_handles: Vec<FocusHandle>,
    initialized: bool,
    controlled: bool,
    own_tags: Vec<String>,
    problem: Option<String>,
    armed: bool,
    flash: Option<(String, Instant)>,
    hovered: bool,
    hovered_rm: Option<usize>,
    split_on_space: bool,
    max: Option<usize>,
    validate: Option<ValidateFn>,
    normalize: Option<NormalizeFn>,
    on_change: Option<ChangeHandler>,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
    last_placeholder: SharedString,
    suppress_change: Rc<Cell<bool>>,
    _sub: Subscription,
}

impl TagController {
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
                    this.armed = false;
                    this.problem = None;
                    let text = this.input.read(cx).value().to_string();
                    if text.contains(',')
                        || text.contains(';')
                        || text.contains('\n')
                        || (this.split_on_space && text.contains(char::is_whitespace))
                    {
                        this.commit_text(&text, window, cx);
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let text = this.input.read(cx).value().to_string();
                    if !text.trim().is_empty() {
                        this.commit_text(&text, window, cx);
                    }
                    cx.notify();
                }
                InputEvent::Blur => {
                    let text = this.input.read(cx).value().to_string();
                    if !text.trim().is_empty() {
                        this.commit_text(&text, window, cx);
                    }
                    this.armed = false;
                    cx.notify();
                }
                InputEvent::Focus => {
                    cx.notify();
                }
            },
        );
        Self {
            input,
            chip_handles: Vec::new(),
            initialized: false,
            controlled: false,
            own_tags: Vec::new(),
            problem: None,
            armed: false,
            flash: None,
            hovered: false,
            hovered_rm: None,
            split_on_space: false,
            max: None,
            validate: None,
            normalize: None,
            on_change: None,
            last_message_key: None,
            message_since: None,
            last_placeholder: SharedString::default(),
            suppress_change: suppress,
            _sub: sub,
        }
    }

    fn set_draft(&self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| {
            s.set_value(text, window, cx);
        });
        self.suppress_change.set(false);
    }

    fn commit_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let parts = split_tag_parts(text, self.split_on_space);
        if parts.is_empty() {
            self.set_draft(String::new(), window, cx);
            return;
        }
        let mut added = Vec::new();
        let mut left = Vec::new();
        let mut why: Option<String> = None;

        for raw in parts {
            let clean = match &self.normalize {
                Some(norm) => norm(&raw),
                None => raw.trim().to_owned(),
            };
            if clean.is_empty() {
                continue;
            }
            if let Some(val) = &self.validate
                && let Err(msg) = val(&clean)
            {
                left.push(clean);
                if why.is_none() {
                    why = Some(msg);
                }
                continue;
            }
            if self.own_tags.contains(&clean) || added.contains(&clean) {
                self.flash = Some((clean, Instant::now()));
                continue;
            }
            if let Some(max) = self.max
                && self.own_tags.len() + added.len() >= max
            {
                left.push(clean);
                if why.is_none() {
                    why = Some(format!("Up to {max} at a time."));
                }
                continue;
            }
            added.push(clean);
        }

        if !added.is_empty() {
            let mut next = self.own_tags.clone();
            next.extend(added);
            if !self.controlled {
                self.own_tags = next.clone();
            }
            if let Some(cb) = &self.on_change {
                cb(&next, window, cx);
            }
        }
        let joiner = if self.split_on_space { " " } else { ", " };
        self.set_draft(left.join(joiner), window, cx);
        self.problem = why;
    }

    fn remove_tag(
        &mut self,
        idx: usize,
        focus_input: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if idx >= self.own_tags.len() {
            return;
        }
        let mut next = self.own_tags.clone();
        next.remove(idx);
        if !self.controlled {
            self.own_tags = next.clone();
        }
        if let Some(cb) = &self.on_change {
            cb(&next, window, cx);
        }
        if focus_input {
            self.input.update(cx, |s, cx| s.focus(window, cx));
        }
        cx.notify();
    }
}

fn chip_key(parent: &ElementId, prefix: &str, idx: usize) -> (ElementId, SharedString) {
    (
        parent.clone(),
        SharedString::from(format!("{prefix}-{idx}")),
    )
}

impl RenderOnce for TagInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let field_look = FieldLook::from_theme(&theme);
        let look = TagLook::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            TagController::new(window, cx)
        });

        let is_controlled = self.value.is_some();
        let default_tags = self.default_value.clone();
        let prop_tags = self.value.clone();

        let (
            input_entity,
            tags,
            problem,
            armed,
            flash,
            hovered,
            hovered_rm,
            chip_handles,
            message_since,
        ) = ctrl_entity.update(cx, |ctrl, cx| {
            ctrl.controlled = is_controlled;
            ctrl.split_on_space = self.split_on_space;
            ctrl.max = self.max;
            ctrl.validate = self.validate.clone();
            ctrl.normalize = self.normalize.clone();
            ctrl.on_change = self.on_change.clone();

            if !ctrl.initialized {
                ctrl.own_tags = prop_tags.clone().unwrap_or(default_tags.clone());
                ctrl.initialized = true;
            } else if let Some(pt) = prop_tags.clone() {
                ctrl.own_tags = pt;
            }

            while ctrl.chip_handles.len() < ctrl.own_tags.len() {
                ctrl.chip_handles.push(cx.focus_handle().tab_stop(false));
            }
            ctrl.chip_handles.truncate(ctrl.own_tags.len());

            ctrl.input.update(cx, |inp, cx| {
                inp.set_disabled(self.disabled, cx);
            });

            let eff_err = self
                .error
                .clone()
                .or_else(|| ctrl.problem.clone().map(SharedString::from));
            let msg: Option<(bool, SharedString)> = if let Some(err) = &eff_err {
                Some((true, err.clone()))
            } else {
                self.hint.as_ref().map(|h| (false, h.clone()))
            };
            if ctrl.initialized && msg != ctrl.last_message_key && msg.is_some() {
                ctrl.message_since = Some(Instant::now());
            }
            ctrl.last_message_key = msg;

            (
                ctrl.input.clone(),
                ctrl.own_tags.clone(),
                ctrl.problem.clone(),
                ctrl.armed,
                ctrl.flash.clone(),
                ctrl.hovered,
                ctrl.hovered_rm,
                ctrl.chip_handles.clone(),
                ctrl.message_since,
            )
        });

        let is_full = self.max.is_some_and(|m| tags.len() >= m);
        let active_ph: SharedString = if is_full {
            SharedString::default()
        } else if tags.is_empty() {
            self.placeholder.clone()
        } else {
            SharedString::from("Add more…")
        };
        ctrl_entity.update(cx, |ctrl, cx| {
            if ctrl.last_placeholder != active_ph {
                ctrl.last_placeholder = active_ph.clone();
                ctrl.input.update(cx, |inp, cx| {
                    inp.set_placeholder(active_ph.clone(), window, cx);
                });
            }
        });

        let effective_error = self
            .error
            .clone()
            .or_else(|| problem.map(SharedString::from));
        let effective_invalid = self.invalid || effective_error.is_some();
        let message = effective_error.or(self.hint);
        let input_focus = input_entity.focus_handle(cx);
        let box_hovered = !self.disabled && (hovered || self.pin_state.is_some_and(|p| p.hovered));
        let any_chip_focused = chip_handles.iter().any(|h| h.is_focused(window));
        let box_focused = !self.disabled
            && (input_focus.is_focused(window)
                || any_chip_focused
                || self.pin_state.is_some_and(|p| p.focused));

        let (msg_opacity, msg_offset_y) =
            message_enter(message_since, frozen, reduce_motion, window);

        let is_disabled = self.disabled;
        let dim = move |c: Hsla| {
            if is_disabled {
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
            .with_placeholder((!active_ph.is_empty()).then(|| active_ph.clone()))
            .with_value_exposed(true);
        ctrl_entity.update(cx, |ctrl, cx| {
            ctrl.input.update(cx, |inp, _| {
                inp.set_editor_style(editor_style);
                inp.set_accessibility(a11y);
            });
        });

        if let Some((_, since)) = &flash
            && !frozen
            && !reduce_motion
            && since.elapsed() < FLASH_DURATION
        {
            window.request_animation_frame();
        }

        let tag_count = tags.len();
        let chip_elements = tags.into_iter().enumerate().map(|(idx, tag)| {
            let is_armed = (armed && idx + 1 == tag_count)
                || (self.pin_state.is_some_and(|p| p.armed_last) && idx + 1 == tag_count);
            let flash_t = match &flash {
                Some((ft, since)) if ft == &tag && !frozen && !reduce_motion => {
                    let t = (since.elapsed().as_secs_f32() / FLASH_DURATION.as_secs_f32())
                        .clamp(0., 1.);
                    if t < 0.2 {
                        t / 0.2
                    } else if t < 0.6 {
                        1.0
                    } else {
                        (1.0 - t) / 0.4
                    }
                }
                _ => 0.,
            };
            let base_chip = if is_armed { look.chip_armed } else { look.chip };
            let chip_bg = dim(mix(base_chip, look.flash, flash_t));
            let rm_hover = !self.disabled && hovered_rm == Some(idx);
            let fh = chip_handles[idx].clone();
            let chip_focused =
                !self.disabled && fh.is_focused(window) && window.last_input_was_keyboard();
            let focus_col = field_look.focus;

            let initial = tag
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default();

            let ctrl_rm_hover = ctrl_entity.clone();
            let ctrl_rm_click = ctrl_entity.clone();
            let ctrl_chip_key = ctrl_entity.clone();
            let handles_c = chip_handles.clone();
            let input_fh = input_focus.clone();

            div()
                .id(chip_key(&self.id, "chip", idx))
                .relative()
                .flex()
                .flex_initial()
                .items_center()
                .gap(px(5.))
                .max_w_full()
                .h(CHIP_HEIGHT)
                .when(self.avatar, |d| d.pl(px(3.)))
                .when(!self.avatar, |d| d.pl(px(8.)))
                .pr(if self.disabled { px(8.) } else { px(3.) })
                .rounded(CHIP_RADIUS)
                .bg(chip_bg)
                .border_1()
                .border_color(dim(look.chip_edge))
                .text_size(CHIP_FONT_SIZE)
                .text_color(dim(field_look.ink))
                .when(!self.disabled, |d| {
                    d.track_focus(&fh)
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            match ev.keystroke.key.as_str() {
                                "left" => {
                                    cx.stop_propagation();
                                    if idx > 0 {
                                        handles_c[idx - 1].focus(window, cx);
                                    }
                                }
                                "right" => {
                                    cx.stop_propagation();
                                    if idx + 1 < handles_c.len() {
                                        handles_c[idx + 1].focus(window, cx);
                                    } else {
                                        input_fh.focus(window, cx);
                                    }
                                }
                                "backspace" | "delete" => {
                                    cx.stop_propagation();
                                    ctrl_chip_key.update(cx, |s, cx| {
                                        s.remove_tag(idx, true, window, cx);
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
                            if chip_focused {
                                paint::paint_focus_ring(
                                    bounds,
                                    CHIP_RADIUS,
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
                .when(self.avatar, |d| {
                    d.child(
                        div()
                            .size(AVATAR_SIZE)
                            .flex_none()
                            .rounded(px(999.))
                            .bg(dim(look.avatar))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(dim(look.muted))
                            .child(initial),
                    )
                })
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(tag.clone()),
                )
                .when(!self.disabled, |d| {
                    d.child(
                        div()
                            .id(chip_key(&self.id, "rm", idx))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format!("Remove {tag}")))
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(REMOVE_BTN_SIZE)
                            .rounded(px(4.))
                            .when(rm_hover, |d| d.bg(dim(look.chip_armed)))
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |over, _, cx| {
                                ctrl_rm_hover.update(cx, |s, cx| {
                                    if *over {
                                        if s.hovered_rm != Some(idx) {
                                            s.hovered_rm = Some(idx);
                                            cx.notify();
                                        }
                                    } else if s.hovered_rm == Some(idx) {
                                        s.hovered_rm = None;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(move |_, window, cx| {
                                ctrl_rm_click.update(cx, |s, cx| {
                                    s.remove_tag(idx, true, window, cx);
                                });
                            })
                            .child(
                                div().size(px(10.)).child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            let col = if rm_hover {
                                                dim(field_look.ink)
                                            } else {
                                                dim(field_look.muted)
                                            };
                                            paint_x(bounds, col, window);
                                        },
                                    )
                                    .size_full(),
                                ),
                            ),
                    )
                })
        });

        let input_el = div()
            .flex_1()
            .min_w(px(80.))
            .h(CHIP_HEIGHT)
            .px(px(6.))
            .flex()
            .items_center()
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(fg)
            .child(Input::new(&input_entity));

        let box_look = field_look.clone();
        let box_radius = theme.radius;
        let box_disabled = self.disabled;
        let ctrl_box_h = ctrl_entity.clone();
        let ctrl_box_k = ctrl_entity.clone();
        let handles_back = chip_handles.clone();
        let click_focus = input_focus.clone();

        let tag_box = div()
            .id((self.id.clone(), "tag-box"))
            .relative()
            .w_full()
            .min_w_0()
            .min_h(BOX_MIN_HEIGHT)
            .max_h(BOX_MAX_HEIGHT)
            .px(BOX_PAD_X)
            .py(BOX_PAD_Y)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(BOX_GAP)
            .when(self.disabled, |d| d.cursor(CursorStyle::Arrow))
            .when(!self.disabled, |d| {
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
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let cur = ctrl_box_k.read(cx).input.read(cx).value();
                        let tag_len = ctrl_box_k.read(cx).own_tags.len();
                        match ev.keystroke.key.as_str() {
                            "backspace" if cur.is_empty() && tag_len > 0 => {
                                cx.stop_propagation();
                                ctrl_box_k.update(cx, |s, cx| {
                                    if s.armed {
                                        s.armed = false;
                                        s.remove_tag(tag_len - 1, true, window, cx);
                                    } else {
                                        s.armed = true;
                                        cx.notify();
                                    }
                                });
                            }
                            "left" if cur.is_empty() && !handles_back.is_empty() => {
                                cx.stop_propagation();
                                handles_back.last().unwrap().focus(window, cx);
                            }
                            "escape" if !cur.is_empty() => {
                                cx.stop_propagation();
                                ctrl_box_k.update(cx, |s, cx| {
                                    s.set_draft(String::new(), window, cx);
                                    s.problem = None;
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
                            box_disabled,
                            false,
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
            .children(chip_elements)
            .child(input_el);

        let head_focus = input_focus.clone();
        let head = field_head(
            self.label,
            false,
            self.optional,
            &field_look,
            self.disabled,
            Some(Box::new(move |window, cx| head_focus.focus(window, cx))),
        );
        let counter_pair = self.max.map(|m| {
            let tone = if tag_count >= m {
                CounterTone::Full
            } else {
                CounterTone::Faint
            };
            (SharedString::from(format!("{tag_count}/{m}")), tone)
        });
        let foot = field_foot(
            message,
            effective_invalid,
            counter_pair,
            px(16.),
            msg_opacity,
            msg_offset_y,
            &field_look,
            self.disabled,
        );

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(ROW_GAP)
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(dim(field_look.ink))
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when_some(head, |d, h| d.child(h))
            .child(tag_box)
            .when_some(foot, |d, f| d.child(f))
    }
}

fn paint_x(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let s = bounds.size.width.as_f32() / 12.;
    let p = |vx: f32, vy: f32| point(bounds.origin.x + px(vx * s), bounds.origin.y + px(vy * s));
    let mut b = PathBuilder::stroke(px(1.5 * s));
    b.move_to(p(3., 3.));
    b.line_to(p(9., 9.));
    b.move_to(p(9., 3.));
    b.line_to(p(3., 9.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

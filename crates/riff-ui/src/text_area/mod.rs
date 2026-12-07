//! riff-uiux `TextArea`: multi-line twin of `TextField` with shared header/footer chrome,
//! auto-growing height between `min_rows` and `max_rows`, a corner expand button
//! (`expanded_rows`), `⌘/Ctrl+Enter` submit shortcut, and grouped `toLocaleString` counter.

#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::base::{Transition, transition};
use gpui_kit::{
    App, AppContext as _, Context, Edges, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled, Subscription, Window,
    canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::field::{
    CounterTone, DISABLED_OPACITY, FieldLook, ROW_GAP, field_foot, field_head, message_enter,
    nudge_offset, paint_field_box, truncate_utf16,
};
use crate::paint;
use crate::theme::RiffTheme;

const BODY_FONT_SIZE: Pixels = px(13.5);
const BODY_LINE_HEIGHT: Pixels = px(21.);
const HEAD_WRAPPER_LINE_HEIGHT: Pixels = px(20.);
const PAD_Y: Pixels = px(8.);
const PAD_X: Pixels = px(12.);
const PAD_RIGHT_EXPANDABLE: Pixels = px(36.);
const COUNT_LINE_HEIGHT: Pixels = px(16.);
const EXPAND_BTN_SIZE: Pixels = px(26.);
const EXPAND_BTN_OFFSET: Pixels = px(4.);
const EXPAND_BTN_RADIUS: Pixels = px(7.);
const EXPAND_GLYPH_SIZE: Pixels = px(16.);
const GLIDE_DURATION: Duration = Duration::from_millis(300);

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextAreaPinState {
    pub hovered: bool,
    pub focused: bool,
    pub expand_hovered: bool,
}

type ChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
type SubmitShortcutHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
type ExpandedChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// Multi-line text area matching `riff-uiux`'s `TextArea`.
#[derive(IntoElement)]
pub struct TextArea {
    id: ElementId,
    label: Option<SharedString>,
    optional: bool,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    invalid: bool,
    counter: bool,
    max_length: Option<usize>,
    min_rows: usize,
    max_rows: usize,
    expandable: bool,
    expanded_rows: usize,
    expanded: Option<bool>,
    placeholder: Option<SharedString>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    auto_focus: bool,
    monospace: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    on_submit_shortcut: Option<SubmitShortcutHandler>,
    on_expanded_change: Option<ExpandedChangeHandler>,
    pin_state: Option<TextAreaPinState>,
    freeze_at: Option<Duration>,
}

impl TextArea {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            optional: false,
            hint: None,
            error: None,
            invalid: false,
            counter: false,
            max_length: None,
            min_rows: 3,
            max_rows: 10,
            expandable: false,
            expanded_rows: 16,
            expanded: None,
            placeholder: None,
            value: None,
            default_value: None,
            disabled: false,
            read_only: false,
            auto_focus: false,
            monospace: false,
            width: None,
            accessibility_label: None,
            on_change: None,
            on_submit_shortcut: None,
            on_expanded_change: None,
            pin_state: None,
            freeze_at: None,
        }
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

    pub fn counter(mut self, counter: bool) -> Self {
        self.counter = counter;
        self
    }

    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    pub fn min_rows(mut self, min_rows: usize) -> Self {
        self.min_rows = min_rows.max(1);
        self
    }

    pub fn max_rows(mut self, max_rows: usize) -> Self {
        self.max_rows = max_rows.max(1);
        self
    }

    pub fn expandable(mut self, expandable: bool) -> Self {
        self.expandable = expandable;
        self
    }

    pub fn expanded_rows(mut self, expanded_rows: usize) -> Self {
        self.expanded_rows = expanded_rows.max(1);
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.default_value = Some(value.into());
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

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    pub fn monospace(mut self, monospace: bool) -> Self {
        self.monospace = monospace;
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

    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn on_submit_shortcut(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit_shortcut = Some(Rc::new(f));
        self
    }

    pub fn on_expanded_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_expanded_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: TextAreaPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

struct TextAreaController {
    input: Entity<TextareaState>,
    expand_focus: FocusHandle,
    own_expanded: bool,
    did_auto_focus: bool,
    initialized: bool,
    was_invalid: bool,
    nudge_since: Option<Instant>,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
    gliding_until: Option<Instant>,
    last_expanded: bool,
    suppress_change: Rc<Cell<bool>>,
    last_controlled_value: Option<SharedString>,
    last_placeholder: SharedString,
    last_disabled: bool,
    last_read_only: bool,
    last_rows: (usize, usize),
    max_length: Option<usize>,
    last_text: SharedString,
    on_change: Option<ChangeHandler>,
    on_submit_shortcut: Option<SubmitShortcutHandler>,
    on_expanded_change: Option<ExpandedChangeHandler>,
    _sub: Subscription,
}

#[derive(Clone, Default)]
struct FrameSync {
    controlled_value: Option<SharedString>,
    placeholder: SharedString,
    a11y_label: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    invalid: bool,
    message_key: Option<(bool, SharedString)>,
    max_length: Option<usize>,
    min_rows: usize,
    max_rows: usize,
    expandable: bool,
    expanded_rows: usize,
    controlled_expanded: Option<bool>,
    auto_focus: bool,
    editor_style: InputEditorStyle,
    on_change: Option<ChangeHandler>,
    on_submit_shortcut: Option<SubmitShortcutHandler>,
    on_expanded_change: Option<ExpandedChangeHandler>,
}

impl TextAreaController {
    fn new(
        initial_value: Option<SharedString>,
        min_rows: usize,
        max_rows: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_text = initial_value.clone().unwrap_or_default();
        let eff_max = max_rows.max(min_rows);
        let input = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .soft_wrap(true)
                .auto_grow(min_rows, eff_max);
            if let Some(val) = initial_value {
                s = s.default_value(val);
            }
            s
        });

        let suppress_change = Rc::new(Cell::new(false));
        let suppress = suppress_change.clone();

        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, _, event, window, cx| match event {
                InputEvent::Change => {
                    if suppress.replace(false) {
                        return;
                    }
                    let mut val = this.input.read(cx).value();
                    if let Some(max_len) = this.max_length {
                        let prev_len = this.last_text.encode_utf16().count();
                        let new_len = val.encode_utf16().count();
                        if new_len > max_len && new_len > prev_len {
                            let clamped: SharedString = if prev_len >= max_len {
                                this.last_text.clone()
                            } else {
                                truncate_utf16(&val, max_len).into()
                            };
                            let unchanged = clamped == this.last_text;
                            this.suppress_change.set(true);
                            this.input.update(cx, |s, cx| {
                                s.set_value(clamped.clone(), window, cx);
                            });
                            this.suppress_change.set(false);
                            val = clamped;
                            if unchanged {
                                cx.notify();
                                return;
                            }
                        }
                    }
                    this.last_text = val.clone();
                    if let Some(cb) = this.on_change.clone() {
                        cb(&val, window, cx);
                    }
                    cx.notify();
                }
                InputEvent::PressEnter {
                    secondary: true, ..
                } => {
                    if let Some(cb) = this.on_submit_shortcut.clone() {
                        let val = this.input.read(cx).value();
                        cb(&val, window, cx);
                    }
                }
                InputEvent::PressEnter { .. } => {}
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
            },
        );

        Self {
            input,
            expand_focus: cx.focus_handle().tab_stop(true),
            own_expanded: false,
            did_auto_focus: false,
            initialized: false,
            was_invalid: false,
            nudge_since: None,
            last_message_key: None,
            message_since: None,
            gliding_until: None,
            last_expanded: false,
            suppress_change,
            last_controlled_value: None,
            last_placeholder: SharedString::default(),
            last_disabled: false,
            last_read_only: false,
            last_rows: (min_rows, eff_max),
            max_length: None,
            last_text: initial_text,
            on_change: None,
            on_submit_shortcut: None,
            on_expanded_change: None,
            _sub: sub,
        }
    }

    fn sync_frame(&mut self, sync: FrameSync, window: &mut Window, cx: &mut Context<Self>) {
        self.on_change = sync.on_change;
        self.on_submit_shortcut = sync.on_submit_shortcut;
        self.on_expanded_change = sync.on_expanded_change;
        self.max_length = sync.max_length;

        let expanded = sync.expandable && sync.controlled_expanded.unwrap_or(self.own_expanded);
        if self.initialized && expanded != self.last_expanded {
            self.gliding_until = Some(Instant::now() + GLIDE_DURATION + Duration::from_millis(30));
        }
        self.last_expanded = expanded;

        let (eff_min, eff_max) = if expanded {
            (
                sync.expanded_rows.max(sync.min_rows),
                sync.expanded_rows.max(sync.max_rows),
            )
        } else {
            (sync.min_rows, sync.max_rows.max(sync.min_rows))
        };

        if let Some(val) = sync.controlled_value.clone() {
            let current = self.input.read(cx).value();
            if self.last_controlled_value.as_ref() != Some(&val) || current != val {
                self.suppress_change.set(true);
                self.input.update(cx, |s, cx| {
                    s.set_value(val.clone(), window, cx);
                });
                self.suppress_change.set(false);
                self.last_text = val.clone();
                self.last_controlled_value = Some(val);
            }
        } else {
            self.last_controlled_value = None;
        }

        let ph_opt = (!sync.placeholder.is_empty()).then(|| sync.placeholder.clone());
        let a11y = InputAccessibility::new(Some(Role::TextInput))
            .with_label(sync.a11y_label)
            .with_placeholder(ph_opt)
            .with_value_exposed(true);

        let ph_changed = self.last_placeholder != sync.placeholder;
        let disabled_changed = self.last_disabled != sync.disabled;
        let readonly_changed = self.last_read_only != sync.read_only;
        let rows_changed = self.last_rows != (eff_min, eff_max);

        self.last_placeholder = sync.placeholder.clone();
        self.last_disabled = sync.disabled;
        self.last_read_only = sync.read_only;
        self.last_rows = (eff_min, eff_max);

        let paddings = Edges {
            top: PAD_Y,
            right: if sync.expandable {
                PAD_RIGHT_EXPANDABLE
            } else {
                PAD_X
            },
            bottom: PAD_Y,
            left: PAD_X,
        };

        self.input.update(cx, |s, cx| {
            if ph_changed {
                s.set_placeholder(sync.placeholder.clone(), window, cx);
            }
            if disabled_changed {
                s.set_disabled(sync.disabled, cx);
            }
            if readonly_changed {
                s.set_readonly(sync.read_only, cx);
            }
            if rows_changed {
                s.set_auto_grow(eff_min, eff_max, cx);
            }
            s.set_editor_paddings(paddings);
            s.set_editor_style(sync.editor_style);
            s.set_accessibility(a11y);
        });

        self.last_text = self.input.read(cx).value();

        if self.initialized {
            if sync.invalid && !self.was_invalid {
                self.nudge_since = Some(Instant::now());
            } else if !sync.invalid {
                self.nudge_since = None;
            }
            if sync.message_key != self.last_message_key && sync.message_key.is_some() {
                self.message_since = Some(Instant::now());
            }
        }
        self.was_invalid = sync.invalid;
        self.last_message_key = sync.message_key;
        self.initialized = true;

        if sync.auto_focus && !self.did_auto_focus && !sync.disabled {
            self.did_auto_focus = true;
            self.input.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    fn toggle_expanded(
        &mut self,
        controlled_expanded: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cur = controlled_expanded.unwrap_or(self.own_expanded);
        let next = !cur;
        self.gliding_until = Some(Instant::now() + GLIDE_DURATION + Duration::from_millis(30));
        if controlled_expanded.is_none() {
            self.own_expanded = next;
        }
        if let Some(cb) = self.on_expanded_change.clone() {
            cb(next, window, cx);
        }
        cx.notify();
    }
}

#[derive(IntoElement)]
struct CornerExpandGlyph {
    expanded: bool,
    color: gpui_kit::Hsla,
}

impl RenderOnce for CornerExpandGlyph {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let expanded = self.expanded;
        let color = self.color;
        div().size(EXPAND_GLYPH_SIZE).flex_none().child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let s = bounds.size.width.as_f32() / 24.;
                    let p = |vx: f32, vy: f32| {
                        point(bounds.left() + px(s * vx), bounds.top() + px(s * vy))
                    };
                    let mut b = PathBuilder::stroke(px(s * 1.6));
                    if expanded {
                        // M 14.5 5 v 4.5 H 19 M 14.5 9.5 20 4 M 9.5 19 v -4.5 H 5 M 9.5 14.5 4 20
                        b.move_to(p(14.5, 5.));
                        b.line_to(p(14.5, 9.5));
                        b.line_to(p(19., 9.5));
                        b.move_to(p(14.5, 9.5));
                        b.line_to(p(20., 4.));
                        b.move_to(p(9.5, 19.));
                        b.line_to(p(9.5, 14.5));
                        b.line_to(p(5., 14.5));
                        b.move_to(p(9.5, 14.5));
                        b.line_to(p(4., 20.));
                    } else {
                        // M 16.5 3 h 4.5 v 4.5 M 21 3 l -6 6 M 7.5 21 H 3 v -4.5 M 3 21 l 6 -6
                        b.move_to(p(16.5, 3.));
                        b.line_to(p(21., 3.));
                        b.line_to(p(21., 7.5));
                        b.move_to(p(21., 3.));
                        b.line_to(p(15., 9.));
                        b.move_to(p(7.5, 21.));
                        b.line_to(p(3., 21.));
                        b.line_to(p(3., 16.5));
                        b.move_to(p(3., 21.));
                        b.line_to(p(9., 15.));
                    }
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
    }
}

impl RenderOnce for TextArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = FieldLook::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();

        let placeholder: SharedString = self.placeholder.clone().unwrap_or_default();
        let effective_invalid = self.invalid || self.error.is_some();
        let message: Option<(bool, SharedString)> = if let Some(err) = &self.error {
            Some((true, err.clone()))
        } else {
            self.hint.as_ref().map(|h| (false, h.clone()))
        };

        let a11y_label = self
            .accessibility_label
            .clone()
            .or_else(|| self.label.clone())
            .or_else(|| (!placeholder.is_empty()).then(|| placeholder.clone()));

        let init_val = self.value.clone().or_else(|| self.default_value.clone());
        let min_rows = self.min_rows;
        let max_rows = self.max_rows;
        let controller = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            TextAreaController::new(init_val, min_rows, max_rows, window, cx)
        });

        let is_disabled = self.disabled;
        let opacity_mul = if is_disabled { DISABLED_OPACITY } else { 1.0 };
        let input_color_mul = if is_disabled {
            DISABLED_OPACITY / 0.5
        } else {
            1.0
        };
        let input_fg = look.ink.opacity(input_color_mul);
        let input_placeholder = look.faint.opacity(input_color_mul);
        let editor_style = InputEditorStyle {
            foreground: input_fg,
            muted_foreground: input_placeholder,
            caret: input_fg,
            selection: look.focus.opacity(0.28 * opacity_mul),
            ..Default::default()
        };

        let sync = FrameSync {
            controlled_value: self.value.clone(),
            placeholder,
            a11y_label,
            disabled: self.disabled,
            read_only: self.read_only,
            invalid: effective_invalid,
            message_key: message.clone(),
            max_length: self.max_length,
            min_rows: self.min_rows,
            max_rows: self.max_rows,
            expandable: self.expandable,
            expanded_rows: self.expanded_rows,
            controlled_expanded: self.expanded,
            auto_focus: self.auto_focus,
            editor_style,
            on_change: self.on_change.clone(),
            on_submit_shortcut: self.on_submit_shortcut.clone(),
            on_expanded_change: self.on_expanded_change.clone(),
        };
        controller.update(cx, |s, cx| {
            s.sync_frame(sync, window, cx);
        });

        let state_read = controller.read(cx);
        let input_entity = state_read.input.clone();
        let current_text = input_entity.read(cx).value();
        let text_len = current_text.encode_utf16().count();
        let expand_focus = state_read.expand_focus.clone();
        let expanded = self.expandable && self.expanded.unwrap_or(state_read.own_expanded);
        let gliding = state_read
            .gliding_until
            .is_some_and(|until| Instant::now() < until);
        let nudge_since = state_read.nudge_since;
        let message_since = state_read.message_since;

        let box_focused = (!self.disabled
            && (input_entity.focus_handle(cx).is_focused(window)
                || expand_focus.is_focused(window)))
            || self.pin_state.is_some_and(|p| p.focused);
        let pin_hover = self.pin_state.is_some_and(|p| p.hovered);

        let nudge_offset_x =
            nudge_offset(nudge_since, self.freeze_at.is_some(), reduce_motion, window);
        let (msg_opacity, msg_offset_y) = message_enter(
            message_since,
            self.freeze_at.is_some(),
            reduce_motion,
            window,
        );

        let focus_target = input_entity.clone();
        let head = field_head(
            self.label.clone(),
            false,
            self.optional,
            &look,
            is_disabled,
            Some(Box::new(move |window, cx| {
                focus_target.update(cx, |s, cx| s.focus(window, cx));
            })),
        );

        let hovered_rc = Rc::new(Cell::new(false));
        let box_paint = {
            let hovered_read = hovered_rc.clone();
            let look_c = look.clone();
            let disabled = self.disabled;
            let read_only = self.read_only;
            let radius = theme.radius;
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let hovered = pin_hover || hovered_read.get();
                    paint_field_box(
                        bounds,
                        radius,
                        &look_c,
                        disabled,
                        read_only,
                        effective_invalid,
                        box_focused,
                        hovered,
                        window,
                    );
                },
            )
            .absolute()
            .inset_0()
            .size_full()
        };

        let target_min_rows = if expanded {
            self.expanded_rows.max(self.min_rows)
        } else {
            self.min_rows
        };
        let target_min_h = BODY_LINE_HEIGHT * target_min_rows as f32 + PAD_Y * 2.;
        let anim_min_h = if self.freeze_at.is_some() || reduce_motion || !gliding {
            target_min_h
        } else {
            window.request_animation_frame();
            px(transition(
                (self.id.clone(), "ta-expand-h"),
                target_min_h.as_f32(),
                Transition::new(GLIDE_DURATION).easing(theme.ease.clone()),
                window,
                cx,
            ))
        };

        let input_font_family = if self.monospace {
            gpui_kit::component::Theme::global(cx)
                .mono_font_family
                .clone()
        } else {
            theme.font_family.clone()
        };

        let mut input_box = div()
            .id((self.id.clone(), "ta-box"))
            .relative()
            .w_full()
            .min_w_0()
            .min_h(anim_min_h)
            .flex()
            .when(self.disabled, |d| d.cursor_not_allowed())
            .when(!self.disabled && self.read_only, |d| d.cursor_default())
            .when(!self.disabled && !self.read_only, |d| d.cursor_text())
            .on_hover({
                let hovered_w = hovered_rc.clone();
                move |h, _, _| hovered_w.set(*h)
            })
            .child(box_paint);

        if nudge_offset_x != px(0.) {
            input_box = input_box.ml(nudge_offset_x).mr(-nudge_offset_x);
        }

        if !self.disabled {
            let focus_inp = input_entity.clone();
            input_box = input_box.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                focus_inp.update(cx, |s, cx| s.focus(window, cx));
            });
        }

        input_box = input_box.child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(input_font_family)
                .text_size(BODY_FONT_SIZE)
                .line_height(BODY_LINE_HEIGHT)
                .text_color(input_fg)
                .child(Textarea::new(&input_entity)),
        );

        if self.expandable && !self.disabled {
            let ctrl = controller.clone();
            let controlled_exp = self.expanded;
            let expand_hover = self.pin_state.is_some_and(|p| p.expand_hovered);
            let is_kb_focused = expand_focus.is_focused(window) && window.last_input_was_keyboard();
            let wash_bg = look.wash;
            let ink = look.ink;
            let icon_color = look.muted;
            let focus_ring = look.focus;

            input_box = input_box.child(
                div()
                    .id((self.id.clone(), "ta-expand"))
                    .absolute()
                    .top(EXPAND_BTN_OFFSET)
                    .right(EXPAND_BTN_OFFSET)
                    .size(EXPAND_BTN_SIZE)
                    .rounded(EXPAND_BTN_RADIUS)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(if expanded { "Less room" } else { "More room" })
                    .aria_toggled(if expanded {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                    .track_focus(&expand_focus)
                    .when(expand_hover, |d| d.bg(wash_bg))
                    .when(is_kb_focused, |d| d.border_2().border_color(focus_ring))
                    .hover(move |s| s.bg(wash_bg).text_color(ink))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        ctrl.update(cx, |s, cx| s.toggle_expanded(controlled_exp, window, cx));
                    })
                    .on_key_down({
                        let ctrl = controller.clone();
                        move |ev, window, cx| {
                            if !ev.keystroke.modifiers.modified()
                                && matches!(ev.keystroke.key.as_str(), "enter" | "space")
                            {
                                cx.stop_propagation();
                                window.prevent_default();
                                ctrl.update(cx, |s, cx| {
                                    s.toggle_expanded(controlled_exp, window, cx)
                                });
                            }
                        }
                    })
                    .child(CornerExpandGlyph {
                        expanded,
                        color: if expand_hover { ink } else { icon_color },
                    }),
            );
        }

        let show_count = self.counter && self.max_length.is_some();
        let foot_counter = self.max_length.filter(|_| show_count).map(|max_len| {
            let tone = if text_len > max_len {
                CounterTone::Over
            } else if text_len == max_len {
                CounterTone::Full
            } else {
                CounterTone::Faint
            };
            let formatted = format!(
                "{}/{}",
                paint::format_grouped(text_len as u64),
                paint::format_grouped(max_len as u64)
            );
            (SharedString::from(formatted), tone)
        });

        let foot = field_foot(
            message.map(|(_, t)| t),
            effective_invalid,
            foot_counter,
            COUNT_LINE_HEIGHT,
            msg_opacity,
            msg_offset_y,
            &look,
            is_disabled,
        );

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(ROW_GAP)
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(BODY_FONT_SIZE)
            .line_height(HEAD_WRAPPER_LINE_HEIGHT)
            .text_color(if is_disabled {
                look.ink.opacity(DISABLED_OPACITY)
            } else {
                look.ink
            })
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when_some(head, |d, h| d.child(h))
            .child(input_box)
            .when_some(foot, |d, f| d.child(f))
    }
}

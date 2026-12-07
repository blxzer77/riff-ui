//! riff-uiux `TextField`: a single-line input with optional label, `Optional` tag,
//! hint or error message, character counter, text or icon prefix and suffix, clear,
//! password-reveal, and copy buttons.

mod paint_icons;
mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, Context, Element, ElementId, Entity,
    FocusHandle, Focusable as _, Font, GlobalElementId, Hsla, InteractiveElement as _, IntoElement,
    LayoutId, MouseButton, ParentElement as _, Pixels, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Style, Styled, Subscription, Task, TextRun, Window, canvas,
    div, prelude::FluentBuilder as _, px, svg,
};

use crate::field::{
    CounterTone, DISABLED_OPACITY, FieldLook, MESSAGE_LINE_HEIGHT, ROW_GAP, field_foot, field_head,
    message_enter, nudge_offset, paint_field_box, truncate_utf16,
};
use crate::theme::RiffTheme;
use paint_icons::{ActionGlyph, ActionGlyphKind};
use style::{
    ACTION_PAIR_INSET, ACTION_RADIUS, AFFIX_ICON_SIZE, AFFIX_INSET, BODY_LINE_HEIGHT, BOX_GAP,
    CHECK_DRAW_DELAY, CHECK_DRAW_DURATION, COPY_RESET_TTL, DISABLED_BUTTON_OPACITY, Metrics,
    REVEAL_DURATION,
};

/// Text field height and typography scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextFieldSize {
    /// 32px high, 13px text.
    Sm,
    /// 36px high, 13.5px text (default).
    #[default]
    Md,
    /// 40px high, 14px text.
    Lg,
}

/// Content shown before (`prefix`) or after (`suffix`) the input value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextFieldAffix {
    /// Quiet inline text, e.g. `"acme.app/"` or `"USD"`.
    Text(SharedString),
    /// A 16px SVG asset path, e.g. `"icons/search.svg"`.
    Icon(SharedString),
}

impl TextFieldAffix {
    /// Text affix.
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self::Text(text.into())
    }

    /// 16px SVG icon affix.
    pub fn icon(path: impl Into<SharedString>) -> Self {
        Self::Icon(path.into())
    }
}

impl From<&'static str> for TextFieldAffix {
    fn from(value: &'static str) -> Self {
        Self::Text(value.into())
    }
}

impl From<String> for TextFieldAffix {
    fn from(value: String) -> Self {
        Self::Text(value.into())
    }
}

impl From<SharedString> for TextFieldAffix {
    fn from(value: SharedString) -> Self {
        Self::Text(value)
    }
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextFieldPinState {
    pub hovered: bool,
    pub focused: bool,
    pub action_focused: bool,
    pub revealed: Option<bool>,
    pub copied: Option<bool>,
}

type ChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
type ClearHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type SubmitHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Single-line text field matching `riff-uiux`'s `TextField`.
///
/// Built on `gpui-base`'s [`InputState`] editing engine with custom-drawn surface,
/// hover/focus/invalid edges, start-elided prefix, inline clear/password/copy
/// buttons, and hint/error/counter footer.
#[derive(IntoElement)]
pub struct TextField {
    id: ElementId,
    label: Option<SharedString>,
    optional: bool,
    required: bool,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    invalid: bool,
    prefix: Option<TextFieldAffix>,
    suffix: Option<TextFieldAffix>,
    size: TextFieldSize,
    clearable: bool,
    copyable: bool,
    password: bool,
    counter: bool,
    max_length: Option<usize>,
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
    on_clear: Option<ClearHandler>,
    on_submit: Option<SubmitHandler>,
    pin_state: Option<TextFieldPinState>,
    freeze_at: Option<Duration>,
}

impl TextField {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            optional: false,
            required: false,
            hint: None,
            error: None,
            invalid: false,
            prefix: None,
            suffix: None,
            size: TextFieldSize::Md,
            clearable: false,
            copyable: false,
            password: false,
            counter: false,
            max_length: None,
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
            on_clear: None,
            on_submit: None,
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

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        let h = hint.into();
        self.hint = (!h.is_empty()).then_some(h);
        self
    }

    /// Sets the error message and marks the field invalid when non-empty.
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

    /// Marks the field invalid without requiring an error message (`error={true}` in React).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn prefix(mut self, prefix: impl Into<TextFieldAffix>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    pub fn prefix_icon(mut self, icon: impl gpui_kit::assets::IconNamed) -> Self {
        self.prefix = Some(TextFieldAffix::Icon(icon.path()));
        self
    }

    pub fn suffix(mut self, suffix: impl Into<TextFieldAffix>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    pub fn suffix_icon(mut self, icon: impl gpui_kit::assets::IconNamed) -> Self {
        self.suffix = Some(TextFieldAffix::Icon(icon.path()));
        self
    }

    pub fn size(mut self, size: TextFieldSize) -> Self {
        self.size = size;
        self
    }

    pub fn small(mut self) -> Self {
        self.size = TextFieldSize::Sm;
        self
    }

    pub fn medium(mut self) -> Self {
        self.size = TextFieldSize::Md;
        self
    }

    pub fn large(mut self) -> Self {
        self.size = TextFieldSize::Lg;
        self
    }

    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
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

    pub fn on_clear(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }

    pub fn on_submit(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: TextFieldPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    /// Freezes looping/transition icons at a fixed timestamp for story previews.
    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

pub(crate) struct TextFieldController {
    input: Entity<InputState>,
    reveal_focus: FocusHandle,
    copy_focus: FocusHandle,
    revealed: bool,
    copied: bool,
    copied_since: Option<Instant>,
    clear_copy_task: Option<Task<()>>,
    did_auto_focus: bool,
    initialized: bool,
    was_invalid: bool,
    nudge_since: Option<Instant>,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
    reveal_since: Option<Instant>,
    suppress_change: Rc<Cell<bool>>,
    last_controlled_value: Option<SharedString>,
    last_placeholder: SharedString,
    last_disabled: bool,
    last_read_only: bool,
    last_masked: bool,
    max_length: Option<usize>,
    last_text: SharedString,
    on_change: Option<ChangeHandler>,
    on_clear: Option<ClearHandler>,
    on_submit: Option<SubmitHandler>,
    _sub: Subscription,
}

#[derive(Clone, Default)]
struct FrameSync {
    controlled_value: Option<SharedString>,
    placeholder: SharedString,
    a11y_label: Option<SharedString>,
    password: bool,
    disabled: bool,
    read_only: bool,
    invalid: bool,
    message_key: Option<(bool, SharedString)>,
    max_length: Option<usize>,
    auto_focus: bool,
    pin_revealed: Option<bool>,
    editor_style: InputEditorStyle,
    on_change: Option<ChangeHandler>,
    on_clear: Option<ClearHandler>,
    on_submit: Option<SubmitHandler>,
}

impl TextFieldController {
    fn new(
        initial_value: Option<SharedString>,
        password: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_text = initial_value.clone().unwrap_or_default();

        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).masked(password);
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
                InputEvent::PressEnter { .. } => {
                    if let Some(cb) = this.on_submit.clone() {
                        let val = this.input.read(cx).value();
                        cb(&val, window, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {
                    cx.notify();
                }
            },
        );

        Self {
            input,
            reveal_focus: cx.focus_handle().tab_stop(true),
            copy_focus: cx.focus_handle().tab_stop(true),
            revealed: false,
            copied: false,
            copied_since: None,
            clear_copy_task: None,
            did_auto_focus: false,
            initialized: false,
            was_invalid: false,
            nudge_since: None,
            last_message_key: None,
            message_since: None,
            reveal_since: None,
            suppress_change,
            last_controlled_value: None,
            last_placeholder: SharedString::default(),
            last_disabled: false,
            last_read_only: false,
            last_masked: password,
            max_length: None,
            last_text: initial_text,
            on_change: None,
            on_clear: None,
            on_submit: None,
            _sub: sub,
        }
    }

    fn sync_frame(&mut self, sync: FrameSync, window: &mut Window, cx: &mut Context<Self>) {
        self.on_change = sync.on_change;
        self.on_clear = sync.on_clear;
        self.on_submit = sync.on_submit;
        self.max_length = sync.max_length;

        if let Some(pinned) = sync.pin_revealed {
            self.revealed = pinned;
        }
        let effective_masked = sync.password && !self.revealed;

        let controlled_value = sync.controlled_value;
        if let Some(val) = controlled_value.clone() {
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
        let masked_changed = self.last_masked != effective_masked;
        let disabled_changed = self.last_disabled != sync.disabled;
        let readonly_changed = self.last_read_only != sync.read_only;
        self.last_placeholder = sync.placeholder.clone();
        self.last_masked = effective_masked;
        self.last_disabled = sync.disabled;
        self.last_read_only = sync.read_only;

        self.input.update(cx, |s, cx| {
            if ph_changed {
                s.set_placeholder(sync.placeholder.clone(), window, cx);
            }
            if masked_changed {
                s.set_masked(effective_masked, window, cx);
            }
            if disabled_changed {
                s.set_disabled(sync.disabled, cx);
            }
            if readonly_changed {
                s.set_readonly(sync.read_only, cx);
            }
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

    fn clear_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.suppress_change.set(true);
        self.input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.suppress_change.set(false);
        self.last_text = SharedString::default();
        if let Some(cb) = self.on_change.clone() {
            cb("", window, cx);
        }
        if let Some(cb) = self.on_clear.clone() {
            cb(window, cx);
        }
        cx.notify();
    }

    fn toggle_revealed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.revealed = !self.revealed;
        self.last_masked = !self.revealed;
        self.reveal_since = Some(Instant::now());
        self.input.update(cx, |s, cx| {
            s.set_masked(!self.revealed, window, cx);
        });
        cx.notify();
    }

    fn copy_value(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        self.copied = true;
        let now = Instant::now();
        self.copied_since = Some(now);
        let weak = cx.weak_entity();
        self.clear_copy_task = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(COPY_RESET_TTL).await;
            _ = weak.update(cx, |this, cx| {
                if this.copied_since == Some(now) {
                    this.copied = false;
                    this.copied_since = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
}

/// Start-elided text element (`…/workspaces/`) matching `.ui-tf__affix[data-side="start"]`
/// so the trailing portion next to the typed value remains visible under width pressure.
struct StartElidedText {
    text: SharedString,
    font: Font,
    font_size: Pixels,
    line_height: Pixels,
    color: Hsla,
}

impl IntoElement for StartElidedText {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for StartElidedText {
    type RequestLayoutState = f32;
    type PrepaintState = Option<(ShapedLine, Pixels)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let line = shape_single_line(&self.text, &self.font, self.font_size, self.color, window);
        let full_w = line.width.as_f32().ceil();

        let mut style = Style::default();
        style.size.width = px(full_w).into();
        style.min_size.width = px(0.).into();
        style.flex_shrink = 1.0;
        style.size.height = self.line_height.into();
        (window.request_layout(style, [], cx), full_w)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: Bounds<Pixels>,
        full_w: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        let max_w = bounds.size.width.as_f32();
        if max_w <= 0.5 {
            return None;
        }
        let chosen: SharedString = if *full_w <= max_w + 0.5 {
            self.text.clone()
        } else {
            fit_tail_with_ellipsis(
                &self.text,
                &self.font,
                self.font_size,
                self.color,
                max_w,
                window,
            )
        };
        let shaped = shape_single_line(&chosen, &self.font, self.font_size, self.color, window);
        Some((shaped, self.line_height))
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _full_w: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some((line, line_h)) = prepaint {
            let _ = line.paint(
                bounds.origin,
                *line_h,
                gpui_kit::TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    }
}

fn shape_single_line(
    text: &str,
    font: &Font,
    font_size: Pixels,
    color: Hsla,
    window: &mut Window,
) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(SharedString::from(text.to_owned()), font_size, &[run], None)
}

fn fit_tail_with_ellipsis(
    text: &str,
    font: &Font,
    font_size: Pixels,
    color: Hsla,
    max_w: f32,
    window: &mut Window,
) -> SharedString {
    let indices: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let mut lo = 0usize;
    let mut hi = indices.len();
    let mut best: Option<SharedString> = None;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let candidate = if mid < indices.len() {
            format!("…{}", &text[indices[mid]..])
        } else {
            "…".to_owned()
        };
        let w = shape_single_line(&candidate, font, font_size, color, window)
            .width
            .as_f32();
        if w <= max_w {
            best = Some(candidate.into());
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    best.unwrap_or_else(|| SharedString::from("…"))
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = FieldLook::from_theme(&theme);
        let metrics = Metrics::of(self.size, &theme);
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
        let controller = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            TextFieldController::new(init_val, self.password, window, cx)
        });

        let is_disabled = self.disabled;
        let opacity_mul = if is_disabled { DISABLED_OPACITY } else { 1.0 };
        let dim = move |c: Hsla| {
            if is_disabled {
                c.opacity(DISABLED_OPACITY)
            } else {
                c
            }
        };
        // `gpui_base`'s `TextElement` multiplies `foreground` and `muted_foreground` by `0.5`
        // when `state.disabled` is true. Scaling by `0.55 / 0.5 = 1.1` lands on exact CSS `0.55`.
        let input_color_mul = if self.disabled {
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
            placeholder: placeholder.clone(),
            a11y_label,
            password: self.password,
            disabled: self.disabled,
            read_only: self.read_only,
            invalid: effective_invalid,
            message_key: message.clone(),
            max_length: self.max_length,
            auto_focus: self.auto_focus,
            pin_revealed: self.pin_state.and_then(|p| p.revealed),
            editor_style,
            on_change: self.on_change.clone(),
            on_clear: self.on_clear.clone(),
            on_submit: self.on_submit.clone(),
        };
        controller.update(cx, |s, cx| {
            s.sync_frame(sync, window, cx);
        });

        let state_read = controller.read(cx);
        let input_entity = state_read.input.clone();
        let current_text = input_entity.read(cx).value();
        let text_len = current_text.encode_utf16().count();
        let revealed = state_read.revealed;
        let copied = self
            .pin_state
            .and_then(|p| p.copied)
            .unwrap_or(state_read.copied);
        let copied_since = state_read.copied_since;
        let reveal_focus = state_read.reveal_focus.clone();
        let copy_focus = state_read.copy_focus.clone();
        let reveal_since = state_read.reveal_since;
        let nudge_since = state_read.nudge_since;
        let message_since = state_read.message_since;

        let input_focused = input_entity.focus_handle(cx).is_focused(window);
        let action_focused = reveal_focus.is_focused(window) || copy_focus.is_focused(window);
        let box_focused = (!self.disabled && (input_focused || action_focused))
            || self.pin_state.is_some_and(|p| p.focused);
        let pin_hover = self.pin_state.is_some_and(|p| p.hovered);

        let show_clear =
            self.clearable && !self.disabled && !self.read_only && !current_text.is_empty();
        let show_reveal = self.password && !self.disabled;
        let show_copy = self.copyable;
        let has_actions = show_clear || show_reveal || show_copy;
        let show_count = self.counter && self.max_length.is_some();

        let nudge_offset_x =
            nudge_offset(nudge_since, self.freeze_at.is_some(), reduce_motion, window);

        // Checkmark stroke draw-in progress (320ms after 60ms delay).
        let check_progress = if copied {
            if let Some(at) = self.freeze_at {
                if at <= CHECK_DRAW_DELAY {
                    0.0
                } else {
                    ((at - CHECK_DRAW_DELAY).as_secs_f32() / CHECK_DRAW_DURATION.as_secs_f32())
                        .clamp(0., 1.)
                }
            } else if reduce_motion {
                1.0
            } else if let Some(since) = copied_since {
                let elapsed = since.elapsed();
                if elapsed < CHECK_DRAW_DELAY + CHECK_DRAW_DURATION {
                    window.request_animation_frame();
                }
                if elapsed <= CHECK_DRAW_DELAY {
                    0.0
                } else {
                    ((elapsed - CHECK_DRAW_DELAY).as_secs_f32() / CHECK_DRAW_DURATION.as_secs_f32())
                        .clamp(0., 1.)
                }
            } else {
                1.0
            }
        } else {
            0.0
        };

        // Subtle opacity reveal for password toggle (approximate CSS blur reveal without filter).
        let input_reveal_alpha = if self.freeze_at.is_some() || reduce_motion {
            1.0
        } else if let Some(since) = reveal_since {
            let elapsed = since.elapsed();
            if elapsed < REVEAL_DURATION {
                window.request_animation_frame();
                let t = elapsed.as_secs_f32() / REVEAL_DURATION.as_secs_f32();
                0.45 + 0.55 * t
            } else {
                1.0
            }
        } else {
            1.0
        };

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
            let radius = metrics.radius;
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

        let pad_right = if has_actions {
            (metrics.pad_x - px(6.)).max(px(0.))
        } else {
            metrics.pad_x
        };
        let has_affix = self.prefix.is_some() || self.suffix.is_some();

        let render_font = Font {
            family: theme.font_family.clone(),
            ..window.text_style().font()
        };

        let mut input_box = div()
            .id((self.id.clone(), "tf-box"))
            .relative()
            .w_full()
            .min_w_0()
            .h(metrics.height)
            .pl(metrics.pad_x)
            .pr(pad_right)
            .flex()
            .items_center()
            .gap(BOX_GAP)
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

        if let Some(prefix) = self.prefix {
            let prefix_el = render_affix(
                prefix,
                true,
                metrics.font_size,
                dim(look.muted),
                render_font.clone(),
            );
            input_box = input_box.child(prefix_el);
        }

        let input_font_family = if self.monospace {
            gpui_kit::component::Theme::global(cx)
                .mono_font_family
                .clone()
        } else {
            theme.font_family.clone()
        };

        let ctrl_key = controller.clone();
        let mut input_slot = div()
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .font_family(input_font_family)
            .text_size(metrics.font_size)
            .line_height(BODY_LINE_HEIGHT)
            .text_color(input_fg)
            .when(input_reveal_alpha < 0.999, |d| {
                d.opacity(input_reveal_alpha)
            })
            .when(has_affix, |d| d.min_w(metrics.font_size * 6.0))
            .when(!has_affix, |d| d.min_w_0())
            .child(Input::new(&input_entity));

        if show_clear {
            input_slot = input_slot.on_key_down(move |ev, window, cx| {
                if ev.keystroke.key == "escape" && !ev.keystroke.modifiers.modified() {
                    cx.stop_propagation();
                    ctrl_key.update(cx, |s, cx| s.clear_value(window, cx));
                }
            });
        }

        input_box = input_box.child(input_slot);

        if let Some(suffix) = self.suffix {
            let suffix_el = render_affix(
                suffix,
                false,
                metrics.font_size,
                dim(look.muted),
                render_font,
            );
            input_box = input_box.child(suffix_el);
        }

        let mut action_idx = 0usize;
        if show_clear {
            let ctrl = controller.clone();
            let btn = action_button(
                (self.id.clone(), "tf-clear"),
                "Clear",
                metrics.action_size,
                false,
                false,
                action_idx > 0,
                None,
                look.clone(),
                opacity_mul,
                ActionGlyphKind::Clear,
                false,
                self.pin_state.is_some_and(|p| p.action_focused),
                window,
                move |window, cx| ctrl.update(cx, |s, cx| s.clear_value(window, cx)),
            );
            input_box = input_box.child(btn);
            action_idx += 1;
        }

        if show_reveal {
            let ctrl = controller.clone();
            let glyph = if revealed {
                ActionGlyphKind::EyeOff
            } else {
                ActionGlyphKind::Eye
            };
            let btn = action_button(
                (self.id.clone(), "tf-reveal"),
                if revealed {
                    "Hide password"
                } else {
                    "Show password"
                },
                metrics.action_size,
                false,
                false,
                action_idx > 0,
                Some((&reveal_focus, Some(revealed))),
                look.clone(),
                opacity_mul,
                glyph,
                false,
                self.pin_state.is_some_and(|p| p.action_focused),
                window,
                move |window, cx| ctrl.update(cx, |s, cx| s.toggle_revealed(window, cx)),
            );
            input_box = input_box.child(btn);
            action_idx += 1;
        }

        if show_copy {
            let ctrl = controller.clone();
            let copy_disabled = self.disabled || current_text.is_empty();
            let glyph = if copied {
                ActionGlyphKind::Check(check_progress)
            } else {
                ActionGlyphKind::Copy
            };
            let btn = action_button(
                (self.id.clone(), "tf-copy"),
                if copied { "Copied" } else { "Copy" },
                metrics.action_size,
                copy_disabled,
                copied,
                action_idx > 0,
                Some((&copy_focus, None)),
                look.clone(),
                opacity_mul,
                glyph,
                self.copyable && show_reveal,
                self.pin_state.is_some_and(|p| p.action_focused),
                window,
                move |_, cx| ctrl.update(cx, |s, cx| s.copy_value(cx)),
            );
            input_box = input_box.child(btn);
        }

        let foot_counter = self.max_length.filter(|_| show_count).map(|max_len| {
            let tone = if text_len > max_len {
                CounterTone::Over
            } else if text_len == max_len {
                CounterTone::Full
            } else {
                CounterTone::Faint
            };
            (SharedString::from(format!("{text_len}/{max_len}")), tone)
        });

        let foot = field_foot(
            message.map(|(_, t)| t),
            effective_invalid,
            foot_counter,
            MESSAGE_LINE_HEIGHT,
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
            .text_size(metrics.font_size)
            .line_height(BODY_LINE_HEIGHT)
            .text_color(dim(look.ink))
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when_some(head, |d, h| d.child(h))
            .child(input_box)
            .when_some(foot, |d, f| d.child(f))
    }
}

fn render_affix(
    affix: TextFieldAffix,
    is_start: bool,
    font_size: Pixels,
    color: Hsla,
    font: Font,
) -> AnyElement {
    match affix {
        TextFieldAffix::Icon(path) => div()
            .flex_none()
            .flex()
            .items_center()
            .text_color(color)
            .child(
                svg()
                    .path(path)
                    .size(AFFIX_ICON_SIZE)
                    .flex_none()
                    .text_color(color),
            )
            .into_any_element(),
        TextFieldAffix::Text(text) => {
            if is_start {
                div()
                    .flex()
                    .flex_shrink(1.0)
                    .items_center()
                    .min_w_0()
                    .max_w(gpui_kit::relative(0.70))
                    .mr(AFFIX_INSET)
                    .overflow_hidden()
                    .child(StartElidedText {
                        text,
                        font,
                        font_size,
                        line_height: BODY_LINE_HEIGHT,
                        color,
                    })
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_shrink(1.0)
                    .items_center()
                    .min_w_0()
                    .max_w(gpui_kit::relative(0.40))
                    .ml(AFFIX_INSET)
                    .text_size(font_size)
                    .line_height(BODY_LINE_HEIGHT)
                    .text_color(color)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .truncate()
                    .child(text)
                    .into_any_element()
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn action_button(
    id: impl Into<ElementId>,
    label: &'static str,
    size: Pixels,
    disabled: bool,
    copied: bool,
    has_prev: bool,
    focus_and_pressed: Option<(&FocusHandle, Option<bool>)>,
    look: FieldLook,
    parent_opacity: f32,
    glyph: ActionGlyphKind,
    _suppress_ring: bool,
    pin_focus: bool,
    window: &mut Window,
    on_activate: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let icon_color = if copied { look.success } else { look.muted }.opacity(
        parent_opacity
            * if disabled {
                DISABLED_BUTTON_OPACITY
            } else {
                1.0
            },
    );

    let wash_bg = look.wash.opacity(parent_opacity);
    let hover_ink = look.ink.opacity(parent_opacity);
    let focus_ring = look.focus.opacity(parent_opacity);

    let is_keyboard_focused = focus_and_pressed
        .is_some_and(|(fh, _)| fh.is_focused(window) && window.last_input_was_keyboard())
        || (focus_and_pressed.is_some() && pin_focus);

    let btn = div()
        .id(id)
        .relative()
        .flex_none()
        .size(size)
        .rounded(ACTION_RADIUS)
        .flex()
        .items_center()
        .justify_center()
        .role(Role::Button)
        .aria_label(label)
        .when(has_prev, |d| d.ml(ACTION_PAIR_INSET))
        .when_some(focus_and_pressed, |d, (fh, pressed)| {
            d.track_focus(fh).when_some(pressed, |d, p| {
                d.aria_toggled(if p {
                    gpui_kit::accesskit::Toggled::True
                } else {
                    gpui_kit::accesskit::Toggled::False
                })
            })
        })
        .when(is_keyboard_focused, |d| {
            d.border_2().border_color(focus_ring)
        })
        .when(disabled, |d| d.cursor_default())
        .when(!disabled, |d| {
            let on_click = Rc::new(on_activate);
            let on_key = on_click.clone();
            d.cursor_pointer()
                .hover(move |s| s.bg(wash_bg).text_color(hover_ink))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_click(window, cx);
                })
                .on_key_down(move |ev, window, cx| {
                    if !ev.keystroke.modifiers.modified()
                        && matches!(ev.keystroke.key.as_str(), "enter" | "space")
                    {
                        cx.stop_propagation();
                        window.prevent_default();
                        on_key(window, cx);
                    }
                })
        })
        .child(ActionGlyph::new(glyph, icon_color));

    btn.into_any_element()
}

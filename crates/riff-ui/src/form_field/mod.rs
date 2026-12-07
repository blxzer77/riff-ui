//! riff-uiux `FormField`: consistent label (with quiet `*` or `Optional`), hint/error slot,
//! and right-aligned counter framing any arbitrary control.

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::field::{
    CounterTone, DISABLED_OPACITY, FieldLook, HEAD_LINE_HEIGHT, MESSAGE_LINE_HEIGHT, ROW_GAP,
    field_foot, field_head, message_enter,
};
use crate::theme::RiffTheme;

/// Wrapper frame around any form control, matching `riff-uiux`'s `FormField`.
#[derive(IntoElement)]
pub struct FormField {
    id: ElementId,
    label: Option<SharedString>,
    required: bool,
    optional: bool,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    invalid: bool,
    counter: Option<SharedString>,
    disabled: bool,
    width: Option<Pixels>,
    children: Vec<AnyElement>,
    freeze_at: Option<Duration>,
}

impl FormField {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            required: false,
            optional: false,
            hint: None,
            error: None,
            invalid: false,
            counter: None,
            disabled: false,
            width: None,
            children: Vec::new(),
            freeze_at: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Appends a quiet `*` after the label.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Shows `"Optional"` beside the label when `required` is false.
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

    pub fn counter(mut self, counter: impl Into<SharedString>) -> Self {
        let c = counter.into();
        self.counter = (!c.is_empty()).then_some(c);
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

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

impl ParentElement for FormField {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

#[derive(Default)]
struct FormFieldController {
    initialized: bool,
    last_message_key: Option<(bool, SharedString)>,
    message_since: Option<Instant>,
}

impl RenderOnce for FormField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = FieldLook::from_theme(&theme);
        let reduce_motion = cx.reduce_motion();

        let effective_invalid = self.invalid || self.error.is_some();
        let message: Option<(bool, SharedString)> = if let Some(err) = &self.error {
            Some((true, err.clone()))
        } else {
            self.hint.as_ref().map(|h| (false, h.clone()))
        };

        let state =
            window.use_keyed_state(self.id.clone(), cx, |_, _| FormFieldController::default());
        let message_since = state.update(cx, |s, _| {
            if s.initialized && message != s.last_message_key && message.is_some() {
                s.message_since = Some(Instant::now());
            }
            s.last_message_key = message.clone();
            s.initialized = true;
            s.message_since
        });

        let (msg_opacity, msg_offset_y) = message_enter(
            message_since,
            self.freeze_at.is_some(),
            reduce_motion,
            window,
        );

        let head = field_head(self.label, self.required, self.optional, &look, false, None);
        let foot_counter = self.counter.map(|c| (c, CounterTone::Faint));
        let foot = field_foot(
            message.map(|(_, t)| t),
            effective_invalid,
            foot_counter,
            MESSAGE_LINE_HEIGHT,
            msg_opacity,
            msg_offset_y,
            &look,
            false,
        );

        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(ROW_GAP)
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(HEAD_LINE_HEIGHT)
            .text_color(look.ink)
            .when(self.disabled, |d| d.opacity(DISABLED_OPACITY))
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .when_some(head, |d, h| d.child(h))
            .children(self.children)
            .when_some(foot, |d, f| d.child(f))
    }
}

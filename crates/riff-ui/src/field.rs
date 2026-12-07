//! Shared form-field look, label/optional/required header, hint/error/counter footer,
//! and bordered input-box painting used by `text_field`, `text_area`, `form_field`, and
//! Phase 3 picker inputs.

use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, FontWeight, Hsla, InteractiveElement as _, MouseButton,
    ParentElement as _, Pixels, SharedString, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::paint::{self, Fill, Scale};
use crate::theme::{RiffTheme, ThemeMode};

pub(crate) const ROW_GAP: Pixels = px(7.);
pub(crate) const HEAD_GAP: Pixels = px(6.);
pub(crate) const HEAD_PAD_X: Pixels = px(2.);
pub(crate) const LABEL_FONT_SIZE: Pixels = px(13.);
pub(crate) const OPTIONAL_FONT_SIZE: Pixels = px(12.);
pub(crate) const OPTIONAL_LINE_HEIGHT: Pixels = px(16.);
pub(crate) const HEAD_LINE_HEIGHT: Pixels = px(20.);
pub(crate) const FOOT_GAP: Pixels = px(12.);
pub(crate) const FOOT_PAD_X: Pixels = px(2.);
pub(crate) const MESSAGE_FONT_SIZE: Pixels = px(12.5);
pub(crate) const MESSAGE_LINE_HEIGHT: Pixels = px(17.);
pub(crate) const COUNT_FONT_SIZE: Pixels = px(12.);
pub(crate) const DISABLED_OPACITY: f32 = 0.55;

pub(crate) const NUDGE_DURATION: Duration = Duration::from_millis(320);
pub(crate) const MESSAGE_DURATION: Duration = Duration::from_millis(260);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CounterTone {
    Faint,
    Full,
    Over,
}

#[derive(Clone, Debug)]
pub(crate) struct FieldLook {
    pub ink: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub surface: Hsla,
    pub line: Hsla,
    pub edge: Hsla,
    pub edge_focus: Hsla,
    pub wash: Hsla,
    pub readonly: Hsla,
    pub danger: Hsla,
    pub danger_edge: Hsla,
    pub danger_edge_focus: Hsla,
    pub danger_wash: Hsla,
    pub success: Hsla,
    pub focus: Hsla,
    pub drop_shadow: BoxShadow,
}

impl FieldLook {
    pub fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            ink: theme.ink,
            text: if dark {
                paint::hex(0xc8c8cc)
            } else {
                paint::hex(0x404040)
            },
            muted: theme.muted,
            faint: theme.placeholder,
            surface: theme.surface,
            line: theme.border,
            edge: theme.border_strong,
            edge_focus: theme.border_strong,
            wash: if dark {
                paint::hex(0x26262a)
            } else {
                paint::hex(0xf4f4f5)
            },
            readonly: if dark {
                paint::hex(0x151517)
            } else {
                paint::hex(0xfafafa)
            },
            danger: theme.danger,
            danger_edge: if dark {
                theme.red.opacity(0.45)
            } else {
                paint::hex(0xff8a7a)
            },
            danger_edge_focus: if dark {
                paint::rgba(255, 99, 105, 0.75)
            } else {
                paint::hex(0xf04438)
            },
            danger_wash: theme.red.opacity(if dark { 0.06 } else { 0.04 }),
            success: theme.success,
            focus: theme.focus,
            drop_shadow: crate::theme::css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.04)),
        }
    }
}

pub(crate) fn ring_shadow(color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: Default::default(),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    }
}

/// Paints the shared input surface, 1px outside border ring, and bottom elevation shadow.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_field_box(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    look: &FieldLook,
    disabled: bool,
    read_only: bool,
    invalid: bool,
    focused: bool,
    hovered: bool,
    window: &mut Window,
) {
    let dim = |c: Hsla| {
        if disabled {
            c.opacity(DISABLED_OPACITY)
        } else {
            c
        }
    };
    let bg_fill = if disabled || read_only {
        dim(look.readonly)
    } else if invalid {
        look.danger_wash
    } else {
        look.surface
    };
    let ring_color = if disabled || read_only {
        dim(look.line)
    } else if invalid {
        if focused {
            look.danger_edge_focus
        } else {
            look.danger_edge
        }
    } else if focused {
        look.edge_focus
    } else if hovered {
        look.edge
    } else {
        look.line
    };

    let mut shadows = vec![ring_shadow(ring_color)];
    if !disabled && !read_only {
        shadows.push(look.drop_shadow.clone());
    }

    paint::paint_box(
        bounds,
        radius,
        px(0.),
        Fill::Solid(bg_fill),
        Hsla::transparent_black(),
        &shadows,
        Scale {
            center: bounds.center(),
            factor: 1.0,
        },
        bg_fill.a < 1.0,
        window,
    );
}

pub(crate) type HeadClickHandler = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// Builds the field header (`label`, optional quiet `*`, optional `"Optional"` tag).
pub(crate) fn field_head(
    label: Option<SharedString>,
    required_mark: bool,
    optional: bool,
    look: &FieldLook,
    disabled: bool,
    on_click: Option<HeadClickHandler>,
) -> Option<AnyElement> {
    let lbl = label?;
    let dim = |c: Hsla| {
        if disabled {
            c.opacity(DISABLED_OPACITY)
        } else {
            c
        }
    };
    let mut row = div()
        .w_full()
        .min_w_0()
        .flex()
        .items_baseline()
        .gap(HEAD_GAP)
        .px(HEAD_PAD_X);

    if !disabled && let Some(cb) = on_click {
        row = row.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cb(window, cx);
        });
    }

    let label_el = div()
        .min_w_0()
        .flex()
        .items_baseline()
        .text_size(LABEL_FONT_SIZE)
        .line_height(HEAD_LINE_HEIGHT)
        .font_weight(FontWeight::MEDIUM)
        .text_color(dim(look.ink))
        .child(lbl)
        .when(required_mark, |d| {
            d.child(
                div()
                    .flex_none()
                    .ml(px(2.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(dim(look.muted))
                    .child("*"),
            )
        });

    row = row.child(label_el);
    if optional && !required_mark {
        row = row.child(
            div()
                .flex_none()
                .text_size(OPTIONAL_FONT_SIZE)
                .line_height(OPTIONAL_LINE_HEIGHT)
                .font_weight(FontWeight::NORMAL)
                .text_color(dim(look.muted))
                .child("Optional"),
        );
    }

    Some(gpui_kit::IntoElement::into_any_element(row))
}

/// Builds the field footer (`hint` / `error` message and right-aligned tabular `counter`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn field_foot(
    message: Option<SharedString>,
    invalid: bool,
    counter: Option<(SharedString, CounterTone)>,
    count_line_height: Pixels,
    msg_opacity: f32,
    msg_offset_y: Pixels,
    look: &FieldLook,
    disabled: bool,
) -> Option<AnyElement> {
    if message.is_none() && counter.is_none() {
        return None;
    }
    let dim = |c: Hsla| {
        if disabled {
            c.opacity(DISABLED_OPACITY)
        } else {
            c
        }
    };

    let msg_el = message.map(|text| {
        let msg_color = if invalid { look.danger } else { look.muted };
        div()
            .flex_1()
            .min_w_0()
            .text_size(MESSAGE_FONT_SIZE)
            .line_height(MESSAGE_LINE_HEIGHT)
            .text_color(dim(msg_color))
            .when(msg_opacity < 0.999, |d| d.opacity(msg_opacity))
            .when(msg_offset_y != px(0.), |d| d.mt(msg_offset_y))
            .child(text)
    });

    let count_el = counter.map(|(text, tone)| {
        let count_color = match tone {
            CounterTone::Faint => look.faint,
            CounterTone::Full => look.text,
            CounterTone::Over => look.danger,
        };
        let mut el = div()
            .flex_none()
            .ml_auto()
            .text_size(COUNT_FONT_SIZE)
            .line_height(count_line_height)
            .text_color(dim(count_color))
            .child(text);
        el.style().text.font_features = Some(paint::tabular_figures());
        el
    });

    let foot = div()
        .w_full()
        .min_w_0()
        .flex()
        .items_start()
        .gap(FOOT_GAP)
        .px(FOOT_PAD_X)
        .when_some(msg_el, |d, m| d.child(m))
        .when_some(count_el, |d, c| d.child(c));

    Some(gpui_kit::IntoElement::into_any_element(foot))
}

pub(crate) fn nudge_offset(
    nudge_since: Option<Instant>,
    freeze: bool,
    reduce_motion: bool,
    window: &mut Window,
) -> Pixels {
    if freeze || reduce_motion {
        return px(0.);
    }
    let Some(since) = nudge_since else {
        return px(0.);
    };
    let elapsed = since.elapsed();
    if elapsed >= NUDGE_DURATION {
        return px(0.);
    }
    window.request_animation_frame();
    let t = elapsed.as_secs_f32() / NUDGE_DURATION.as_secs_f32();
    if t < 0.30 {
        px(-3.0 * (t / 0.30))
    } else if t < 0.65 {
        px(-3.0 + 5.0 * ((t - 0.30) / 0.35))
    } else {
        px(2.0 * (1.0 - (t - 0.65) / 0.35))
    }
}

pub(crate) fn message_enter(
    message_since: Option<Instant>,
    freeze: bool,
    reduce_motion: bool,
    window: &mut Window,
) -> (f32, Pixels) {
    if freeze || reduce_motion {
        return (1.0, px(0.));
    }
    let Some(since) = message_since else {
        return (1.0, px(0.));
    };
    let elapsed = since.elapsed();
    if elapsed >= MESSAGE_DURATION {
        return (1.0, px(0.));
    }
    window.request_animation_frame();
    let t = elapsed.as_secs_f32() / MESSAGE_DURATION.as_secs_f32();
    (t, px(-3.0 * (1.0 - t)))
}

/// Truncates `s` at the largest character boundary fitting `max_units` UTF-16 code units.
pub(crate) fn truncate_utf16(s: &str, max_units: usize) -> &str {
    let mut used = 0usize;
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        let len = ch.len_utf16();
        if used + len > max_units {
            break;
        }
        used += len;
        end = idx + ch.len_utf8();
    }
    &s[..end]
}

//! riff-uiux `Switch`: 32×20 (or 26×16 `sm`) pill toggle with spring thumb glide,
//! press stretch, and `Start`/`End` label placement, backed by [`gpui_base::switch::Switch`].

#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{self, Easing, Transition, transition};
use gpui_kit::{
    App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, MouseButton, MouseUpEvent,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled,
    Window, canvas, div, point, prelude::FluentBuilder as _, px, size,
};

use crate::paint::{self, Fill, Scale, mix};
use crate::theme::{RiffTheme, ThemeMode, css_shadow};

const CONTROL_HEIGHT: Pixels = px(20.);
const DISABLED_OPACITY: f32 = 0.5;
const TRACK_DURATION: Duration = Duration::from_millis(200);
const THUMB_MOVE_DURATION: Duration = Duration::from_millis(260);
const THUMB_STRETCH_DURATION: Duration = Duration::from_millis(160);

/// Size preset for [`Switch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SwitchSize {
    /// 26×16 track.
    Sm,
    /// 32×20 track (default).
    #[default]
    Md,
}

impl SwitchSize {
    fn dims(self) -> (f32, f32) {
        match self {
            Self::Sm => (26., 16.),
            Self::Md => (32., 20.),
        }
    }
}

/// Position of the switch control relative to its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SwitchPlacement {
    #[default]
    Start,
    /// Text on the left, switch pushed to the trailing edge (settings rows).
    End,
}

/// Pinned visual state used by riff-story to match static reference captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SwitchPinState {
    pub hovered: bool,
    pub active: bool,
    pub focused: bool,
}

type ChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// Toggle switch matching `riff-uiux`'s `Switch`.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: Option<SharedString>,
    description: Option<SharedString>,
    placement: SwitchPlacement,
    size: SwitchSize,
    checked: Option<bool>,
    default_checked: bool,
    disabled: bool,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    pin_state: Option<SwitchPinState>,
    freeze_at: Option<Duration>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            description: None,
            placement: SwitchPlacement::Start,
            size: SwitchSize::Md,
            checked: None,
            default_checked: false,
            disabled: false,
            width: None,
            accessibility_label: None,
            on_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        let d = description.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }

    pub fn placement(mut self, placement: SwitchPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn size(mut self, size: SwitchSize) -> Self {
        self.size = size;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn default_checked(mut self, default_checked: bool) -> Self {
        self.default_checked = default_checked;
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

    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: SwitchPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

#[derive(Default)]
struct SwitchController {
    initialized: bool,
    inner_checked: bool,
    hovered: bool,
    active: bool,
}

#[derive(Clone)]
struct SwitchLook {
    ink: Hsla,
    subtle: Hsla,
    off: Hsla,
    off_hover: Hsla,
    on: Hsla,
    on_hover: Hsla,
    thumb: Hsla,
    thumb_checked: Hsla,
    thumb_shadow: Option<gpui_kit::BoxShadow>,
    focus: Hsla,
}

impl SwitchLook {
    fn from_theme(theme: &RiffTheme) -> Self {
        let dark = theme.mode == ThemeMode::Dark;
        Self {
            ink: theme.ink,
            subtle: theme.muted,
            off: if dark {
                paint::hex(0x3a3a3f)
            } else {
                paint::hex(0xe2e2e2)
            },
            off_hover: if dark {
                paint::hex(0x46464c)
            } else {
                paint::hex(0xd4d4d8)
            },
            on: theme.primary,
            on_hover: if dark {
                paint::hex(0xd4d4d8)
            } else {
                paint::hex(0x2e2e2e)
            },
            thumb: paint::hex(0xffffff),
            thumb_checked: if dark {
                paint::hex(0x161618)
            } else {
                paint::hex(0xffffff)
            },
            thumb_shadow: if dark {
                None
            } else {
                Some(css_shadow(1., 2., 0., paint::rgba(0, 0, 0, 0.2)))
            },
            focus: theme.focus,
        }
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = SwitchLook::from_theme(&theme);
        let dark = theme.mode == ThemeMode::Dark;
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let state_entity =
            window.use_keyed_state(self.id.clone(), cx, |_, _| SwitchController::default());
        let focus_handle = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();

        let (inner_checked, ctrl_hovered, ctrl_active) = state_entity.update(cx, |ctrl, _| {
            if !ctrl.initialized {
                ctrl.inner_checked = self.default_checked;
                ctrl.initialized = true;
            }
            (ctrl.inner_checked, ctrl.hovered, ctrl.active)
        });

        let effective_checked = self.checked.unwrap_or(inner_checked);
        let hovered = !self.disabled
            && (ctrl_hovered || self.pin_state.is_some_and(|p| p.hovered || p.active));
        let active = !self.disabled && (ctrl_active || self.pin_state.is_some_and(|p| p.active));
        let focused = !self.disabled
            && ((focus_handle.is_focused(window) && window.last_input_was_keyboard())
                || self.pin_state.is_some_and(|p| p.focused));

        let checked_t = if frozen || reduce_motion {
            if effective_checked { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "checked"),
                if effective_checked { 1. } else { 0. },
                Transition::new(THUMB_MOVE_DURATION).easing(theme.ease.clone()),
                window,
                cx,
            )
        };
        let track_t = if frozen || reduce_motion {
            if effective_checked { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "track"),
                if effective_checked { 1. } else { 0. },
                Transition::new(TRACK_DURATION).easing(Easing::Ease),
                window,
                cx,
            )
        };
        let hover_t = if frozen || reduce_motion {
            if hovered { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "hover"),
                if hovered { 1. } else { 0. },
                Transition::new(TRACK_DURATION).easing(Easing::Ease),
                window,
                cx,
            )
        };
        let active_t = if frozen || reduce_motion {
            if active { 1. } else { 0. }
        } else {
            transition(
                (self.id.clone(), "active"),
                if active { 1. } else { 0. },
                Transition::new(THUMB_STRETCH_DURATION).easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let (track_w, track_h) = self.size.dims();
        let off_color = mix(look.off, look.off_hover, hover_t);
        let on_color = mix(look.on, look.on_hover, hover_t);
        let track_bg = mix(off_color, on_color, track_t);
        let thumb_bg = mix(look.thumb, look.thumb_checked, checked_t);

        let mut thumb_shadows = Vec::new();
        if let Some(sh) = look.thumb_shadow {
            thumb_shadows.push(sh);
        } else if dark && !effective_checked {
            // Light mode always has shadow; dark mode only drops shadow when checked.
            thumb_shadows.push(css_shadow(
                1.,
                2.,
                0.,
                paint::rgba(0, 0, 0, 0.2 * (1. - checked_t)),
            ));
        }

        let focus_color = look.focus;
        let control = div()
            .w(px(track_w))
            .h(CONTROL_HEIGHT)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div().w(px(track_w)).h(px(track_h)).child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let track_bounds = Bounds::new(
                                point(
                                    bounds.origin.x + (bounds.size.width - px(track_w)) * 0.5,
                                    bounds.origin.y + (bounds.size.height - px(track_h)) * 0.5,
                                ),
                                size(px(track_w), px(track_h)),
                            );
                            let track_radius = px(track_h * 0.5);
                            let track_scale = Scale {
                                center: track_bounds.center(),
                                factor: 1.0,
                            };
                            paint::paint_box(
                                track_bounds,
                                track_radius,
                                px(0.),
                                Fill::Solid(track_bg),
                                Hsla::transparent_black(),
                                &[],
                                track_scale,
                                false,
                                window,
                            );

                            let thumb_h = track_h - 4.;
                            let rest_w = thumb_h;
                            let active_w = track_h + 1.;
                            let thumb_w = rest_w + (active_w - rest_w) * active_t;
                            let rest_x = (track_w - track_h) * checked_t;
                            let active_x = (track_w - track_h - 5.).max(0.) * checked_t;
                            let thumb_x = 2. + rest_x + (active_x - rest_x) * active_t;
                            let thumb_bounds = Bounds::new(
                                point(
                                    track_bounds.origin.x + px(thumb_x),
                                    track_bounds.origin.y + px(2.),
                                ),
                                size(px(thumb_w), px(thumb_h)),
                            );
                            paint::paint_box(
                                thumb_bounds,
                                px(thumb_h * 0.5),
                                px(0.),
                                Fill::Solid(thumb_bg),
                                Hsla::transparent_black(),
                                &thumb_shadows,
                                Scale {
                                    center: thumb_bounds.center(),
                                    factor: 1.0,
                                },
                                false,
                                window,
                            );

                            if focused {
                                paint::paint_focus_ring(
                                    track_bounds,
                                    track_radius,
                                    focus_color,
                                    track_scale,
                                    window,
                                );
                            }
                        },
                    )
                    .size_full(),
                ),
            );

        let has_text = self.label.is_some() || self.description.is_some();
        let text_col = has_text.then(|| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .when_some(self.label.clone(), |d, lbl| {
                    d.child(div().text_color(look.ink).child(lbl))
                })
                .when_some(self.description.clone(), |d, desc| {
                    d.child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(17.))
                            .text_color(look.subtle)
                            .child(desc),
                    )
                })
        });

        let is_controlled = self.checked.is_some();
        let on_change = self.on_change;
        let disabled = self.disabled;
        let state_hover = state_entity.clone();
        let state_down = state_entity.clone();
        let state_change = state_entity.clone();
        let is_end = self.placement == SwitchPlacement::End;

        let mut base_sw = base::Switch::new((self.id.clone(), "input"))
            .checked(effective_checked)
            .disabled(disabled)
            .track_focus(&focus_handle)
            .flex()
            .items_start()
            .min_w_0()
            .when(is_end, |s| s.w_full().justify_between().gap(px(16.)))
            .when(!is_end, |s| s.gap(px(10.)))
            .when_some(self.accessibility_label, |sw, a11y| {
                sw.accessibility_label(a11y)
            })
            .when(!disabled, |sw| {
                sw.cursor_pointer()
                    .on_hover(move |over, _, cx| {
                        state_hover.update(cx, |s, cx| {
                            if s.hovered != *over {
                                s.hovered = *over;
                                if !*over {
                                    s.active = false;
                                }
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        state_down.update(cx, |s, cx| {
                            if !s.active {
                                s.active = true;
                                cx.notify();
                            }
                        });
                    })
            })
            .when(disabled, |sw| {
                sw.cursor_not_allowed().opacity(DISABLED_OPACITY)
            })
            .on_change(move |next_bool, _, window, cx| {
                if !is_controlled {
                    state_change.update(cx, |s, cx| {
                        s.inner_checked = next_bool;
                        cx.notify();
                    });
                }
                if let Some(cb) = &on_change {
                    cb(next_bool, window, cx);
                }
            });

        if is_end {
            if let Some(col) = text_col {
                base_sw = base_sw.child(col);
            }
            base_sw = base_sw.child(control);
        } else {
            base_sw = base_sw.child(control);
            if let Some(col) = text_col {
                base_sw = base_sw.child(col);
            }
        }

        div()
            .id(self.id)
            .min_w_0()
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(CONTROL_HEIGHT)
            .text_color(look.ink)
            .when_some(self.width, |d, w| d.w(w))
            .when(!disabled, |d| {
                let state_up = state_entity.clone();
                d.on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    state_up.update(cx, |s, cx| {
                        if s.active {
                            s.active = false;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up_out(
                    MouseButton::Left,
                    move |_: &MouseUpEvent, _, cx| {
                        state_entity.update(cx, |s, cx| {
                            if s.active {
                                s.active = false;
                                cx.notify();
                            }
                        });
                    },
                )
            })
            .child(base_sw)
    }
}

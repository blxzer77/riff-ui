//! riff-uiux `VoiceOrb`: an interactive 3D Fibonacci-sphere voice visualization
//! with `idle`, `listening`, `thinking`, and `speaking` projections, mouse
//! pointer repulsion, soft radial glow, optional pulsing status label, and
//! button/image semantics.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::base::{Transition, transition};
use gpui_kit::{
    App, Bounds, Corners, CursorStyle, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div, point,
    px,
};

use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
pub use style::{DEFAULT_DOTS, DEFAULT_SIZE, MIN_DOTS, VoiceOrbState};
use style::{
    DOT_GAP, DOT_MARGIN_LEFT, DOT_SIZE, LABEL_FONT_SIZE, LABEL_GAP, LABEL_HEIGHT, Look,
    OrbFrameParams, PRESSED_SCALE, ROT_SPEEDS, STATE_TRANSITION_MS, blink_dot_opacity,
    fibonacci_sphere, rasterize_orb_image, state_weights, synthetic_level,
};

/// Callback invoked when a pressable [`VoiceOrb`] is clicked or activated with
/// Enter or Space.
pub type VoiceOrbPressHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Per-state custom label overrides for [`VoiceOrb`]. Unspecified states fall
/// back to the built-in default labels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceOrbLabels {
    pub idle: Option<SharedString>,
    pub listening: Option<SharedString>,
    pub thinking: Option<SharedString>,
    pub speaking: Option<SharedString>,
}

impl VoiceOrbLabels {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn idle(mut self, text: impl Into<SharedString>) -> Self {
        self.idle = Some(text.into());
        self
    }

    pub fn listening(mut self, text: impl Into<SharedString>) -> Self {
        self.listening = Some(text.into());
        self
    }

    pub fn thinking(mut self, text: impl Into<SharedString>) -> Self {
        self.thinking = Some(text.into());
        self
    }

    pub fn speaking(mut self, text: impl Into<SharedString>) -> Self {
        self.speaking = Some(text.into());
        self
    }

    pub fn get(&self, state: VoiceOrbState) -> Option<&SharedString> {
        match state {
            VoiceOrbState::Idle => self.idle.as_ref(),
            VoiceOrbState::Listening => self.listening.as_ref(),
            VoiceOrbState::Thinking => self.thinking.as_ref(),
            VoiceOrbState::Speaking => self.speaking.as_ref(),
        }
    }
}

/// Controls the caption shown beneath the orb.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum VoiceOrbLabel {
    /// Show the built-in captions (`"Tap to speak"`, `"Listening"`,
    /// `"Thinking"`, `"Speaking"`).
    #[default]
    Default,
    /// Hide the caption row beneath the orb.
    Hidden,
    /// Show captions with per-state overrides.
    Custom(VoiceOrbLabels),
}

impl VoiceOrbLabel {
    /// Visible caption text for `state`, or `None` when [`Self::Hidden`].
    pub fn resolve(&self, state: VoiceOrbState) -> Option<SharedString> {
        match self {
            Self::Hidden => None,
            Self::Default => Some(SharedString::from(state.default_label())),
            Self::Custom(overrides) => Some(
                overrides
                    .get(state)
                    .cloned()
                    .unwrap_or_else(|| SharedString::from(state.default_label())),
            ),
        }
    }

    /// Accessible fallback caption text for `state` (always non-empty).
    pub fn accessible_text(&self, state: VoiceOrbState) -> SharedString {
        match self {
            Self::Custom(overrides) => overrides
                .get(state)
                .cloned()
                .unwrap_or_else(|| SharedString::from(state.default_label())),
            Self::Default | Self::Hidden => SharedString::from(state.default_label()),
        }
    }
}

impl From<bool> for VoiceOrbLabel {
    fn from(show: bool) -> Self {
        if show { Self::Default } else { Self::Hidden }
    }
}

impl From<VoiceOrbLabels> for VoiceOrbLabel {
    fn from(labels: VoiceOrbLabels) -> Self {
        Self::Custom(labels)
    }
}

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct VoiceOrbPin {
    pub freeze: Option<Duration>,
    pub hovered: bool,
    pub pressed: bool,
    pub focus_visible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameCacheKey {
    size_q: u32,
    dots: usize,
    ink: [u32; 4],
    accent: [u32; 4],
    weights_q: [u16; 4],
    c_ms: u32,
    rot_mrad: i32,
    level_q: u16,
    pointer_q: Option<(i16, i16, u16)>,
}

fn color_bits(color: Hsla) -> [u32; 4] {
    let r = color.to_rgb();
    [r.r.to_bits(), r.g.to_bits(), r.b.to_bits(), r.a.to_bits()]
}

struct OrbState {
    focus: FocusHandle,
    initialized: bool,
    last_tick: Instant,
    elapsed: f32,
    rot: f32,
    weights: [f32; 4],
    hovered: bool,
    pressed: bool,
    pointer_local: Option<(f32, f32)>,
    pointer_strength: f32,
    canvas_bounds: Cell<Bounds<Pixels>>,
    sphere_n: usize,
    sphere_pts: Vec<[f32; 3]>,
    frame_cache: Option<(FrameCacheKey, Arc<RenderImage>)>,
}

/// Interactive 3D Fibonacci-sphere voice orb matching riff-uiux `VoiceOrb`.
#[derive(IntoElement)]
pub struct VoiceOrb {
    id: ElementId,
    state: VoiceOrbState,
    level: Option<f32>,
    size: f32,
    dots: usize,
    accent: Option<Hsla>,
    ink_color: Option<Hsla>,
    label: VoiceOrbLabel,
    interactive: bool,
    on_press: Option<VoiceOrbPressHandler>,
    aria_label: Option<SharedString>,
    pin: Option<VoiceOrbPin>,
}

impl VoiceOrb {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            state: VoiceOrbState::default(),
            level: None,
            size: DEFAULT_SIZE,
            dots: DEFAULT_DOTS,
            accent: None,
            ink_color: None,
            label: VoiceOrbLabel::Default,
            interactive: true,
            on_press: None,
            aria_label: None,
            pin: None,
        }
    }

    pub fn state(mut self, state: VoiceOrbState) -> Self {
        self.state = state;
        self
    }

    /// Loudness in `0.0..=1.0` while `listening` or `speaking`. When omitted,
    /// a synthetic wave drives the displacement.
    pub fn level(mut self, level: f32) -> Self {
        if level.is_finite() {
            self.level = Some(level.clamp(0.0, 1.0));
        }
        self
    }

    /// Edge length of the square orb canvas in pixels (default `220.0`).
    pub fn size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    /// Number of Fibonacci sphere dots (default `520`, clamped to `>= 60`).
    pub fn dots(mut self, dots: usize) -> Self {
        self.dots = dots.max(MIN_DOTS);
        self
    }

    /// Accent color blended into displaced dots and the radial glow.
    pub fn accent(mut self, accent: Hsla) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Optional override for the resting dot ink color.
    pub fn ink_color(mut self, color: Hsla) -> Self {
        self.ink_color = Some(color);
        self
    }

    /// Caption below the orb: `true` / `false`, [`VoiceOrbLabel`], or
    /// [`VoiceOrbLabels`].
    pub fn label(mut self, label: impl Into<VoiceOrbLabel>) -> Self {
        self.label = label.into();
        self
    }

    /// Whether pointer movement repels nearby dots (default `true`).
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Makes the orb a clickable/keyboard-activatable button (`Role::Button`)
    /// with active 0.97 press scaling and Enter/Space activation.
    pub fn on_press(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }

    /// Explicit accessibility label; defaults to the resolved state caption.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: VoiceOrbPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for VoiceOrb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::of(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.unwrap_or_default();
        let frozen = pin.freeze;
        let orb_size = self.size.max(16.0);
        let dots = self.dots.max(MIN_DOTS);
        let ink = self.ink_color.unwrap_or(look.ink);
        let accent = self.accent.unwrap_or(look.accent);
        let ink_rgba = ink.to_rgb();
        let accent_rgba = accent.to_rgb();
        let ink_rgb = [ink_rgba.r, ink_rgba.g, ink_rgba.b];
        let accent_rgb = [accent_rgba.r, accent_rgba.g, accent_rgba.b];

        let state: Entity<OrbState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "vo-state")),
            cx,
            |_, cx| OrbState {
                focus: cx.focus_handle(),
                initialized: false,
                last_tick: cx.background_executor().now(),
                elapsed: 0.0,
                rot: 0.0,
                weights: state_weights(self.state),
                hovered: false,
                pressed: false,
                pointer_local: None,
                pointer_strength: 0.0,
                canvas_bounds: Cell::new(Bounds::default()),
                sphere_n: dots,
                sphere_pts: fibonacci_sphere(dots),
                frame_cache: None,
            },
        );

        let now = cx.background_executor().now();
        let (focus, pressed_live, c, rot, weights, s_level, pointer_local, ptr_strength) = state
            .update(cx, |s, _| {
                if s.sphere_n != dots {
                    s.sphere_pts = fibonacci_sphere(dots);
                    s.sphere_n = dots;
                }
                if !s.initialized {
                    s.initialized = true;
                    s.last_tick = now;
                    s.weights = state_weights(self.state);
                }
                let dt = now
                    .saturating_duration_since(s.last_tick)
                    .as_secs_f32()
                    .clamp(0.0, 0.05);
                s.last_tick = now;

                let (c, rot, weights, s_level, ptr_strength) = if let Some(at) = frozen {
                    let c_secs = at.as_secs_f32();
                    let w = state_weights(self.state);
                    let r = c_secs * self.state.rot_speed();
                    let lv = self.level.unwrap_or(0.6).clamp(0.0, 1.0);
                    let ps = if self.interactive && s.hovered && s.pointer_local.is_some() {
                        1.0
                    } else {
                        0.0
                    };
                    (c_secs, r, w, lv, ps)
                } else if reduce_motion {
                    let w = state_weights(self.state);
                    let lv = self.level.unwrap_or(0.6).clamp(0.0, 1.0);
                    let ps = if self.interactive && s.hovered && s.pointer_local.is_some() {
                        1.0
                    } else {
                        0.0
                    };
                    (0.0, 0.0, w, lv, ps)
                } else {
                    let rate = (dt * 5.0).min(1.0);
                    let target = state_weights(self.state);
                    for (w, t) in s.weights.iter_mut().zip(target) {
                        *w += (t - *w) * rate;
                    }
                    let speed = s.weights[0] * ROT_SPEEDS[0]
                        + s.weights[1] * ROT_SPEEDS[1]
                        + s.weights[2] * ROT_SPEEDS[2]
                        + s.weights[3] * ROT_SPEEDS[3];
                    s.elapsed += dt;
                    s.rot += speed * dt;
                    let ptr_target = if self.interactive && s.hovered && s.pointer_local.is_some() {
                        1.0
                    } else {
                        0.0
                    };
                    s.pointer_strength += (ptr_target - s.pointer_strength) * (dt * 10.0).min(1.0);
                    let lv = match self.level {
                        Some(v) => v.clamp(0.0, 1.0),
                        None => synthetic_level(self.state, s.elapsed),
                    };
                    (s.elapsed, s.rot, s.weights, lv, s.pointer_strength)
                };

                (
                    s.focus.clone(),
                    s.pressed,
                    c,
                    rot,
                    weights,
                    s_level,
                    s.pointer_local,
                    ptr_strength,
                )
            });

        if frozen.is_none() && !reduce_motion {
            window.request_animation_frame();
        }

        let is_button = self.on_press.is_some();
        let pressed = is_button && (pressed_live || pin.pressed);
        let focus_visible = is_button
            && (pin.focus_visible
                || (focus.is_focused(window) && window.last_input_was_keyboard()));

        let scale_factor = if !is_button {
            1.0
        } else if reduce_motion || pin.pressed || frozen.is_some() {
            if pressed { PRESSED_SCALE } else { 1.0 }
        } else {
            transition(
                (self.id.clone(), "vo-scale"),
                if pressed { PRESSED_SCALE } else { 1.0 },
                Transition::new(Duration::from_millis(STATE_TRANSITION_MS))
                    .easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let cache_key = FrameCacheKey {
            size_q: (orb_size * 2.0).round() as u32,
            dots,
            ink: color_bits(ink),
            accent: color_bits(accent),
            weights_q: weights.map(|w| (w * 1000.0).round().clamp(0.0, 1000.0) as u16),
            c_ms: (c * 1000.0).round() as u32,
            rot_mrad: (rot * 1000.0).round() as i32,
            level_q: (s_level * 1000.0).round().clamp(0.0, 1000.0) as u16,
            pointer_q: if ptr_strength > 0.001 {
                pointer_local.map(|(mx, my)| {
                    (
                        (mx * 2.0).round() as i16,
                        (my * 2.0).round() as i16,
                        (ptr_strength * 1000.0).round().clamp(0.0, 1000.0) as u16,
                    )
                })
            } else {
                None
            },
        };

        let st_canvas = state.clone();
        let st_release = state.clone();
        let orb_canvas = canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                st_canvas.read(cx).canvas_bounds.set(bounds);
                let (img_opt, stale) = st_canvas.update(cx, |s, _| {
                    if let Some((cached_key, ref cached_img)) = s.frame_cache
                        && cached_key == cache_key
                    {
                        return (Some(cached_img.clone()), None);
                    }
                    let built = rasterize_orb_image(
                        &OrbFrameParams {
                            points: &s.sphere_pts,
                            size: orb_size,
                            weights,
                            c,
                            rot,
                            s_level,
                            pointer: pointer_local,
                            pointer_strength: ptr_strength,
                        },
                        ink_rgb,
                        accent_rgb,
                        2.0,
                    );
                    let old = if let Some(ref im) = built {
                        s.frame_cache
                            .replace((cache_key, im.clone()))
                            .map(|(_, old_im)| old_im)
                    } else {
                        None
                    };
                    (built, old)
                });
                if let Some(old) = stale {
                    let _ = window.drop_image(old);
                }
                img_opt
            },
            move |bounds: Bounds<Pixels>,
                  frame: Option<Arc<RenderImage>>,
                  window: &mut Window,
                  _| {
                if is_button {
                    let st_up = st_release.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, _, window, cx| {
                        if st_up.read(cx).pressed {
                            st_up.update(cx, |s, _| s.pressed = false);
                            window.refresh();
                        }
                    });
                }
                if let Some(img) = frame {
                    let paint_bounds = if (scale_factor - 1.0).abs() > 1e-4 {
                        Scale {
                            center: bounds.center(),
                            factor: scale_factor,
                        }
                        .bounds(bounds)
                    } else {
                        bounds
                    };
                    let _ = window.paint_image(
                        paint_bounds,
                        paint_bounds,
                        Corners::all(px(0.)),
                        img,
                        0,
                        false,
                    );
                }
            },
        )
        .flex_none()
        .w(px(orb_size))
        .h(px(orb_size));

        let visible_label = self.label.resolve(self.state);
        let has_label = visible_label.is_some();
        let aria_label = self
            .aria_label
            .unwrap_or_else(|| self.label.accessible_text(self.state));

        let label_el = visible_label.map(|text| {
            let label_color = if self.state.is_active_label() {
                look.ink
            } else {
                look.muted
            };
            let mut row = div()
                .flex_none()
                .h(px(LABEL_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(LABEL_FONT_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(LABEL_HEIGHT))
                .text_color(label_color)
                .whitespace_nowrap()
                .child(text);

            if self.state != VoiceOrbState::Idle {
                let dots_w = DOT_SIZE * 3.0 + DOT_GAP * 2.0;
                let dot_alphas = [
                    blink_dot_opacity(0, c, reduce_motion),
                    blink_dot_opacity(1, c, reduce_motion),
                    blink_dot_opacity(2, c, reduce_motion),
                ];
                let dots_el = div()
                    .flex_none()
                    .ml(px(DOT_MARGIN_LEFT))
                    .w(px(dots_w))
                    .h(px(LABEL_HEIGHT))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                                let r = px(DOT_SIZE * 0.5);
                                let cy = bounds.center().y;
                                for (i, &alpha) in dot_alphas.iter().enumerate() {
                                    let cx_pos = bounds.left()
                                        + px(DOT_SIZE * 0.5 + i as f32 * (DOT_SIZE + DOT_GAP));
                                    paint::paint_circle(
                                        point(cx_pos, cy),
                                        r,
                                        label_color.opacity(alpha),
                                        window,
                                    );
                                }
                            },
                        )
                        .size_full(),
                    );
                row = row.child(dots_el);
            }
            row
        });

        let interactive = self.interactive;
        let is_static = frozen.is_some() || reduce_motion;
        let st_hover = state.clone();
        let st_move = state.clone();

        let mut root = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(LABEL_GAP))
            .w(px(orb_size))
            .font_family(theme.font_family);

        let role = if self.on_press.is_some() {
            Role::Button
        } else {
            Role::Image
        };

        if let Some(on_press) = self.on_press {
            let st_down = state.clone();
            let st_click = state.clone();
            let focus_click = focus.clone();

            root = root
                .track_focus(&focus)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    st_down.update(cx, |s, _| s.pressed = true);
                    window.refresh();
                })
                .on_click(move |_, window, cx| {
                    focus_click.focus(window, cx);
                    st_click.update(cx, |s, _| s.pressed = false);
                    on_press(window, cx);
                });
        }

        if interactive {
            root = root
                .on_hover(move |over, window, cx| {
                    st_hover.update(cx, |s, _| {
                        s.hovered = *over;
                        if !*over {
                            s.pointer_local = None;
                        }
                    });
                    if is_static {
                        window.refresh();
                    }
                })
                .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                    st_move.update(cx, |s, _| {
                        let b = s.canvas_bounds.get();
                        if b.size.width > px(1.) && b.size.height > px(1.) {
                            let lx = (ev.position.x - b.origin.x).as_f32();
                            let ly = (ev.position.y - b.origin.y).as_f32();
                            if (0.0..=orb_size).contains(&lx) && (0.0..=orb_size).contains(&ly) {
                                s.hovered = true;
                                s.pointer_local = Some((lx, ly));
                            } else {
                                s.hovered = false;
                                s.pointer_local = None;
                            }
                        }
                    });
                    if is_static {
                        window.refresh();
                    }
                });
        }

        root = root.child(orb_canvas);
        if let Some(label_node) = label_el {
            root = root.child(label_node);
        }

        if focus_visible {
            let focus_color = look.focus;
            let focus_r = if has_label {
                px(16.)
            } else {
                px(orb_size * 0.5)
            };
            root = root.child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                        let scale = Scale {
                            center: bounds.center(),
                            factor: scale_factor,
                        };
                        paint::paint_focus_ring(bounds, focus_r, focus_color, scale, window);
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        }

        root.role(role).aria_label(aria_label).test_support()
    }
}

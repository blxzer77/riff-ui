//! riff-uiux `TiltCard`: a card that tilts toward the pointer with a soft
//! pointer-following radial glare, keyboard focus lift, and spring-back return.
//!
//! ## GPUI 3D-projection note
//!
//! GPUI does not support arbitrary CSS 3D `perspective()` + `rotateX()` /
//! `rotateY()` perspective projection on live arbitrary child `AnyElement`
//! subtrees. To keep child typography, layout, and nested controls sharp and
//! fully interactive, this implementation renders the child inside a rounded,
//! clipped card container and faithfully reproduces every 2D visual cue:
//!
//! - Exact light/dark resting vs. active/focused `BoxShadow` elevation curves;
//! - Vertical hover lift (`-2px`) and keyboard focus-within lift (`-4px`);
//! - Subtle 2D directional parallax nudge proportional to `rx`/`ry` and
//!   `perspective`, paired with a soft specular edge rim along the tilted side;
//! - High-quality pointer-following circular radial glare (`RenderImage`
//!   clipped to `radius` with exact `0.32` light / `0.24` dark peak alpha and
//!   CSS `farthest-corner` `55%` falloff);
//! - Smooth `140ms` ease-out tracking and `700ms` spring-settle return on
//!   pointer leave (disabled under `reduce_motion` or deterministic `pin`,
//!   while `reduce_motion` still transitions elevation shadows on hover/focus).

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, ElementId, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, MouseMoveEvent, ParentElement, Pixels, Point,
    Refineable as _, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Subscription, TestSupportExt as _, Window, canvas, div, px,
};

use crate::paint;
use crate::theme::RiffTheme;
pub use style::TiltReadout;
use style::{
    ACTIVE_LIFT_PX, DEFAULT_MAX_TILT, DEFAULT_PERSPECTIVE, DEFAULT_RADIUS, DEFAULT_SCALE,
    FOCUS_LIFT_PX, GlareSpec, Look, SPRING_RETURN_DURATION, TRACK_DURATION, compute_tilt,
    eval_spring_return, eval_track_ease, lerp_shadows, pointer_normalized, rasterize_glare_image,
    tilt_shift_px,
};

/// Callback fired when live tilt telemetry changes during pointer tracking or leave.
pub type TiltChangeHandler = Rc<dyn Fn(TiltReadout, &mut Window, &mut App) + 'static>;

/// Deterministic state override for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TiltCardPin {
    /// Pins hovered/active state.
    pub active: Option<bool>,
    /// Pins normalized pointer coordinates `(nx, ny)` in `0.0..=1.0`.
    pub pointer: Option<(f32, f32)>,
    /// Pins keyboard focus-within state (`-4px` lift + active shadow).
    pub focused: Option<bool>,
    /// Holds transitions at a deterministic instant (disables animation loop).
    pub freeze: Option<Duration>,
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    rx: f32,
    ry: f32,
    gx: f32,
    gy: f32,
    lift: f32,
    shadow_t: f32,
    glare_t: f32,
    active_t: f32,
}

impl Pose {
    const fn resting() -> Self {
        Self {
            rx: 0.0,
            ry: 0.0,
            gx: 50.0,
            gy: 50.0,
            lift: 0.0,
            shadow_t: 0.0,
            glare_t: 0.0,
            active_t: 0.0,
        }
    }

    fn approx_eq(&self, other: &Self) -> bool {
        (self.rx - other.rx).abs() < 1e-4
            && (self.ry - other.ry).abs() < 1e-4
            && (self.gx - other.gx).abs() < 1e-3
            && (self.gy - other.gy).abs() < 1e-3
            && (self.lift - other.lift).abs() < 1e-4
            && (self.shadow_t - other.shadow_t).abs() < 1e-4
            && (self.glare_t - other.glare_t).abs() < 1e-4
            && (self.active_t - other.active_t).abs() < 1e-4
    }

    fn interpolate(&self, to: &Self, motion_t: f32, scalar_t: f32) -> Self {
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let st = scalar_t.clamp(0.0, 1.0);
        Self {
            rx: lerp(self.rx, to.rx, motion_t),
            ry: lerp(self.ry, to.ry, motion_t),
            gx: lerp(self.gx, to.gx, st),
            gy: lerp(self.gy, to.gy, st),
            lift: lerp(self.lift, to.lift, motion_t),
            shadow_t: lerp(self.shadow_t, to.shadow_t, st),
            glare_t: lerp(self.glare_t, to.glare_t, st),
            active_t: lerp(self.active_t, to.active_t, st),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlareCacheKey {
    w_q: u16,
    h_q: u16,
    gx_q: u16,
    gy_q: u16,
    glare_q: u16,
    rim_q: Option<(i8, i8, u8)>,
}

struct TiltCardState {
    focus_scope: FocusHandle,
    hovered: bool,
    pointer: (f32, f32),
    root_bounds: Cell<Bounds<Pixels>>,
    from_pose: Pose,
    target_pose: Pose,
    anim_started: Instant,
    anim_duration: Duration,
    anim_spring: bool,
    initialized: bool,
    glare_cache: Option<(GlareCacheKey, Arc<RenderImage>)>,
    _subscriptions: Vec<Subscription>,
}

impl TiltCardState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_scope = cx.focus_handle().tab_stop(false);
        let weak = cx.entity().downgrade();
        let focus_in = window.on_focus_in(&focus_scope, cx, {
            let weak = weak.clone();
            move |_, cx| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            }
        });
        let focus_out = window.on_focus_out(&focus_scope, cx, {
            let weak = weak;
            move |_, _, cx| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            }
        });

        Self {
            focus_scope,
            hovered: false,
            pointer: (0.5, 0.5),
            root_bounds: Cell::new(Bounds::default()),
            from_pose: Pose::resting(),
            target_pose: Pose::resting(),
            anim_started: Instant::now(),
            anim_duration: Duration::ZERO,
            anim_spring: false,
            initialized: false,
            glare_cache: None,
            _subscriptions: vec![focus_in, focus_out],
        }
    }

    fn sample(&self, now: Instant) -> (Pose, bool) {
        if self.anim_duration.is_zero() {
            return (self.target_pose, false);
        }
        let elapsed = now.saturating_duration_since(self.anim_started);
        let u = (elapsed.as_secs_f32() / self.anim_duration.as_secs_f32()).clamp(0.0, 1.0);
        if u >= 1.0 {
            return (self.target_pose, false);
        }
        let scalar_t = eval_track_ease(u);
        let motion_t = if self.anim_spring {
            eval_spring_return(u)
        } else {
            scalar_t
        };
        (
            self.from_pose
                .interpolate(&self.target_pose, motion_t, scalar_t),
            true,
        )
    }
}

fn bounds_contains(b: Bounds<Pixels>, p: Point<Pixels>) -> bool {
    p.x >= b.left() && p.x <= b.right() && p.y >= b.top() && p.y <= b.bottom()
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TestProbe {
    pub active: bool,
    pub focused: bool,
    pub rx: f32,
    pub ry: f32,
    pub gx: f32,
    pub gy: f32,
    pub lift_px: f32,
    pub shadow_t: f32,
    pub glare_t: f32,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_PROBE: Cell<TestProbe> = const { Cell::new(TestProbe {
        active: false,
        focused: false,
        rx: 0.0,
        ry: 0.0,
        gx: 50.0,
        gy: 50.0,
        lift_px: 0.0,
        shadow_t: 0.0,
        glare_t: 0.0,
    }) };
}

/// Interactive card that responds to pointer position with directional lift,
/// elevation shadow, and a pointer-following circular radial glare.
#[derive(IntoElement)]
pub struct TiltCard {
    id: ElementId,
    children: Vec<AnyElement>,
    max_tilt: f32,
    glare: bool,
    scale: f32,
    perspective: f32,
    radius: Pixels,
    reduce_motion: bool,
    accessibility_label: Option<SharedString>,
    on_tilt_change: Option<TiltChangeHandler>,
    style: StyleRefinement,
    pin: Option<TiltCardPin>,
}

impl TiltCard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            max_tilt: DEFAULT_MAX_TILT,
            glare: true,
            scale: DEFAULT_SCALE,
            perspective: DEFAULT_PERSPECTIVE,
            radius: DEFAULT_RADIUS,
            reduce_motion: false,
            accessibility_label: None,
            on_tilt_change: None,
            style: StyleRefinement::default(),
            pin: None,
        }
    }

    /// Maximum tilt angle in degrees along each axis (default `10.0`).
    pub fn max_tilt(mut self, deg: f32) -> Self {
        self.max_tilt = if deg.is_finite() && deg >= 0.0 {
            deg
        } else {
            DEFAULT_MAX_TILT
        };
        self
    }

    /// Enables or disables the soft pointer-following radial glare (default `true`).
    pub fn glare(mut self, glare: bool) -> Self {
        self.glare = glare;
        self
    }

    /// Active hover scale factor (default `1.02`).
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            DEFAULT_SCALE
        };
        self
    }

    /// Perspective distance in pixels (default `900.0`).
    pub fn perspective(mut self, perspective: f32) -> Self {
        self.perspective = if perspective.is_finite() && perspective > 0.0 {
            perspective
        } else {
            DEFAULT_PERSPECTIVE
        };
        self
    }

    /// Corner radius matching `--ui-tc-radius` (default `20px`).
    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = radius.max(px(0.));
        self
    }

    /// Forces reduced-motion mode (disables tilt/lift/glare while keeping shadow shifts).
    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    /// Optional accessible region label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.accessibility_label = (!label.is_empty()).then_some(label);
        self
    }

    /// Called when live pointer tracking updates tilt angles or returns to rest.
    pub fn on_tilt_change(
        mut self,
        handler: impl Fn(TiltReadout, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_tilt_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: TiltCardPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl ParentElement for TiltCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for TiltCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TiltCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::of(&theme);
        let reduce_motion = self.reduce_motion || cx.reduce_motion();
        let pin = self.pin;
        let max_tilt = self.max_tilt;
        let glare_enabled = self.glare;
        let scale = self.scale;
        let perspective = self.perspective;
        let radius = self.radius;

        let state: Entity<TiltCardState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            TiltCardState::new,
        );

        let focus_scope = state.read(cx).focus_scope.clone();
        let live_focused =
            focus_scope.contains_focused(window, cx) && window.last_input_was_keyboard();

        let instant = reduce_motion
            || pin.is_some_and(|p| {
                p.freeze.is_some()
                    || p.active.is_some()
                    || p.pointer.is_some()
                    || p.focused.is_some()
            });

        let (pose, active, focused, needs_raf) = {
            let now = Instant::now();
            state.update(cx, |s, _| {
                let active = pin.and_then(|p| p.active).unwrap_or(s.hovered);
                let focused = pin.and_then(|p| p.focused).unwrap_or(live_focused);
                let (nx, ny) = pin.and_then(|p| p.pointer).unwrap_or(s.pointer);

                let (cur_pose, _) = s.sample(now);

                let desired = if reduce_motion {
                    Pose {
                        rx: 0.0,
                        ry: 0.0,
                        gx: 50.0,
                        gy: 50.0,
                        lift: 0.0,
                        shadow_t: if active || focused { 1.0 } else { 0.0 },
                        glare_t: 0.0,
                        active_t: 0.0,
                    }
                } else {
                    let (rx, ry, gx, gy) = if active {
                        compute_tilt(nx, ny, max_tilt)
                    } else {
                        // Hold glare center while fading out so glare never jumps mid-fade.
                        let (hold_gx, hold_gy) = if cur_pose.glare_t > 0.01 && !instant {
                            (cur_pose.gx, cur_pose.gy)
                        } else {
                            (50.0, 50.0)
                        };
                        (0.0, 0.0, hold_gx, hold_gy)
                    };
                    let lift = if focused {
                        FOCUS_LIFT_PX
                    } else if active {
                        ACTIVE_LIFT_PX
                    } else {
                        0.0
                    };
                    Pose {
                        rx,
                        ry,
                        gx,
                        gy,
                        lift,
                        shadow_t: if active || focused { 1.0 } else { 0.0 },
                        glare_t: if active && glare_enabled { 1.0 } else { 0.0 },
                        active_t: if active { 1.0 } else { 0.0 },
                    }
                };

                if !s.initialized || instant {
                    s.initialized = true;
                    s.from_pose = desired;
                    s.target_pose = desired;
                    s.anim_started = now;
                    s.anim_duration = Duration::ZERO;
                    s.anim_spring = false;
                } else if !s.target_pose.approx_eq(&desired) {
                    let leaving = (s.target_pose.active_t > 0.5 && desired.active_t < 0.5)
                        || (s.target_pose.shadow_t > 0.5 && desired.shadow_t < 0.5);
                    s.from_pose = cur_pose;
                    s.target_pose = desired;
                    s.anim_started = now;
                    s.anim_duration = if leaving {
                        SPRING_RETURN_DURATION
                    } else {
                        TRACK_DURATION
                    };
                    s.anim_spring = leaving;
                }

                let (sampled, animating) = s.sample(now);
                if !animating {
                    s.from_pose = s.target_pose;
                    s.anim_duration = Duration::ZERO;
                }
                (sampled, active, focused, animating)
            })
        };

        if needs_raf {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        #[cfg(test)]
        LAST_PROBE.set(TestProbe {
            active,
            focused,
            rx: pose.rx,
            ry: pose.ry,
            gx: pose.gx,
            gy: pose.gy,
            lift_px: pose.lift,
            shadow_t: pose.shadow_t,
            glare_t: pose.glare_t,
        });
        let _ = (active, focused);

        let shadows = lerp_shadows(&look.shadow_rest, &look.shadow_active, pose.shadow_t);
        let (shift_x, shift_y) = if reduce_motion {
            (0.0, 0.0)
        } else {
            tilt_shift_px(pose.rx, pose.ry, perspective, scale)
        };
        let shadow_dilate = if reduce_motion {
            px(0.)
        } else {
            px(((scale - 1.0) * 16.0 * pose.active_t).clamp(0.0, 2.5))
        };

        let effective_glare_alpha = if reduce_motion || !glare_enabled {
            0.0
        } else {
            look.glare_alpha * pose.glare_t
        };

        let rim_spec = if reduce_motion {
            None
        } else {
            let tilt_mag = (pose.rx.hypot(pose.ry) / max_tilt.max(1.0)).clamp(0.0, 1.0);
            let strength = look.rim_alpha * tilt_mag * pose.active_t;
            if strength > 0.005 {
                let dx = pose.ry;
                let dy = -pose.rx;
                let len = dx.hypot(dy).max(1e-4);
                Some((dx / len, dy / len, strength))
            } else {
                None
            }
        };

        let shadow_canvas = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                let outer = if shadow_dilate > px(0.) {
                    bounds.dilate(shadow_dilate)
                } else {
                    bounds
                };
                paint::drop_shadows(outer, radius, &shadows, window);
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let st_glare = state.clone();
        let gx = pose.gx;
        let gy = pose.gy;
        let glare_canvas = canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                if effective_glare_alpha <= 0.002 && rim_spec.is_none() {
                    return None;
                }
                let w_css = bounds.size.width.as_f32();
                let h_css = bounds.size.height.as_f32();
                if w_css <= 1.0 || h_css <= 1.0 {
                    return None;
                }
                let key = GlareCacheKey {
                    w_q: w_css.round().clamp(1.0, u16::MAX as f32) as u16,
                    h_q: h_css.round().clamp(1.0, u16::MAX as f32) as u16,
                    gx_q: (gx * 2.0).round().clamp(0.0, 200.0) as u16,
                    gy_q: (gy * 2.0).round().clamp(0.0, 200.0) as u16,
                    glare_q: (effective_glare_alpha * 255.0).round().clamp(0.0, 255.0) as u16,
                    rim_q: rim_spec.map(|(dx, dy, a)| {
                        (
                            (dx * 20.0).round().clamp(-120.0, 120.0) as i8,
                            (dy * 20.0).round().clamp(-120.0, 120.0) as i8,
                            (a * 255.0).round().clamp(0.0, 255.0) as u8,
                        )
                    }),
                };
                let (img_opt, stale) = st_glare.update(cx, |s, _| {
                    if let Some((cached_key, ref cached_img)) = s.glare_cache
                        && cached_key == key
                    {
                        return (Some(cached_img.clone()), None);
                    }
                    let built = rasterize_glare_image(&GlareSpec {
                        w_css,
                        h_css,
                        gx_pct: gx,
                        gy_pct: gy,
                        glare_alpha: effective_glare_alpha,
                        rim: rim_spec,
                    });
                    let old = if let Some(ref im) = built {
                        s.glare_cache
                            .replace((key, im.clone()))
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
                if let Some(im) = frame {
                    let _ = window.paint_image(bounds, bounds, Corners::all(radius), im, 0, false);
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let clipped = div()
            .relative()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .w_full()
            .rounded(radius)
            .overflow_hidden()
            .children(self.children)
            .child(glare_canvas);

        let surface = div()
            .relative()
            .top(px(pose.lift + shift_y))
            .left(px(shift_x))
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .w_full()
            .rounded(radius)
            .child(shadow_canvas)
            .child(clipped);

        let st_bounds = state.clone();
        let st_hover = state.clone();
        let st_move = state.clone();
        let on_tilt_hover = self.on_tilt_change.clone();
        let on_tilt_move = self.on_tilt_change;

        let bounds_canvas = canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                st_bounds.read(cx).root_bounds.set(bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full();

        let mut root = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .track_focus(&focus_scope)
            .on_hover(move |over, window, cx| {
                let mut changed = None;
                st_hover.update(cx, |s, cx| {
                    if s.hovered != *over {
                        s.hovered = *over;
                        if !*over {
                            s.pointer = (0.5, 0.5);
                        }
                        changed = Some(if *over {
                            let (rx, ry, gx, gy) = compute_tilt(s.pointer.0, s.pointer.1, max_tilt);
                            TiltReadout {
                                active: true,
                                rx,
                                ry,
                                gx,
                                gy,
                            }
                        } else {
                            TiltReadout::resting()
                        });
                        cx.notify();
                    }
                });
                if let (Some(readout), Some(cb)) = (changed, &on_tilt_hover) {
                    cb(readout, window, cx);
                }
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                let mut changed = None;
                st_move.update(cx, |s, cx| {
                    let b = s.root_bounds.get();
                    if b.size.width <= px(1.) || b.size.height <= px(1.) {
                        return;
                    }
                    if bounds_contains(b, ev.position) {
                        let next = pointer_normalized(ev.position, b);
                        let was_active = s.hovered;
                        s.hovered = true;
                        if !was_active
                            || (next.0 - s.pointer.0).abs() > 1e-4
                            || (next.1 - s.pointer.1).abs() > 1e-4
                        {
                            s.pointer = next;
                            let (rx, ry, gx, gy) = compute_tilt(next.0, next.1, max_tilt);
                            changed = Some(TiltReadout {
                                active: true,
                                rx,
                                ry,
                                gx,
                                gy,
                            });
                            cx.notify();
                        }
                    } else if s.hovered {
                        s.hovered = false;
                        s.pointer = (0.5, 0.5);
                        changed = Some(TiltReadout::resting());
                        cx.notify();
                    }
                });
                if let (Some(readout), Some(cb)) = (changed, &on_tilt_move) {
                    cb(readout, window, cx);
                }
            });

        root.style().refine(&self.style);
        let root = root.child(bounds_canvas).child(surface);
        if let Some(lbl) = self.accessibility_label {
            root.role(Role::Region)
                .aria_label(lbl)
                .test_support()
                .into_any_element()
        } else {
            root.into_any_element()
        }
    }
}

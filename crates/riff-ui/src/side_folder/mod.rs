//! riff-uiux `SideFolder`: a 3:2 blue folder illustration on its side with
//! three rotated paper sheets peeking out behind a frosted, translucent blue
//! front pocket that hinges open in 3D perspective on hover.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, Corners, ElementId, Entity, InteractiveElement as _, IntoElement, MouseMoveEvent,
    ParentElement as _, Pixels, Point, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div, px,
};

use style::{
    ASPECT_H_OVER_W, CachedSprites, DEFAULT_WIDTH, DOC_DURATION, ICON_DURATION, RenderParams,
    eval_ease, render_side_folder_image,
};

/// Default accessible description matching riff-uiux `SideFolder`.
pub const DEFAULT_LABEL: &str =
    "Blue folder on its side, with three documents peeking out behind a frosted front pocket";

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideFolderPin {
    /// Pins hovered state (`Some(true)` opens the folder pocket and spreads sheets).
    pub hovered: Option<bool>,
    /// Holds transitions at a deterministic instant (disables animation loop).
    pub freeze: Option<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    rw: u32,
    rh: u32,
    t_icon_milli: u16,
    t_doc_milli: u16,
}

struct SideFolderState {
    hovered: bool,
    from_icon: f32,
    from_doc: f32,
    target_hovered: bool,
    anim_started: Instant,
    animating: bool,
    initialized: bool,
    root_bounds: Cell<Bounds<Pixels>>,
    sprites: Option<(u32, CachedSprites)>,
    frame_cache: Option<(FrameKey, Arc<RenderImage>)>,
}

impl SideFolderState {
    fn new() -> Self {
        Self {
            hovered: false,
            from_icon: 0.0,
            from_doc: 0.0,
            target_hovered: false,
            anim_started: Instant::now(),
            animating: false,
            initialized: false,
            root_bounds: Cell::new(Bounds::default()),
            sprites: None,
            frame_cache: None,
        }
    }

    fn sample(&self, now: Instant) -> (f32, f32, bool) {
        let goal = if self.target_hovered { 1.0 } else { 0.0 };
        if !self.animating {
            return (goal, goal, false);
        }
        let elapsed = now
            .saturating_duration_since(self.anim_started)
            .as_secs_f32();
        let u_icon = (elapsed / ICON_DURATION.as_secs_f32()).clamp(0.0, 1.0);
        let u_doc = (elapsed / DOC_DURATION.as_secs_f32()).clamp(0.0, 1.0);
        let t_icon = self.from_icon + (goal - self.from_icon) * eval_ease(u_icon);
        let t_doc = self.from_doc + (goal - self.from_doc) * eval_ease(u_doc);
        let still = u_icon < 1.0 || u_doc < 1.0;
        (t_icon, t_doc, still)
    }
}

fn bounds_contains(b: Bounds<Pixels>, p: Point<Pixels>) -> bool {
    p.x >= b.left() && p.x <= b.right() && p.y >= b.top() && p.y <= b.bottom()
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TestProbe {
    pub hovered: bool,
    pub t_icon: f32,
    pub t_doc: f32,
    pub animating: bool,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_PROBE: Cell<TestProbe> = const { Cell::new(TestProbe {
        hovered: false,
        t_icon: 0.0,
        t_doc: 0.0,
        animating: false,
    }) };
}

/// Blue folder illustration on its side with frosted 3D front pocket and three
/// interactive paper sheets matching riff-uiux `SideFolder`.
#[derive(IntoElement)]
pub struct SideFolder {
    id: ElementId,
    label: SharedString,
    width: Option<Pixels>,
    reduce_motion: bool,
    pin: Option<SideFolderPin>,
}

impl SideFolder {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: DEFAULT_LABEL.into(),
            width: None,
            reduce_motion: false,
            pin: None,
        }
    }

    /// Accessible image description (`aria-label`).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        if !label.is_empty() {
            self.label = label;
        }
        self
    }

    /// Explicit width in pixels (height automatically follows `3:2` aspect ratio).
    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width.max(px(1.)));
        self
    }

    /// Forces reduced-motion mode (instant hover state changes with no transition).
    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: SideFolderPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for SideFolder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let reduce_motion = self.reduce_motion || cx.reduce_motion();
        let pin = self.pin;
        let instant =
            reduce_motion || pin.is_some_and(|p| p.freeze.is_some() || p.hovered.is_some());

        let state: Entity<SideFolderState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                SideFolderState::new()
            });

        let (t_icon, t_doc, hovered, needs_raf, measured_w) = {
            let now = Instant::now();
            state.update(cx, |s, _| {
                let target = pin.and_then(|p| p.hovered).unwrap_or(s.hovered);
                let goal = if target { 1.0 } else { 0.0 };

                if !s.initialized || instant {
                    s.initialized = true;
                    s.from_icon = goal;
                    s.from_doc = goal;
                    s.target_hovered = target;
                    s.anim_started = now;
                    s.animating = false;
                } else if s.target_hovered != target {
                    let (cur_icon, cur_doc, _) = s.sample(now);
                    s.from_icon = cur_icon;
                    s.from_doc = cur_doc;
                    s.target_hovered = target;
                    s.anim_started = now;
                    s.animating = true;
                }

                let (ti, td, animating) = s.sample(now);
                if !animating {
                    s.from_icon = goal;
                    s.from_doc = goal;
                    s.animating = false;
                }
                (
                    ti,
                    td,
                    target,
                    animating,
                    s.root_bounds.get().size.width.as_f32(),
                )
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
            hovered,
            t_icon,
            t_doc,
            animating: needs_raf,
        });
        let _ = hovered;

        let explicit_w = self.width;
        let st_canvas = state.clone();
        let st_resize = state.clone();
        let folder_canvas = canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                let prev_w = st_canvas.read(cx).root_bounds.get().size.width;
                st_canvas.read(cx).root_bounds.set(bounds);
                if explicit_w.is_none() && (prev_w - bounds.size.width).abs() > px(1.) {
                    let st = st_resize.clone();
                    window.on_next_frame(move |_, cx| {
                        st.update(cx, |_, cx| cx.notify());
                    });
                }

                let w_css = bounds.size.width.as_f32();
                let h_css = bounds.size.height.as_f32();
                if w_css <= 1.0 || h_css <= 1.0 {
                    return None;
                }

                let sf = window.scale_factor().clamp(1.0, 2.0);
                // Render at exact 2× HiDPI up to 480px width (capped cleanly at 960×640).
                let rw = (w_css * sf).round().clamp(96.0, 960.0) as u32;
                let rh = (rw as f32 * (h_css / w_css)).round().clamp(64.0, 640.0) as u32;

                let key = FrameKey {
                    rw,
                    rh,
                    t_icon_milli: (t_icon * 1000.0).round().clamp(0.0, 1000.0) as u16,
                    t_doc_milli: (t_doc * 1000.0).round().clamp(0.0, 1000.0) as u16,
                };

                let (img_opt, stale) = st_canvas.update(cx, |s, _| {
                    if let Some((cached_key, ref cached_img)) = s.frame_cache
                        && cached_key == key
                    {
                        return (Some(cached_img.clone()), None);
                    }
                    let rebuild_sprites = s.sprites.as_ref().is_none_or(|(srw, _)| *srw != rw);
                    if rebuild_sprites {
                        s.sprites = Some((rw, CachedSprites::build(rw)));
                    }
                    let sprites = &s.sprites.as_ref().expect("sprites initialized").1;
                    let built = render_side_folder_image(
                        sprites,
                        &RenderParams {
                            rw,
                            rh,
                            t_icon,
                            t_doc,
                        },
                    );
                    let old = if let Some(ref im) = built {
                        s.frame_cache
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
                    let _ = window.paint_image(bounds, bounds, Corners::all(px(0.)), im, 0, false);
                }
            },
        )
        .size_full();

        let st_hover = state.clone();
        let st_move = state;

        let mut root = div()
            .id(self.id)
            .relative()
            .overflow_hidden()
            .on_hover(move |over, _, cx| {
                st_hover.update(cx, |s, cx| {
                    if s.hovered != *over {
                        s.hovered = *over;
                        cx.notify();
                    }
                });
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                st_move.update(cx, |s, cx| {
                    let b = s.root_bounds.get();
                    if b.size.width <= px(1.) || b.size.height <= px(1.) {
                        return;
                    }
                    let inside = bounds_contains(b, ev.position);
                    if s.hovered != inside {
                        s.hovered = inside;
                        cx.notify();
                    }
                });
            })
            .child(folder_canvas);

        root = if let Some(w) = explicit_w {
            root.w(w).h(w * ASPECT_H_OVER_W)
        } else {
            let eff_w = if measured_w > 1.0 {
                measured_w
            } else {
                DEFAULT_WIDTH
            };
            root.w_full().h(px(eff_w * ASPECT_H_OVER_W))
        };

        root.role(Role::Image).aria_label(self.label).test_support()
    }
}

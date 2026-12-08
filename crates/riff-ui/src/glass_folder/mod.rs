//! riff-uiux `GlassFolder`: glassy blue folder with three documents peeking
//! behind a frosted front pocket that tips open in 3D perspective on hover.

mod style;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, Corners, ElementId, InteractiveElement as _, IntoElement, MouseMoveEvent,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};

use crate::a11y::A11yLabel;
use crate::theme::RiffTheme;
use style::{
    ASPECT_H_OVER_W, DEFAULT_WIDTH, DOC_DURATION, ICON_DURATION, RenderParams, eval_ease,
    render_glass_folder_image,
};

/// Default accessible description matching riff-uiux `GlassFolder`.
pub const DEFAULT_LABEL: &str = "Blue folder holding three documents behind a frosted front pocket";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    rw: u32,
    rh: u32,
    t_icon_milli: u16,
    t_doc_milli: u16,
    dark: bool,
}

struct GlassFolderState {
    hovered: bool,
    from_icon: f32,
    from_doc: f32,
    target_hovered: bool,
    anim_started: Instant,
    animating: bool,
    frame_cache: Option<(FrameKey, Arc<RenderImage>)>,
}

impl GlassFolderState {
    fn new() -> Self {
        Self {
            hovered: false,
            from_icon: 0.0,
            from_doc: 0.0,
            target_hovered: false,
            anim_started: Instant::now(),
            animating: false,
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

    fn set_hover(&mut self, next: bool, reduce_motion: bool) {
        if self.target_hovered == next {
            return;
        }
        let now = Instant::now();
        let (cur_i, cur_d, _) = self.sample(now);
        self.hovered = next;
        self.target_hovered = next;
        if reduce_motion {
            let g = if next { 1.0 } else { 0.0 };
            self.from_icon = g;
            self.from_doc = g;
            self.animating = false;
        } else {
            self.from_icon = cur_i;
            self.from_doc = cur_d;
            self.anim_started = now;
            self.animating = true;
        }
    }
}

/// A riff-uiux `GlassFolder` card illustration (3:2 aspect ratio).
#[derive(IntoElement)]
pub struct GlassFolder {
    id: ElementId,
    label: SharedString,
    width: Pixels,
    pinned_hover: Option<bool>,
    freeze: Option<Duration>,
}

impl GlassFolder {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: DEFAULT_LABEL.into(),
            width: px(DEFAULT_WIDTH),
            pinned_hover: None,
            freeze: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let s = label.into();
        if !s.is_empty() {
            self.label = s;
        }
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width.max(px(60.));
        self
    }

    pub fn pinned_hover(mut self, hovered: bool) -> Self {
        self.pinned_hover = Some(hovered);
        self
    }

    pub fn freeze_motion_at(mut self, elapsed: Duration) -> Self {
        self.freeze = Some(elapsed);
        self
    }
}

impl RenderOnce for GlassFolder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dark = RiffTheme::global(cx).mode.is_dark();
        let reduce_motion = cx.reduce_motion();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| GlassFolderState::new());

        let (t_icon, t_doc) = if let Some(pinned) = self.pinned_hover {
            let v = if pinned { 1.0 } else { 0.0 };
            (v, v)
        } else if self.freeze.is_some() {
            (0.0, 0.0)
        } else {
            let (ti, td, still) = state.read(cx).sample(Instant::now());
            if still {
                window.request_animation_frame();
            } else if state.read(cx).animating {
                state.update(cx, |s, _| s.animating = false);
            }
            (ti, td)
        };

        let height = px(f32::from(self.width) * ASPECT_H_OVER_W);
        let state_paint = state.clone();
        let state_hover = state.clone();
        let pinned = self.pinned_hover;

        let root = div()
            .id(self.id)
            .w(self.width)
            .h(height)
            .overflow_hidden()
            .on_hover(move |&hovered, _, cx| {
                if pinned.is_none() {
                    state_hover.update(cx, |st, cx| {
                        st.set_hover(hovered, reduce_motion);
                        cx.notify();
                    });
                }
            })
            .on_mouse_move(|_: &MouseMoveEvent, _, _| {})
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                        let scale_factor = window.scale_factor().clamp(1.0, 2.0);
                        let rw = (f32::from(bounds.size.width) * scale_factor)
                            .round()
                            .max(4.0) as u32;
                        let rh = (f32::from(bounds.size.height) * scale_factor)
                            .round()
                            .max(4.0) as u32;
                        let key = FrameKey {
                            rw,
                            rh,
                            t_icon_milli: (t_icon * 1000.0).round() as u16,
                            t_doc_milli: (t_doc * 1000.0).round() as u16,
                            dark,
                        };
                        let image = state_paint.update(cx, |st, _| {
                            if let Some((cached_key, img)) = &st.frame_cache
                                && *cached_key == key
                            {
                                return img.clone();
                            }
                            let img = render_glass_folder_image(RenderParams {
                                rw,
                                rh,
                                t_icon,
                                t_doc,
                                dark,
                            });
                            st.frame_cache = Some((key, img.clone()));
                            img
                        });
                        (bounds, image)
                    },
                    |_bounds, (bounds, image), window, _cx| {
                        let _ = window.paint_image(
                            bounds,
                            bounds,
                            Corners::all(px(0.)),
                            image,
                            0,
                            false,
                        );
                    },
                )
                .size_full(),
            );

        A11yLabel::with_role(root, Role::Image, Some(self.label))
    }
}

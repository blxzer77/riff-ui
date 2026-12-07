//! riff-uiux `TabOverload`: 3:2 card illustration of three overlapping browser
//! windows with shimmering placeholder blocks, interactive per-window hover
//! highlight (glow blobs, colored traffic lights, gradient corner outline),
//! and a right/bottom linear edge fade.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ElementId, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    Pixels, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, TestSupportExt as _, Window, canvas, div, img,
    prelude::FluentBuilder as _, px,
};

use crate::theme::RiffTheme;
use style::{
    DEFAULT_LABEL, Look, VIEW_H, VIEW_W, build_window_glow, render_tab_overload_image, shimmer_mix,
};

pub type ActiveWindowHandler = Rc<dyn Fn(u8, &mut Window, &mut App) + 'static>;

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct TabOverloadPin {
    /// Pin the active window (`1`, `2`, or `3`).
    pub active_window: Option<u8>,
    /// Freeze shimmer animation at this elapsed timestamp.
    pub freeze: Option<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey {
    dark: bool,
    active_window: u8,
    shimmer_step: u8,
}

struct TabOverloadState {
    hovered_window: Option<u8>,
    started: Instant,
    root_width: Cell<Pixels>,
    glows: HashMap<u8, Vec<[f32; 4]>>,
    last_frame: Option<(FrameKey, Arc<RenderImage>)>,
}

/// Three overlapping browser windows full of shimmering placeholder content.
/// Hovering window 1, 2, or 3 shifts the active glow, dots, and gradient edge.
#[derive(IntoElement)]
pub struct TabOverload {
    id: ElementId,
    label: SharedString,
    width: Option<Pixels>,
    on_active_change: Option<ActiveWindowHandler>,
    pin: Option<TabOverloadPin>,
}

impl TabOverload {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: DEFAULT_LABEL.into(),
            width: None,
            on_active_change: None,
            pin: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_active_change(
        mut self,
        handler: impl Fn(u8, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_active_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: TabOverloadPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for TabOverload {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                TabOverloadState {
                    hovered_window: None,
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                    glows: HashMap::new(),
                    last_frame: None,
                }
            });

        let (hovered_window, root_w, started) = {
            let s = state.read(cx);
            (s.hovered_window, s.root_width.get().as_f32(), s.started)
        };

        let active_window = pin
            .as_ref()
            .and_then(|p| p.active_window)
            .or(hovered_window)
            .unwrap_or(3)
            .clamp(1, 3);

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if root_w > 1.0 {
            root_w
        } else {
            VIEW_W
        };
        let disp_h = disp_w * (VIEW_H / VIEW_W);

        let elapsed_ms = if reduce_motion {
            0.0
        } else if let Some(at) = frozen {
            at.as_secs_f32() * 1000.0
        } else {
            started.elapsed().as_secs_f32() * 1000.0
        };

        if frozen.is_none() && !reduce_motion {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let shimmer_t = shimmer_mix(elapsed_ms);
        let shimmer_step = (shimmer_t * 48.0).round().clamp(0.0, 48.0) as u8;
        let frame_key = FrameKey {
            dark,
            active_window,
            shimmer_step,
        };

        let (frame_img, stale_img) = state.update(cx, |s, _| {
            if let Some((k, ref img)) = s.last_frame
                && k == frame_key
            {
                return (img.clone(), None);
            }
            let glow = s
                .glows
                .entry(active_window)
                .or_insert_with(|| build_window_glow(active_window));
            let built = render_tab_overload_image(
                &look,
                active_window,
                f32::from(shimmer_step) / 48.0,
                glow,
            );
            let old = s
                .last_frame
                .replace((frame_key, built.clone()))
                .map(|(_, im)| im);
            (built, old)
        });
        if let Some(old) = stale_img {
            let _ = window.drop_image(old);
        }

        let sx = disp_w / VIEW_W;
        let sy = disp_h / VIEW_H;
        let st_w = state.clone();

        // Interactive hover zones covering the exposed strips of windows 1, 2, 3.
        let zones: [(u8, f32, f32, f32, f32); 3] = [
            (1, 30.0, 68.0, 95.0, VIEW_H - 68.0),
            (2, 125.0, 56.0, 95.0, VIEW_H - 56.0),
            (3, 220.0, 44.0, VIEW_W - 220.0, VIEW_H - 44.0),
        ];

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(self.label.clone())
            .test_support()
            .relative()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .h(px(disp_h))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                            let st_resize = st_w.clone();
                            window.on_next_frame(move |_, cx| {
                                st_resize.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(
                img(frame_img)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );

        for (win_n, x, y, w, h) in zones {
            let st_hov = state.clone();
            let on_cb = self.on_active_change.clone();
            root = root.child(
                div()
                    .id(ElementId::from((self.id.clone(), format!("win-{win_n}"))))
                    .aria_label(SharedString::from(format!("Window {win_n}")))
                    .test_support()
                    .absolute()
                    .left(px(x * sx))
                    .top(px(y * sy))
                    .w(px(w * sx))
                    .h(px(h * sy))
                    .on_hover(move |hovered, window, cx| {
                        let mut changed = None;
                        st_hov.update(cx, |s, cx| {
                            let prev = s.hovered_window.unwrap_or(3);
                            if *hovered {
                                s.hovered_window = Some(win_n);
                            } else if s.hovered_window == Some(win_n) {
                                s.hovered_window = None;
                            }
                            let next = s.hovered_window.unwrap_or(3);
                            if prev != next {
                                changed = Some(next);
                                cx.notify();
                            }
                        });
                        if let Some(next) = changed
                            && let Some(cb) = &on_cb
                        {
                            cb(next, window, cx);
                        }
                    }),
            );
        }

        root
    }
}

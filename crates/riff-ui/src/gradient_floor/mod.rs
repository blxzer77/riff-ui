//! riff-uiux `GradientFloor`: ambient dual-layer Gaussian-blurred morphing
//! gradient horizon with `plus-lighter` specular bloom, sized proportionally
//! to its container width.

mod style;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Corners, ElementId, Entity, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Refineable as _, RenderImage, RenderOnce,
    StyleRefinement, Styled, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::theme::RiffTheme;
use style::{
    DEFAULT_SPEED_SECS, DRIFT_PERIOD_MS, FloorRenderSpec, bg_hsla, default_colors, morph_angle,
    rasterize_floor_image,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FloorCacheKey {
    w_q: u32,
    h_q: u32,
    dark: bool,
    colors: [[u32; 4]; 3],
    morph_bucket: u32,
    drift_bucket: u32,
}

impl FloorCacheKey {
    fn from_colors(colors: [Hsla; 3]) -> [[u32; 4]; 3] {
        colors.map(|c| {
            let r = c.to_rgb();
            [r.r.to_bits(), r.g.to_bits(), r.b.to_bits(), r.a.to_bits()]
        })
    }
}

struct FloorState {
    started_at: Instant,
    cache: Option<(FloorCacheKey, Arc<RenderImage>)>,
}

/// Ambient multi-layer blurred gradient floor rendered behind foreground content.
#[derive(IntoElement)]
pub struct GradientFloor {
    id: ElementId,
    colors: [Hsla; 3],
    speed_secs: f32,
    width: Option<Pixels>,
    height: Option<Pixels>,
    reduce_motion: bool,
    freeze: Option<Duration>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl GradientFloor {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            colors: default_colors(),
            speed_secs: DEFAULT_SPEED_SECS,
            width: None,
            height: None,
            reduce_motion: false,
            freeze: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Three gradient stops from crest downwards (default `#FF7700`, `#FF0055`, `#0073FF`).
    pub fn colors(mut self, colors: [Hsla; 3]) -> Self {
        self.colors = colors;
        self
    }

    /// Seconds per wave morph loop (`0` keeps the wave silhouette still; default `3.0`).
    pub fn speed(mut self, secs: f32) -> Self {
        self.speed_secs = if secs.is_finite() && secs >= 0.0 {
            secs
        } else {
            DEFAULT_SPEED_SECS
        };
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    /// Holds both morph and drift at a deterministic elapsed instant.
    pub fn freeze(mut self, at: Duration) -> Self {
        self.freeze = Some(at);
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.children
            .extend(children.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl Styled for GradientFloor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for GradientFloor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let reduce = self.reduce_motion || cx.reduce_motion();
        let colors = self.colors;
        let speed_secs = self.speed_secs;
        let freeze = self.freeze;

        let state: Entity<FloorState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                FloorState {
                    started_at: cx.background_executor().now(),
                    cache: None,
                }
            });

        let st_canvas = state.clone();
        let bg_canvas = canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                let w_css = bounds.size.width.as_f32();
                let h_css = bounds.size.height.as_f32();
                if w_css <= 0.5 || h_css <= 0.5 {
                    return None;
                }

                let elapsed_ms = if reduce {
                    0.0
                } else if let Some(at) = freeze {
                    at.as_secs_f32() * 1000.0
                } else {
                    window.request_animation_frame();
                    let started = st_canvas.read(cx).started_at;
                    cx.background_executor()
                        .now()
                        .saturating_duration_since(started)
                        .as_secs_f32()
                        * 1000.0
                };

                let quant_ms = if reduce {
                    0.0
                } else if freeze.is_some() {
                    elapsed_ms
                } else {
                    // ~30fps quantization keeps live motion smooth with minimal CPU
                    ((elapsed_ms / 33.0).floor()) * 33.0
                };

                let morph_rad = if reduce {
                    0.0
                } else {
                    morph_angle(quant_ms, speed_secs)
                };
                let drift_ms = if reduce {
                    0.0
                } else {
                    quant_ms.rem_euclid(DRIFT_PERIOD_MS)
                };

                let key = FloorCacheKey {
                    w_q: w_css.round() as u32,
                    h_q: h_css.round() as u32,
                    dark,
                    colors: FloorCacheKey::from_colors(colors),
                    morph_bucket: (morph_rad * 1000.0).round() as u32,
                    drift_bucket: drift_ms.round() as u32,
                };

                let (img_opt, stale) = st_canvas.update(cx, |s, _| {
                    if let Some((cached_key, ref cached_img)) = s.cache
                        && cached_key == key
                    {
                        return (Some(cached_img.clone()), None);
                    }
                    let built = rasterize_floor_image(&FloorRenderSpec {
                        w_css,
                        h_css,
                        dark,
                        colors,
                        morph_rad,
                        drift_ms,
                    });
                    let old = if let Some(ref im) = built {
                        s.cache.replace((key, im.clone())).map(|(_, old_im)| old_im)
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
                if let Some(img) = frame {
                    let _ = window.paint_image(bounds, bounds, Corners::all(px(0.)), img, 0, false);
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let mut root = div()
            .id(self.id)
            .relative()
            .overflow_hidden()
            .bg(bg_hsla(dark))
            .when_some(self.width, |d, w| d.w(w))
            .when_some(self.height, |d, h| d.h(h));
        root.style().refine(&self.style);

        root.child(bg_canvas)
            .child(div().relative().size_full().children(self.children))
    }
}

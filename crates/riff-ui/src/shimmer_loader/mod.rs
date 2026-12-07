//! riff-uiux `ShimmerLoader` (`Skeleton` + `ShimmerText`): viewport-synchronized
//! shimmer blocks and shimmering text for AI "Thinking…" states.

mod style;
#[cfg(test)]
mod tests;

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, BorderStyle, Bounds, ContentMask, Corners, Edges, FontWeight, Hsla, IntoElement, Length,
    ParentElement as _, Pixels, RenderOnce, ShapedLine, SharedString, Styled as _, TextRun, Window,
    canvas, div, font, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
    quad, size,
};

use crate::theme::RiffTheme;
use style::{
    DEFAULT_HEIGHT, DEFAULT_RADIUS, DEFAULT_TEXT_DURATION_SECS, Look, SKELETON_DURATION_MS,
};

fn shared_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Placeholder shimmer block whose highlight sweep is pinned to the viewport
/// coordinate space so every block on screen shares one synchronized light wave.
#[derive(IntoElement)]
pub struct Skeleton {
    width: Option<Length>,
    height: Pixels,
    radius: Pixels,
    circle: bool,
    reduce_motion: bool,
    freeze: Option<Duration>,
}

impl Default for Skeleton {
    fn default() -> Self {
        Self::new()
    }
}

impl Skeleton {
    pub fn new() -> Self {
        Self {
            width: None,
            height: DEFAULT_HEIGHT,
            radius: DEFAULT_RADIUS,
            circle: false,
            reduce_motion: false,
            freeze: None,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }

    pub fn circle(mut self, circle: bool) -> Self {
        self.circle = circle;
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    pub fn freeze(mut self, at: Duration) -> Self {
        self.freeze = Some(at);
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);

        let fixed_w = matches!(
            self.width,
            Some(Length::Definite(gpui_kit::DefiniteLength::Absolute(_)))
        );
        let height = if self.circle {
            match self.width {
                Some(Length::Definite(gpui_kit::DefiniteLength::Absolute(
                    gpui_kit::AbsoluteLength::Pixels(w),
                ))) => w,
                _ => self.height,
            }
        } else {
            self.height
        };
        let radius = if self.circle {
            height * 0.5
        } else {
            self.radius
        };

        let elapsed_ms = if self.reduce_motion {
            None
        } else if let Some(at) = self.freeze {
            Some(at.as_secs_f32() * 1000.0)
        } else {
            window.request_animation_frame();
            Some(shared_epoch().elapsed().as_secs_f32() * 1000.0)
        };

        let base = look.base;
        let glow = look.glow;

        div()
            .when(self.circle || fixed_w, |d| d.flex_none())
            .min_w_0()
            .max_w_full()
            .w(self.width.unwrap_or_else(|| gpui_kit::relative(1.0).into()))
            .h(height)
            .rounded(radius)
            .overflow_hidden()
            .bg(base)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                        let Some(ms) = elapsed_ms else {
                            return;
                        };
                        let vw = f32::from(window.viewport_size().width).max(600.0);
                        let phase = (ms % SKELETON_DURATION_MS) / SKELETON_DURATION_MS;
                        // CSS: background-size: 150vw, position: -50vw -> 100vw,
                        // highlight band sits at 30%..50%..70% of the 150vw tile.
                        let tile_w = 1.5 * vw;
                        let pos_x = -0.5 * vw + 1.5 * vw * phase;
                        let band_start = pos_x + 0.30 * tile_w;
                        let band_mid = pos_x + 0.50 * tile_w;
                        let band_end = pos_x + 0.70 * tile_w;

                        let left_x = f32::from(bounds.origin.x);
                        let right_x = left_x + f32::from(bounds.size.width);

                        // Tile repeats every 150vw; check k = -1, 0, 1
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            for k in -1..=1 {
                                let shift = k as f32 * tile_w;
                                let s = band_start + shift;
                                let m = band_mid + shift;
                                let e = band_end + shift;
                                if e < left_x || s > right_x {
                                    continue;
                                }
                                let transparent = Hsla { a: 0.0, ..glow };
                                // Left ramp: s -> m (transparent -> glow)
                                let b1 = Bounds::new(
                                    point(px(s), bounds.origin.y),
                                    size(px(m - s), bounds.size.height),
                                );
                                window.paint_quad(quad(
                                    b1,
                                    Corners::all(px(0.)),
                                    linear_gradient(
                                        100.,
                                        linear_color_stop(transparent, 0.),
                                        linear_color_stop(glow, 1.),
                                    ),
                                    Edges::all(px(0.)),
                                    Hsla::transparent_black(),
                                    BorderStyle::Solid,
                                ));
                                // Right ramp: m -> e (glow -> transparent)
                                let b2 = Bounds::new(
                                    point(px(m), bounds.origin.y),
                                    size(px(e - m), bounds.size.height),
                                );
                                window.paint_quad(quad(
                                    b2,
                                    Corners::all(px(0.)),
                                    linear_gradient(
                                        100.,
                                        linear_color_stop(glow, 0.),
                                        linear_color_stop(transparent, 1.),
                                    ),
                                    Edges::all(px(0.)),
                                    Hsla::transparent_black(),
                                    BorderStyle::Solid,
                                ));
                            }
                        });
                    },
                )
                .size_full(),
            )
    }
}

/// Text label with a soft luminous highlight band sweeping across its letters.
#[derive(IntoElement)]
pub struct ShimmerText {
    text: SharedString,
    duration_secs: f32,
    font_size: Pixels,
    line_height: Option<Pixels>,
    font_weight: FontWeight,
    reduce_motion: bool,
    freeze: Option<Duration>,
}

impl ShimmerText {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            duration_secs: DEFAULT_TEXT_DURATION_SECS,
            font_size: px(14.),
            line_height: None,
            font_weight: FontWeight::NORMAL,
            reduce_motion: false,
            freeze: None,
        }
    }

    pub fn duration(mut self, secs: f32) -> Self {
        self.duration_secs = if secs.is_finite() && secs > 0.0 {
            secs
        } else {
            DEFAULT_TEXT_DURATION_SECS
        };
        self
    }

    pub fn text_size(mut self, size: Pixels) -> Self {
        self.font_size = size;
        self
    }

    pub fn line_height(mut self, lh: Pixels) -> Self {
        self.line_height = Some(lh);
        self
    }

    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    pub fn freeze(mut self, at: Duration) -> Self {
        self.freeze = Some(at);
        self
    }
}

impl RenderOnce for ShimmerText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let lh = self.line_height.unwrap_or(self.font_size * 1.45);
        let dur_ms = (self.duration_secs * 1000.0).max(50.0);

        let phase = if self.reduce_motion {
            None
        } else if let Some(at) = self.freeze {
            Some(((at.as_secs_f32() * 1000.0) % dur_ms) / dur_ms)
        } else {
            window.request_animation_frame();
            Some(((shared_epoch().elapsed().as_secs_f32() * 1000.0) % dur_ms) / dur_ms)
        };

        let text_paint = self.text.clone();
        let family = theme.font_family.clone();
        let font_size = self.font_size;
        let weight = self.font_weight;
        let glow = look.text_glow;

        div()
            .relative()
            .font_family(theme.font_family)
            .text_size(font_size)
            .line_height(lh)
            .font_weight(weight)
            .text_color(look.text)
            .whitespace_nowrap()
            .child(self.text)
            .when_some(phase, |d, phase| {
                d.child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |_, window, _| {
                                let mut f = font(family.clone());
                                f.weight = weight;
                                let make = |alpha: f32| {
                                    let mut c = glow;
                                    c.a *= alpha;
                                    window.text_system().shape_line(
                                        text_paint.clone(),
                                        font_size,
                                        &[TextRun {
                                            len: text_paint.len(),
                                            font: f.clone(),
                                            color: c,
                                            background_color: None,
                                            underline: None,
                                            strikethrough: None,
                                        }],
                                        None,
                                    )
                                };
                                (make(0.35), make(0.72), make(1.0))
                            },
                            move |bounds: Bounds<Pixels>,
                                  (soft, mid, core): (ShapedLine, ShapedLine, ShapedLine),
                                  window: &mut Window,
                                  cx| {
                                // CSS: background-size 300%, position 100% -> 0%,
                                // highlight center moves from -0.5w to +1.5w with width 0.6w.
                                let w = f32::from(bounds.size.width).max(1.0);
                                let center = -0.5 * w + 2.0 * w * phase;
                                let half_outer = 0.30 * w;
                                let half_mid = 0.18 * w;
                                let half_core = 0.08 * w;

                                let mut draw_band = |line: &ShapedLine, half: f32| {
                                    let clip = Bounds::new(
                                        point(bounds.origin.x + px(center - half), bounds.origin.y),
                                        size(px(half * 2.0), bounds.size.height),
                                    );
                                    window.with_content_mask(
                                        Some(ContentMask { bounds: clip }),
                                        |window| {
                                            let _ = line.paint(
                                                bounds.origin,
                                                lh,
                                                gpui_kit::TextAlign::Left,
                                                None,
                                                window,
                                                cx,
                                            );
                                        },
                                    );
                                };
                                draw_band(&soft, half_outer);
                                draw_band(&mid, half_mid);
                                draw_band(&core, half_core);
                            },
                        )
                        .size_full(),
                    ),
                )
            })
    }
}

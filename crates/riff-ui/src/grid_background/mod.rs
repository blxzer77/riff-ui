//! riff-uiux `GridBackground`: fine line grid that drifts slowly behind content
//! and fades out towards the edges through a radial ellipse mask.

#[cfg(test)]
mod tests;

use std::f32::consts::SQRT_2;
use std::time::{Duration, Instant};

use gpui_kit::base::Easing;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, Corners, Edges, ElementId, Entity, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Styled as _,
    Window, canvas, div, point, prelude::FluentBuilder as _, px, quad, size,
};

use crate::paint::rgba;
use crate::theme::RiffTheme;

const DEFAULT_SIZE: f32 = 48.0;
const DEFAULT_SPEED_SECS: f32 = 3.0;
const DEFAULT_FADE_PCT: f32 = 70.0;
const REVEAL_DURATION_MS: f32 = 1600.0;
const SEGMENT_PX: f32 = 8.0;

/// Drift direction of [`GridBackground`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GridDirection {
    Up,
    Down,
    Left,
    Right,
    #[default]
    Diagonal,
}

impl GridDirection {
    pub(crate) fn vector(self) -> (f32, f32) {
        match self {
            Self::Up => (0.0, -1.0),
            Self::Down => (0.0, 1.0),
            Self::Left => (-1.0, 0.0),
            Self::Right => (1.0, 0.0),
            Self::Diagonal => (-1.0, 1.0),
        }
    }
}

struct GridState {
    started_at: Instant,
}

/// Fine drifting grid background that fades radially towards the container edges.
#[derive(IntoElement)]
pub struct GridBackground {
    id: ElementId,
    cell_size: f32,
    color: Option<Hsla>,
    speed_secs: f32,
    direction: GridDirection,
    reveal: bool,
    fade_pct: f32,
    width: Option<Pixels>,
    height: Option<Pixels>,
    reduce_motion: bool,
    freeze: Option<Duration>,
    children: Vec<AnyElement>,
}

impl GridBackground {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cell_size: DEFAULT_SIZE,
            color: None,
            speed_secs: DEFAULT_SPEED_SECS,
            direction: GridDirection::Diagonal,
            reveal: true,
            fade_pct: DEFAULT_FADE_PCT,
            width: None,
            height: None,
            reduce_motion: false,
            freeze: None,
            children: Vec::new(),
        }
    }

    pub fn cell_size(mut self, px_val: f32) -> Self {
        self.cell_size = px_val.max(8.0);
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn speed(mut self, secs_per_cell: f32) -> Self {
        self.speed_secs = secs_per_cell.max(0.0);
        self
    }

    pub fn direction(mut self, direction: GridDirection) -> Self {
        self.direction = direction;
        self
    }

    pub fn reveal(mut self, reveal: bool) -> Self {
        self.reveal = reveal;
        self
    }

    pub fn fade(mut self, fade_pct: f32) -> Self {
        self.fade_pct = fade_pct.clamp(21.0, 140.0);
        self
    }

    pub fn width(mut self, w: Pixels) -> Self {
        self.width = Some(w);
        self
    }

    pub fn height(mut self, h: Pixels) -> Self {
        self.height = Some(h);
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

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }
}

/// Evaluates the radial edge fade mask `radial-gradient(ellipse at center, #000 20%, transparent fade%)`.
pub(crate) fn edge_fade_alpha(px_x: f32, px_y: f32, w: f32, h: f32, fade_pct: f32) -> f32 {
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    let nx = (px_x - w * 0.5) / (w * 0.5);
    let ny = (px_y - h * 0.5) / (h * 0.5);
    let r = (nx * nx + ny * ny).sqrt() / SQRT_2;
    let fade = (fade_pct / 100.0).max(0.21);
    if r <= 0.20 {
        1.0
    } else if r >= fade {
        0.0
    } else {
        1.0 - (r - 0.20) / (fade - 0.20)
    }
}

fn reveal_circle_alpha(px_x: f32, px_y: f32, w: f32, h: f32, reveal_r: f32) -> f32 {
    if reveal_r >= 1.0 {
        return 1.0;
    }
    let dx = px_x - w * 0.5;
    let dy = px_y - h * 0.5;
    let max_r = ((w * 0.5).powi(2) + (h * 0.5).powi(2)).sqrt().max(1.0);
    let dist = (dx * dx + dy * dy).sqrt() / max_r;
    if dist <= reveal_r {
        1.0
    } else if dist >= reveal_r + 0.12 {
        0.0
    } else {
        1.0 - (dist - reveal_r) / 0.12
    }
}

impl RenderOnce for GridBackground {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let line_color = self.color.unwrap_or_else(|| {
            if theme.mode.is_dark() {
                rgba(255, 255, 255, 0.07)
            } else {
                rgba(0, 0, 0, 0.07)
            }
        });

        let state: Entity<GridState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                GridState {
                    started_at: Instant::now(),
                }
            });

        let elapsed_ms = if self.reduce_motion {
            REVEAL_DURATION_MS
        } else if let Some(at) = self.freeze {
            at.as_secs_f32() * 1000.0
        } else {
            let t = state.read(cx).started_at.elapsed().as_secs_f32() * 1000.0;
            if self.speed_secs > 0.0 || (self.reveal && t < REVEAL_DURATION_MS) {
                window.request_animation_frame();
            }
            t
        };

        let drift_phase = if self.reduce_motion || self.speed_secs <= 0.0 {
            0.0
        } else {
            (elapsed_ms / (self.speed_secs * 1000.0)).fract()
        };

        let reveal_r = if !self.reveal || self.reduce_motion {
            1.0
        } else {
            let ease = Easing::cubic_bezier(0.22, 1.0, 0.36, 1.0).expect("valid cubic bezier");
            ease.sample((elapsed_ms / REVEAL_DURATION_MS).clamp(0.0, 1.0))
        };

        let (dx, dy) = self.direction.vector();
        let cell = self.cell_size;
        let fade_pct = self.fade_pct;

        let grid_canvas = canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                if w <= 0.0 || h <= 0.0 {
                    return;
                }
                let ox = bounds.origin.x;
                let oy = bounds.origin.y;
                let off_x = (dx * cell * drift_phase).rem_euclid(cell);
                let off_y = (dy * cell * drift_phase).rem_euclid(cell);

                // Vertical 1px grid lines
                let mut x = off_x;
                while x < w {
                    let mut y = 0.0f32;
                    while y < h {
                        let seg_h = SEGMENT_PX.min(h - y);
                        let mid_y = y + seg_h * 0.5;
                        let a = edge_fade_alpha(x + 0.5, mid_y, w, h, fade_pct)
                            * reveal_circle_alpha(x + 0.5, mid_y, w, h, reveal_r);
                        if a > 0.005 {
                            let mut c = line_color;
                            c.a *= a;
                            window.paint_quad(quad(
                                Bounds::new(point(ox + px(x), oy + px(y)), size(px(1.), px(seg_h))),
                                Corners::all(px(0.)),
                                c,
                                Edges::all(px(0.)),
                                Hsla::transparent_black(),
                                BorderStyle::Solid,
                            ));
                        }
                        y += seg_h;
                    }
                    x += cell;
                }

                // Horizontal 1px grid lines
                let mut y = off_y;
                while y < h {
                    let mut x = 0.0f32;
                    while x < w {
                        let seg_w = SEGMENT_PX.min(w - x);
                        let mid_x = x + seg_w * 0.5;
                        let a = edge_fade_alpha(mid_x, y + 0.5, w, h, fade_pct)
                            * reveal_circle_alpha(mid_x, y + 0.5, w, h, reveal_r);
                        if a > 0.005 {
                            let mut c = line_color;
                            c.a *= a;
                            window.paint_quad(quad(
                                Bounds::new(point(ox + px(x), oy + px(y)), size(px(seg_w), px(1.))),
                                Corners::all(px(0.)),
                                c,
                                Edges::all(px(0.)),
                                Hsla::transparent_black(),
                                BorderStyle::Solid,
                            ));
                        }
                        x += seg_w;
                    }
                    y += cell;
                }
            },
        )
        .size_full();

        div()
            .id(self.id)
            .relative()
            .overflow_hidden()
            .when_some(self.width, |d, w| d.w(w))
            .when_some(self.height, |d, h| d.h(h))
            .child(div().absolute().inset_0().child(grid_canvas))
            .child(div().relative().size_full().children(self.children))
    }
}

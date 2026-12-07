//! riff-uiux `TestimonialWall`: vertical multi-column scrolling masonry wall
//! with alternating column directions, per-column hover deceleration, card
//! lift with wall dimming, inertial vertical drag scrubbing, star ratings,
//! verified badges, initials/photo avatars, and reduced-motion static grid.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, img, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme::RiffTheme;
use style::{CARD_GAP, DEFAULT_HEIGHT, DIM_OPACITY, FADE_HEIGHT, Look, NARROW_CARD_GAP};

const PACE: [f32; 3] = [1.0, 0.88, 1.08];

/// One testimonial quote card in [`TestimonialWall`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Testimonial {
    pub quote: SharedString,
    pub author: SharedString,
    pub role: Option<SharedString>,
    pub company: Option<SharedString>,
    pub avatar: Option<SharedString>,
    /// Optional 1–5 star rating.
    pub rating: Option<u8>,
    pub verified: bool,
}

impl Testimonial {
    pub fn new(quote: impl Into<SharedString>, author: impl Into<SharedString>) -> Self {
        Self {
            quote: quote.into(),
            author: author.into(),
            role: None,
            company: None,
            avatar: None,
            rating: None,
            verified: false,
        }
    }

    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        self.role = Some(role.into());
        self
    }

    pub fn company(mut self, company: impl Into<SharedString>) -> Self {
        self.company = Some(company.into());
        self
    }

    pub fn avatar(mut self, src: impl Into<SharedString>) -> Self {
        self.avatar = Some(src.into());
        self
    }

    pub fn rating(mut self, rating: u8) -> Self {
        self.rating = Some(rating.clamp(1, 5));
        self
    }

    pub fn verified(mut self, verified: bool) -> Self {
        self.verified = verified;
        self
    }
}

/// Deterministic pin state for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct TestimonialWallPin {
    pub freeze: Option<Duration>,
    pub hovered: Option<(usize, usize)>,
    pub reduced_motion: Option<bool>,
}

/// Up to two initials matching `testimonial-wall.tsx`'s `initials(name)`.
pub(crate) fn author_initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.is_empty() {
        return "?".to_owned();
    }
    fn first(w: &str) -> &str {
        w.graphemes(true).next().unwrap_or("")
    }
    let raw = if words.len() == 1 {
        first(words[0]).to_owned()
    } else {
        format!("{}{}", first(words[0]), first(words[words.len() - 1]))
    };
    raw.to_uppercase()
}

/// Deals testimonials round-robin across `cols` columns.
pub(crate) fn deal_columns(items: &[Testimonial], cols: usize) -> Vec<Vec<Testimonial>> {
    let count = cols.clamp(1, 3);
    let mut out = vec![Vec::new(); count];
    for (i, item) in items.iter().enumerate() {
        out[i % count].push(item.clone());
    }
    out
}

/// Auto column count from container width matching `testimonial-wall.tsx`.
pub(crate) fn responsive_columns(width: f32) -> usize {
    if width >= 740.0 {
        3
    } else if width >= 480.0 {
        2
    } else {
        1
    }
}

#[derive(Clone, Debug)]
struct DragState {
    col: usize,
    last_y: f32,
    last_t: Instant,
}

#[derive(Clone, Debug, Default)]
struct ColMotion {
    y: f32,
    v: f32,
    set_h: f32,
}

struct WallState {
    cols: [ColMotion; 3],
    last_tick: Instant,
    col_hovered: [bool; 3],
    hovered_card: Option<(usize, usize)>,
    drag: Option<DragState>,
    root_width: Cell<Pixels>,
    set_heights: [Cell<Pixels>; 3],
}

impl WallState {
    fn new() -> Self {
        Self {
            cols: [
                ColMotion::default(),
                ColMotion::default(),
                ColMotion::default(),
            ],
            last_tick: Instant::now(),
            col_hovered: [false; 3],
            hovered_card: None,
            drag: None,
            root_width: Cell::new(px(0.)),
            set_heights: [Cell::new(px(0.)), Cell::new(px(0.)), Cell::new(px(0.))],
        }
    }

    fn step(&mut self, col_count: usize, speed: f32, pause_on_hover: bool) {
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.last_tick)
            .as_secs_f32()
            .min(0.05);
        self.last_tick = now;

        for i in 0..col_count.min(3) {
            let measured = self.set_heights[i].get().as_f32();
            if measured > 1.0 {
                self.cols[i].set_h = measured;
            }
            let h = self.cols[i].set_h;
            if h <= 1.0 {
                continue;
            }
            if self.drag.as_ref().is_some_and(|d| d.col == i) {
                self.cols[i].y = self.cols[i].y.rem_euclid(h);
                continue;
            }
            let dir = if i % 2 == 0 { 1.0f32 } else { -1.0f32 };
            let target = if pause_on_hover && self.col_hovered[i] {
                0.0
            } else {
                dir * speed * PACE[i % PACE.len()]
            };
            let alpha = 1.0 - (-dt * 7.5).exp();
            self.cols[i].v += (target - self.cols[i].v) * alpha;
            self.cols[i].y = (self.cols[i].y + self.cols[i].v * dt).rem_euclid(h);
        }
    }
}

fn star_glyph(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let pts = [
                        (8.0, 1.8),
                        (9.9, 5.7),
                        (14.2, 6.3),
                        (11.1, 9.3),
                        (11.8, 13.6),
                        (8.0, 11.6),
                        (4.2, 13.6),
                        (4.9, 9.3),
                        (1.8, 6.3),
                        (6.1, 5.7),
                    ];
                    let mut pb = PathBuilder::fill();
                    for (i, &(x, y)) in pts.iter().enumerate() {
                        if i == 0 {
                            pb.move_to(pt(x, y));
                        } else {
                            pb.line_to(pt(x, y));
                        }
                    }
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn verified_glyph(fill_col: Hsla, tick_col: Hsla) -> AnyElement {
    div()
        .flex_none()
        .mt(px(2.))
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut circle = PathBuilder::fill();
                    for i in 0..=20 {
                        let a = (i as f32 / 20.0) * std::f32::consts::TAU;
                        let p = pt(8.0 + a.cos() * 6.5, 8.0 + a.sin() * 6.5);
                        if i == 0 {
                            circle.move_to(p);
                        } else {
                            circle.line_to(p);
                        }
                    }
                    circle.close();
                    if let Ok(p) = circle.build() {
                        window.paint_path(p, fill_col);
                    }
                    let mut tick = PathBuilder::stroke(px(1.5));
                    tick.move_to(pt(5.2, 8.2));
                    tick.line_to(pt(7.2, 10.2));
                    tick.line_to(pt(11.0, 6.1));
                    if let Ok(p) = tick.build() {
                        window.paint_path(p, tick_col);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Multi-column vertically scrolling wall of customer testimonial cards.
#[derive(IntoElement)]
pub struct TestimonialWall {
    id: ElementId,
    items: Vec<Testimonial>,
    columns: Option<u8>,
    speed: f32,
    height: Pixels,
    pause_on_hover: bool,
    label: SharedString,
    reduced_motion: bool,
    fade_bg: Option<Hsla>,
    pin: Option<TestimonialWallPin>,
}

impl TestimonialWall {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = Testimonial>) -> Self {
        Self {
            id: id.into(),
            items: items.into_iter().collect(),
            columns: None,
            speed: 24.0,
            height: DEFAULT_HEIGHT,
            pause_on_hover: true,
            label: "Customer testimonials".into(),
            reduced_motion: false,
            fade_bg: None,
            pin: None,
        }
    }

    pub fn columns(mut self, cols: u8) -> Self {
        self.columns = Some(cols.clamp(1, 3));
        self
    }

    pub fn speed(mut self, px_per_sec: f32) -> Self {
        self.speed = if px_per_sec.is_finite() && px_per_sec >= 0.0 {
            px_per_sec
        } else {
            24.0
        };
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    pub fn pause_on_hover(mut self, pause: bool) -> Self {
        self.pause_on_hover = pause;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    pub fn fade_bg(mut self, color: Hsla) -> Self {
        self.fade_bg = Some(color);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: TestimonialWallPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for TestimonialWall {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme, self.fade_bg);
        let pin = self.pin.clone();
        let reduced = pin
            .as_ref()
            .and_then(|p| p.reduced_motion)
            .unwrap_or(self.reduced_motion);
        let frozen = pin.as_ref().and_then(|p| p.freeze);

        if self.items.is_empty() {
            return div()
                .id(self.id)
                .role(Role::Region)
                .aria_label(self.label)
                .test_support()
                .w_full()
                .min_h(px(160.))
                .px(px(12.))
                .font_family(theme.font_family)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .text_color(look.muted)
                .child("No quotes yet");
        }

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                WallState::new()
            });

        let root_w = state.read(cx).root_width.get().as_f32();
        let auto_cols = if root_w > 1.0 {
            responsive_columns(root_w)
        } else {
            3
        };
        let col_count = self
            .columns
            .map(|c| c as usize)
            .unwrap_or(auto_cols)
            .min(self.items.len())
            .clamp(1, 3);

        if !reduced && frozen.is_none() {
            state.update(cx, |s, _| {
                s.step(col_count, self.speed, self.pause_on_hover);
            });
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let (hovered_card, dragging_col, col_offsets, measured_sets) = {
            let s = state.read(cx);
            let hov = pin.as_ref().and_then(|p| p.hovered).or(s.hovered_card);
            let drag_c = s.drag.as_ref().map(|d| d.col);
            let mut offsets = [s.cols[0].y, s.cols[1].y, s.cols[2].y];
            let sets = [
                s.set_heights[0].get().as_f32(),
                s.set_heights[1].get().as_f32(),
                s.set_heights[2].get().as_f32(),
            ];
            if let Some(dur) = frozen {
                for i in 0..col_count {
                    let h = sets[i];
                    if h > 1.0 && dur > Duration::ZERO {
                        let dir = if i % 2 == 0 { 1.0f32 } else { -1.0f32 };
                        offsets[i] = (dir * self.speed * PACE[i % PACE.len()] * dur.as_secs_f32())
                            .rem_euclid(h);
                    } else {
                        offsets[i] = 0.0;
                    }
                }
            }
            (hov, drag_c, offsets, sets)
        };

        let narrow_phone = root_w > 1.0 && root_w <= 479.0;
        let tight_gap = root_w > 1.0 && root_w <= 739.0;
        let card_gap = if tight_gap { NARROW_CARD_GAP } else { CARD_GAP };
        let any_card_hov = hovered_card.is_some() && dragging_col.is_none();

        let dealt = deal_columns(&self.items, col_count);

        let build_card =
            |t: &Testimonial, col_idx: usize, copy_idx: usize, idx: usize| -> AnyElement {
                let is_hov = dragging_col.is_none() && hovered_card == Some((col_idx, idx));
                let dimmed = any_card_hov && !is_hov;

                let meta_str = match (&t.role, &t.company) {
                    (Some(r), Some(c)) => Some(format!("{r}\u{00a0}· {c}")),
                    (Some(r), None) => Some(r.to_string()),
                    (None, Some(c)) => Some(c.to_string()),
                    (None, None) => None,
                };

                let avatar_el: AnyElement = if let Some(src) = &t.avatar {
                    div()
                        .flex_none()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(look.initials_bg)
                        .border_1()
                        .border_color(look.avatar_ring)
                        .child(img(src.clone()).size_full().object_fit(ObjectFit::Cover))
                        .into_any_element()
                } else {
                    div()
                        .flex_none()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded_full()
                        .bg(look.initials_bg)
                        .border_1()
                        .border_color(look.avatar_ring)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.muted)
                        .child(author_initials(t.author.as_ref()))
                        .into_any_element()
                };

                let stars_el: Option<AnyElement> = t.rating.map(|r| {
                    let mut row = div().flex().gap(px(2.)).mb(px(-4.));
                    for s in 1..=5u8 {
                        row = row.child(star_glyph(if s <= r { look.star } else { look.star_off }));
                    }
                    row.into_any_element()
                });

                let st_hov = state.clone();
                let card_pad_x = if narrow_phone { px(18.) } else { px(20.) };
                let quote_fs = if narrow_phone { px(15.) } else { px(14.) };
                let quote_lh = if narrow_phone {
                    px(15.0 * 1.58)
                } else {
                    px(14.0 * 1.6)
                };

                let card = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("tw-{col_idx}-{copy_idx}-{idx}"),
                    )))
                    .when(copy_idx == 0, |d| d.aria_label(t.author.clone()))
                    .w_full()
                    .py(px(18.))
                    .px(card_pad_x)
                    .rounded(look.card_radius)
                    .bg(look.card)
                    .shadow(if is_hov {
                        look.lift.clone()
                    } else {
                        look.shadow.clone()
                    })
                    .when(is_hov, |d| d.relative().top(px(-3.)))
                    .when(dimmed, |d| d.opacity(DIM_OPACITY))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .on_hover(move |h, _, cx| {
                        st_hov.update(cx, |s, cx| {
                            if *h {
                                s.hovered_card = Some((col_idx, idx));
                            } else if s.hovered_card == Some((col_idx, idx)) {
                                s.hovered_card = None;
                            }
                            cx.notify();
                        });
                    })
                    .when_some(stars_el, |d, st| d.child(st))
                    .child(
                        div()
                            .w_full()
                            .text_size(quote_fs)
                            .line_height(quote_lh)
                            .text_color(look.text)
                            .line_clamp(10)
                            .child(t.quote.clone()),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .min_w_0()
                            .child(avatar_el)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_start()
                                            .gap(px(5.))
                                            .min_w_0()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .line_height(px(18.))
                                            .text_color(look.ink)
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .line_clamp(2)
                                                    .child(t.author.clone()),
                                            )
                                            .when(t.verified, |d| {
                                                d.child(verified_glyph(look.faint, look.card))
                                            }),
                                    )
                                    .when_some(meta_str, |d, m| {
                                        d.child(
                                            div()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .line_clamp(2)
                                                .text_size(px(12.5))
                                                .line_height(px(17.))
                                                .text_color(look.muted)
                                                .child(m),
                                        )
                                    }),
                            ),
                    )
                    .test_support();

                div().w_full().pb(card_gap).child(card).into_any_element()
            };

        let mut cols_row = div().w_full().flex().gap(CARD_GAP);
        if !reduced {
            cols_row = cols_row.h_full();
        }

        for (col_idx, col_items) in dealt.iter().enumerate() {
            if reduced {
                let mut col_div = div().flex_1().min_w_0().flex().flex_col();
                for (n, t) in col_items.iter().enumerate() {
                    col_div = col_div.child(build_card(t, col_idx, 0, n));
                }
                cols_row = cols_row.child(col_div);
                continue;
            }

            let est_set_h = if measured_sets[col_idx] > 1.0 {
                measured_sets[col_idx]
            } else {
                (col_items.len() as f32 * 190.0).max(200.0)
            };
            let wall_h = self.height.as_f32().max(200.0);
            let copies = ((wall_h / est_set_h).ceil() as usize + 2).clamp(2, 5);
            let offset_y = col_offsets[col_idx];
            let is_drag = dragging_col == Some(col_idx);

            let mut track = div().w_full().flex().flex_col().mt(px(-offset_y));

            for c in 0..copies {
                let mut set = div().relative().w_full().flex().flex_col();
                if c == 0 {
                    let st_m = state.clone();
                    set = set.child(
                        canvas(
                            move |bounds: Bounds<Pixels>, _, cx| {
                                let h = bounds.size.height;
                                let s = st_m.read(cx);
                                if col_idx < 3 && (s.set_heights[col_idx].get() - h).abs() > px(0.5)
                                {
                                    s.set_heights[col_idx].set(h);
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0()
                        .size_full(),
                    );
                }
                for (n, t) in col_items.iter().enumerate() {
                    set = set.child(build_card(t, col_idx, c, n));
                }
                track = track.child(set);
            }

            let st_hov = state.clone();
            let st_down = state.clone();
            let st_move = state.clone();
            let st_up = state.clone();

            let col_el = div()
                .id(ElementId::from((self.id.clone(), format!("col-{col_idx}"))))
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .cursor(if is_drag {
                    CursorStyle::ClosedHand
                } else {
                    CursorStyle::OpenHand
                })
                .on_hover(move |h, _, cx| {
                    st_hov.update(cx, |s, cx| {
                        if col_idx < 3 && s.col_hovered[col_idx] != *h {
                            s.col_hovered[col_idx] = *h;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                    st_down.update(cx, |s, cx| {
                        s.drag = Some(DragState {
                            col: col_idx,
                            last_y: ev.position.y.as_f32(),
                            last_t: Instant::now(),
                        });
                        cx.notify();
                    });
                })
                .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                    st_move.update(cx, |s, cx| {
                        let Some(d) = s.drag.as_mut() else {
                            return;
                        };
                        if d.col != col_idx {
                            return;
                        }
                        let now = Instant::now();
                        let cur_y = ev.position.y.as_f32();
                        let dy = cur_y - d.last_y;
                        let dt = now
                            .saturating_duration_since(d.last_t)
                            .as_secs_f32()
                            .max(0.008);
                        d.last_y = cur_y;
                        d.last_t = now;
                        if col_idx < 3 {
                            s.cols[col_idx].y -= dy;
                            let h = s.cols[col_idx].set_h;
                            if h > 1.0 {
                                s.cols[col_idx].y = s.cols[col_idx].y.rem_euclid(h);
                            }
                            s.cols[col_idx].v = (-dy / dt).clamp(-1200.0, 1200.0);
                        }
                        cx.notify();
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_ev: &MouseUpEvent, _, cx| {
                    st_up.update(cx, |s, cx| {
                        if s.drag.as_ref().is_some_and(|d| d.col == col_idx) {
                            s.drag = None;
                            cx.notify();
                        }
                    });
                })
                .child(track);

            cols_row = cols_row.child(col_el);
        }

        let st_w = state.clone();
        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.label)
            .test_support()
            .relative()
            .w_full()
            .min_w_0()
            .px(px(12.))
            .font_family(theme.font_family)
            .when(!reduced, |d| d.h(self.height).overflow_hidden())
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(cols_row);

        if !reduced {
            root = root
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(FADE_HEIGHT)
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(look.fade_bg, 0.),
                            linear_color_stop(look.fade_bg.opacity(0.), 1.),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(FADE_HEIGHT)
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(look.fade_bg.opacity(0.), 0.),
                            linear_color_stop(look.fade_bg, 1.),
                        )),
                );
        }

        root
    }
}

//! riff-uiux `LogoMarquee`: seamless horizontal logo strip with 1 or 2
//! opposite-direction rows, grayscale-to-brand hover lift, optional wordmark
//! or caption labels, pointer-drag inertial scrubbing, keyboard scrubbing,
//! edge fade overlays, and reduced-motion static wrap mode.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, Window, canvas, div, font, img, linear_color_stop, linear_gradient,
    prelude::FluentBuilder as _, px,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::paint::{mix, tracked_font_text_el};
use crate::theme::RiffTheme;
use style::{DIM_OPACITY, Look, NARROW_BP, ROW_GAP};

/// Custom vector mark renderer: receives `(height, current_color)`.
pub type LogoMarkRenderer = Arc<dyn Fn(Pixels, Hsla) -> AnyElement + 'static>;
/// Callback fired when a linked/clickable logo is clicked.
pub type LogoSelectHandler = Rc<dyn Fn(&MarqueeLogo, &mut Window, &mut App) + 'static>;

/// Scroll direction of the first marquee row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarqueeDirection {
    #[default]
    Left,
    Right,
}

/// Brand label placement relative to each logo mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarqueeLabels {
    #[default]
    None,
    Below,
    Beside,
}

/// One logo entry in [`LogoMarquee`].
#[derive(Clone)]
pub struct MarqueeLogo {
    pub name: SharedString,
    pub mark: Option<LogoMarkRenderer>,
    pub src: Option<SharedString>,
    pub color: Option<Hsla>,
    pub scale: f32,
    pub href: Option<SharedString>,
}

impl std::fmt::Debug for MarqueeLogo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarqueeLogo")
            .field("name", &self.name)
            .field("has_mark", &self.mark.is_some())
            .field("src", &self.src)
            .field("color", &self.color)
            .field("scale", &self.scale)
            .field("href", &self.href)
            .finish()
    }
}

impl MarqueeLogo {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            mark: None,
            src: None,
            color: None,
            scale: 1.0,
            href: None,
        }
    }

    pub fn mark(mut self, renderer: impl Fn(Pixels, Hsla) -> AnyElement + 'static) -> Self {
        self.mark = Some(Arc::new(renderer));
        self
    }

    pub fn src(mut self, src: impl Into<SharedString>) -> Self {
        self.src = Some(src.into());
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        self
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }
}

/// Deterministic pin state for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct LogoMarqueePin {
    /// Freeze the marquee at this elapsed animation timestamp.
    pub freeze: Option<Duration>,
    /// Pin a hovered `(row_index, item_index)`.
    pub hovered: Option<(usize, usize)>,
    /// Override reduced-motion static wrap layout.
    pub reduced_motion: Option<bool>,
}

/// First grapheme uppercased for the fallback letter tile.
pub(crate) fn logo_initial(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return "?".to_owned();
    }
    trimmed
        .graphemes(true)
        .next()
        .map(str::to_uppercase)
        .unwrap_or_else(|| "?".to_owned())
}

/// Splits logos across 1 or 2 rows matching `logo-marquee.tsx`.
pub(crate) fn split_rows(
    logos: &[MarqueeLogo],
    rows: u8,
    direction: MarqueeDirection,
) -> Vec<(Vec<MarqueeLogo>, f32)> {
    let primary_dir = match direction {
        MarqueeDirection::Left => 1.0f32,
        MarqueeDirection::Right => -1.0f32,
    };
    if rows == 2 && logos.len() > 1 {
        let even = logos
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 2 == 0)
            .map(|(_, l)| l.clone())
            .collect();
        let odd = logos
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, l)| l.clone())
            .collect();
        vec![(even, primary_dir), (odd, -primary_dir)]
    } else {
        vec![(logos.to_vec(), primary_dir)]
    }
}

#[derive(Clone, Debug)]
struct DragState {
    row: usize,
    last_x: f32,
    last_t: Instant,
    moved: f32,
}

#[derive(Clone, Debug)]
struct RowMotion {
    x: f32,
    v: f32,
    set_w: f32,
    seek: f32,
}

impl Default for RowMotion {
    fn default() -> Self {
        Self {
            x: 0.0,
            v: 0.0,
            set_w: 0.0,
            seek: 0.0,
        }
    }
}

struct MarqueeState {
    rows: [RowMotion; 2],
    last_tick: Instant,
    strip_hovered: bool,
    hovered_item: Option<(usize, usize)>,
    drag: Option<DragState>,
    root_width: Cell<Pixels>,
    set_widths: [Cell<Pixels>; 2],
    focus: FocusHandle,
}

impl MarqueeState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            rows: [RowMotion::default(), RowMotion::default()],
            last_tick: Instant::now(),
            strip_hovered: false,
            hovered_item: None,
            drag: None,
            root_width: Cell::new(px(0.)),
            set_widths: [Cell::new(px(0.)), Cell::new(px(0.))],
            focus: cx.focus_handle(),
        }
    }

    fn step(&mut self, row_dirs: &[f32], speed: f32, pause_on_hover: bool, focused: bool) {
        let now = Instant::now();
        let dt = (now.saturating_duration_since(self.last_tick).as_secs_f32()).min(0.05);
        self.last_tick = now;

        for (i, &dir) in row_dirs.iter().enumerate().take(2) {
            let measured = self.set_widths[i].get().as_f32();
            if measured > 1.0 {
                self.rows[i].set_w = measured;
            }
            let w = self.rows[i].set_w;
            if w <= 1.0 {
                continue;
            }
            let dragging = self.drag.as_ref().is_some_and(|d| d.row == i);
            if dragging {
                self.rows[i].x = self.rows[i].x.rem_euclid(w);
                continue;
            }
            let paused = (pause_on_hover && self.strip_hovered) || focused;
            let target = if paused { 0.0 } else { dir * speed };
            let alpha = 1.0 - (-dt * 7.5).exp();
            self.rows[i].v += (target - self.rows[i].v) * alpha;
            if self.rows[i].seek.abs() > 0.25 {
                let s = self.rows[i].seek * (1.0 - (-dt * 12.0).exp());
                self.rows[i].x += s;
                self.rows[i].seek -= s;
            } else if self.rows[i].seek != 0.0 {
                self.rows[i].x += self.rows[i].seek;
                self.rows[i].seek = 0.0;
            }
            self.rows[i].x = (self.rows[i].x + self.rows[i].v * dt).rem_euclid(w);
        }
    }
}

/// Endless horizontal logo strip with smooth hover deceleration, inertial drag
/// scrubbing, brand-colour lift on hover, edge fades, and reduced-motion wrap.
#[derive(IntoElement)]
pub struct LogoMarquee {
    id: ElementId,
    logos: Vec<MarqueeLogo>,
    speed: f32,
    direction: MarqueeDirection,
    rows: u8,
    gap: f32,
    pause_on_hover: bool,
    grayscale: bool,
    labels: MarqueeLabels,
    label: SharedString,
    reduced_motion: bool,
    fade_bg: Option<Hsla>,
    on_select: Option<LogoSelectHandler>,
    pin: Option<LogoMarqueePin>,
}

impl LogoMarquee {
    pub fn new(id: impl Into<ElementId>, logos: impl IntoIterator<Item = MarqueeLogo>) -> Self {
        Self {
            id: id.into(),
            logos: logos.into_iter().collect(),
            speed: 40.0,
            direction: MarqueeDirection::Left,
            rows: 1,
            gap: 56.0,
            pause_on_hover: true,
            grayscale: true,
            labels: MarqueeLabels::None,
            label: "Logos of companies using the product".into(),
            reduced_motion: false,
            fade_bg: None,
            on_select: None,
            pin: None,
        }
    }

    pub fn speed(mut self, px_per_sec: f32) -> Self {
        self.speed = if px_per_sec.is_finite() && px_per_sec >= 0.0 {
            px_per_sec
        } else {
            40.0
        };
        self
    }

    pub fn direction(mut self, direction: MarqueeDirection) -> Self {
        self.direction = direction;
        self
    }

    pub fn rows(mut self, rows: u8) -> Self {
        self.rows = if rows == 2 { 2 } else { 1 };
        self
    }

    pub fn gap(mut self, gap_px: f32) -> Self {
        self.gap = if gap_px.is_finite() && gap_px >= 0.0 {
            gap_px
        } else {
            56.0
        };
        self
    }

    pub fn pause_on_hover(mut self, pause: bool) -> Self {
        self.pause_on_hover = pause;
        self
    }

    pub fn grayscale(mut self, grayscale: bool) -> Self {
        self.grayscale = grayscale;
        self
    }

    pub fn labels(mut self, labels: MarqueeLabels) -> Self {
        self.labels = labels;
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

    /// Background color used for the left/right edge fade gradient.
    /// Defaults to `RiffTheme::surface`.
    pub fn fade_bg(mut self, color: Hsla) -> Self {
        self.fade_bg = Some(color);
        self
    }

    pub fn on_select(mut self, f: impl Fn(&MarqueeLogo, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: LogoMarqueePin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for LogoMarquee {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.logos.is_empty() {
            return div().id(self.id).into_any_element();
        }

        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme, self.fade_bg);
        let pin = self.pin.clone();
        let reduced = pin
            .as_ref()
            .and_then(|p| p.reduced_motion)
            .unwrap_or(self.reduced_motion);
        let frozen = pin.as_ref().and_then(|p| p.freeze);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                MarqueeState::new(cx)
            });

        let rows_data = split_rows(&self.logos, self.rows, self.direction);
        let row_dirs: Vec<f32> = rows_data.iter().map(|(_, d)| *d).collect();
        let focus_handle = state.read(cx).focus.clone();
        let focused = focus_handle.is_focused(window);

        if !reduced && frozen.is_none() {
            state.update(cx, |s, _| {
                s.step(&row_dirs, self.speed, self.pause_on_hover, focused);
            });
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let (root_w, hovered_item, dragging_row, row_offsets, measured_sets) = {
            let s = state.read(cx);
            let hov = pin.as_ref().and_then(|p| p.hovered).or(s.hovered_item);
            let drag_row = s.drag.as_ref().map(|d| d.row);
            let mut offsets = [s.rows[0].x, s.rows[1].x];
            let sets = [
                s.set_widths[0].get().as_f32(),
                s.set_widths[1].get().as_f32(),
            ];
            if let Some(dur) = frozen {
                for (i, &dir) in row_dirs.iter().enumerate().take(2) {
                    let w = sets[i];
                    if w > 1.0 && dur > Duration::ZERO {
                        offsets[i] = (dir * self.speed * dur.as_secs_f32()).rem_euclid(w);
                    } else {
                        offsets[i] = 0.0;
                    }
                }
            }
            (s.root_width.get(), hov, drag_row, offsets, sets)
        };

        let narrow = root_w > px(0.) && root_w <= NARROW_BP;
        let mark_h = if narrow { 22.0f32 } else { 28.0f32 };
        let gap_px = if narrow { self.gap * 0.62 } else { self.gap };
        let view_w = if root_w > px(0.) {
            root_w.as_f32()
        } else {
            960.0
        };
        let fade_w = (view_w * 0.14).min(120.0);

        let named = self.labels != MarqueeLabels::None;
        let mut name_font = font(theme.font_family.clone());
        name_font.weight = FontWeight::SEMIBOLD;

        let build_item = |logo: &MarqueeLogo,
                          row_idx: usize,
                          copy_idx: usize,
                          item_idx: usize,
                          static_mode: bool,
                          window: &mut Window|
         -> AnyElement {
            let is_dragging = dragging_row == Some(row_idx);
            let is_hov = !is_dragging && hovered_item == Some((row_idx, item_idx));
            let row_has_hov = !is_dragging && hovered_item.is_some_and(|(r, _)| r == row_idx);

            let link_color = if self.grayscale {
                if is_hov { look.ink } else { look.muted }
            } else {
                look.ink
            };
            let mark_color = if self.grayscale {
                if is_hov {
                    logo.color.unwrap_or(look.ink)
                } else {
                    look.muted
                }
            } else {
                logo.color.unwrap_or(look.ink)
            };
            let item_opacity = if !self.grayscale && row_has_hov && !is_hov {
                DIM_OPACITY
            } else {
                1.0
            };

            let mark_el: Option<AnyElement> = if let Some(renderer) = &logo.mark {
                let mh = px(mark_h * logo.scale);
                Some(
                    div()
                        .h(px(mark_h))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(renderer(mh, mark_color))
                        .into_any_element(),
                )
            } else if let Some(src) = &logo.src {
                let mh = px(mark_h * logo.scale);
                Some(
                    div()
                        .h(px(mark_h))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(self.grayscale && !is_hov, |d| d.opacity(0.6))
                        .child(
                            img(src.clone())
                                .h(mh)
                                .max_w(px(mark_h * 5.0))
                                .object_fit(ObjectFit::Contain),
                        )
                        .into_any_element(),
                )
            } else if !named {
                Some(
                    div()
                        .w(px(mark_h))
                        .h(px(mark_h))
                        .rounded(px(mark_h * 0.26))
                        .bg(mix(Hsla::transparent_black(), mark_color, 0.14))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(mark_h * 0.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(mark_h * 0.5))
                        .text_color(mark_color)
                        .child(logo_initial(logo.name.as_ref()))
                        .into_any_element(),
                )
            } else {
                None
            };

            let name_el: Option<AnyElement> = match self.labels {
                MarqueeLabels::None => None,
                MarqueeLabels::Beside => {
                    let fs = mark_h * 0.68;
                    let el = tracked_font_text_el(
                        logo.name.clone(),
                        name_font.clone(),
                        px(fs),
                        px(fs * 1.15),
                        px(fs * -0.025),
                        link_color,
                        window,
                    );
                    Some(
                        div()
                            .max_w(px(mark_h * 9.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(el)
                            .into_any_element(),
                    )
                }
                MarqueeLabels::Below => Some(
                    div()
                        .max_w(px(mark_h * 9.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(14.))
                        .text_color(look.label)
                        .child(logo.name.clone())
                        .into_any_element(),
                ),
            };

            let st_hov = state.clone();
            let is_link = logo.href.is_some() || self.on_select.is_some();
            let on_sel = self.on_select.clone();
            let logo_cb = logo.clone();
            let is_primary_copy = copy_idx == 0;

            let inner = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("lm-{row_idx}-{copy_idx}-{item_idx}"),
                )))
                .when(is_primary_copy && is_link, |d| {
                    d.role(Role::Link).aria_label(logo.name.clone())
                })
                .when(is_primary_copy && !is_link, |d| {
                    d.aria_label(logo.name.clone())
                })
                .rounded(px(8.))
                .opacity(item_opacity)
                .flex()
                .when(self.labels == MarqueeLabels::Below, |d| {
                    d.flex_col().items_center().gap(px(8.))
                })
                .when(self.labels != MarqueeLabels::Below, |d| {
                    d.items_center().gap(px(mark_h * 0.32))
                })
                .when(is_link, |d| d.cursor(CursorStyle::PointingHand))
                .on_hover(move |h, _, cx| {
                    st_hov.update(cx, |s, cx| {
                        if *h {
                            s.hovered_item = Some((row_idx, item_idx));
                        } else if s.hovered_item == Some((row_idx, item_idx)) {
                            s.hovered_item = None;
                        }
                        cx.notify();
                    });
                })
                .when(is_link, |d| {
                    d.on_click(move |_, window, cx| {
                        if let Some(cb) = &on_sel {
                            cb(&logo_cb, window, cx);
                        }
                    })
                })
                .when_some(mark_el, |d, m| d.child(m))
                .when_some(name_el, |d, n| d.child(n))
                .test_support();

            if static_mode {
                div()
                    .flex_none()
                    .mx(px(gap_px * 0.5))
                    .child(inner)
                    .into_any_element()
            } else {
                div()
                    .flex_none()
                    .mr(px(gap_px))
                    .child(inner)
                    .into_any_element()
            }
        };

        let st_enter = state.clone();
        let st_key = state.clone();
        let st_w = state.clone();

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Region)
            .aria_label(self.label.clone())
            .test_support()
            .relative()
            .w_full()
            .min_w_0()
            .font_family(theme.font_family.clone())
            .flex()
            .flex_col()
            .gap(ROW_GAP)
            .when(!reduced, |d| {
                d.track_focus(&focus_handle)
                    .on_hover(move |h, _, cx| {
                        st_enter.update(cx, |s, cx| {
                            if s.strip_hovered != *h {
                                s.strip_hovered = *h;
                                cx.notify();
                            }
                        });
                    })
                    .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                        let key = ev.keystroke.key.as_str();
                        if key == "left" || key == "right" {
                            let delta = if key == "left" { -160.0 } else { 160.0 };
                            st_key.update(cx, |s, cx| {
                                for r in &mut s.rows {
                                    r.seek += delta;
                                }
                                cx.notify();
                            });
                        }
                    })
            })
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
            );

        if reduced {
            let mut wrap = div()
                .w_full()
                .px(px(8.))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap_y(px(gap_px * 0.5));
            for (idx, logo) in self.logos.iter().enumerate() {
                wrap = wrap.child(build_item(logo, 0, 0, idx, true, window));
            }
            root = root.child(wrap);
            return root.into_any_element();
        }

        for (row_idx, (row_logos, _dir)) in rows_data.iter().enumerate() {
            let est_set_w = if measured_sets[row_idx] > 1.0 {
                measured_sets[row_idx]
            } else {
                (row_logos.len() as f32 * (mark_h + gap_px + if named { 80.0 } else { 0.0 }))
                    .max(120.0)
            };
            let copies = ((view_w / est_set_w).ceil() as usize + 2).clamp(2, 6);
            let offset_x = row_offsets[row_idx];
            let is_drag = dragging_row == Some(row_idx);

            let mut track = div().flex().items_center().ml(px(-offset_x));

            for c in 0..copies {
                let mut set = div().relative().flex_none().flex().items_center();
                if c == 0 {
                    let st_m = state.clone();
                    set = set.child(
                        canvas(
                            move |bounds: Bounds<Pixels>, _, cx| {
                                let w = bounds.size.width;
                                let s = st_m.read(cx);
                                if row_idx < 2 && (s.set_widths[row_idx].get() - w).abs() > px(0.5)
                                {
                                    s.set_widths[row_idx].set(w);
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0()
                        .size_full(),
                    );
                }
                for (k, logo) in row_logos.iter().enumerate() {
                    set = set.child(build_item(logo, row_idx, c, k, false, window));
                }
                track = track.child(set);
            }

            let st_down = state.clone();
            let st_move = state.clone();
            let st_up = state.clone();

            let row_el = div()
                .id(ElementId::from((self.id.clone(), format!("row-{row_idx}"))))
                .relative()
                .w_full()
                .overflow_hidden()
                .py(px(6.))
                .cursor(if is_drag {
                    CursorStyle::ClosedHand
                } else {
                    CursorStyle::OpenHand
                })
                .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                    st_down.update(cx, |s, cx| {
                        s.drag = Some(DragState {
                            row: row_idx,
                            last_x: ev.position.x.as_f32(),
                            last_t: Instant::now(),
                            moved: 0.0,
                        });
                        cx.notify();
                    });
                })
                .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                    st_move.update(cx, |s, cx| {
                        let Some(d) = s.drag.as_mut() else {
                            return;
                        };
                        if d.row != row_idx {
                            return;
                        }
                        let now = Instant::now();
                        let cur_x = ev.position.x.as_f32();
                        let dx = cur_x - d.last_x;
                        let dt = now
                            .saturating_duration_since(d.last_t)
                            .as_secs_f32()
                            .max(0.008);
                        d.moved += dx.abs();
                        d.last_x = cur_x;
                        d.last_t = now;
                        if row_idx < 2 {
                            s.rows[row_idx].x -= dx;
                            let w = s.rows[row_idx].set_w;
                            if w > 1.0 {
                                s.rows[row_idx].x = s.rows[row_idx].x.rem_euclid(w);
                            }
                            s.rows[row_idx].v = (-dx / dt).clamp(-1400.0, 1400.0);
                        }
                        cx.notify();
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_ev: &MouseUpEvent, _, cx| {
                    st_up.update(cx, |s, cx| {
                        if s.drag.as_ref().is_some_and(|d| d.row == row_idx) {
                            s.drag = None;
                            cx.notify();
                        }
                    });
                })
                .child(track)
                // Edge fade overlays matching CSS mask-image linear-gradient(90deg, transparent, #000 fade, #000 100%-fade, transparent)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(px(fade_w))
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(look.fade_bg, 0.),
                            linear_color_stop(look.fade_bg.opacity(0.), 1.),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .w(px(fade_w))
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(look.fade_bg.opacity(0.), 0.),
                            linear_color_stop(look.fade_bg, 1.),
                        )),
                );

            root = root.child(row_el);
        }

        root.into_any_element()
    }
}

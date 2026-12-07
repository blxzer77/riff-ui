//! riff-uiux `Pagination`: range indicator, optional rows-per-page selector,
//! previous/next steppers, and fixed-slot tabular page numbers with ellipses.
//! Backed by `gpui-base`'s `Pagination` landmark and `PaginationState` model.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::{Pagination as BasePagination, PaginationState};
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, anchored,
    canvas, deferred, div, point, prelude::FluentBuilder as _, px, size,
};

use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
use style::{
    FONT_SIZE, GAP_MIN_WIDTH, HEIGHT, INFO_GAP, LINE_HEIGHT, Look, PAGES_GAP, ROW_GAP_X, ROW_GAP_Y,
    SELECT_ICON_SIZE, SIZE_GAP, STEP_ICON_SIZE,
};

pub type PageChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;
pub type PageSizeChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// Computes the exact riff-uiux pagination slots (`0` represents `…`).
/// Once `count > 2 * sib + 5`, the number of slots stays constant at `2 * sib + 5`.
pub(crate) fn slots(page: usize, count: usize, sib: usize) -> Vec<usize> {
    let n = 2 * sib + 5;
    if count <= n {
        return (1..=count).collect();
    }
    if page <= sib + 3 {
        let mut out: Vec<usize> = (1..=(n - 2)).collect();
        out.push(0);
        out.push(count);
        return out;
    }
    if page + sib >= count - 2 {
        let mut out = vec![1, 0];
        out.extend((count - (n - 3))..=count);
        return out;
    }
    let mut out = vec![1, 0];
    out.extend((page - sib)..=(page + sib));
    out.push(0);
    out.push(count);
    out
}

/// Computes the page holding the first row of `page` after switching from `old_size` to `new_size`.
pub(crate) fn page_for_new_size(page: usize, old_size: usize, new_size: usize) -> usize {
    let first_zero_based = page.saturating_sub(1).saturating_mul(old_size.max(1));
    first_zero_based / new_size.max(1) + 1
}

/// Normalizes `page_sizes`: merges current `size`, drops zeros, deduplicates, and sorts ascending.
pub(crate) fn normalized_sizes(page_sizes: &[usize], current: usize) -> Vec<usize> {
    let mut list: Vec<usize> = page_sizes
        .iter()
        .copied()
        .chain(std::iter::once(current))
        .filter(|&s| s > 0)
        .collect();
    list.sort_unstable();
    list.dedup();
    list
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PaginationPin {
    pub hover_all: bool,
    pub focus_page: Option<usize>,
    pub focus_next: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoverTarget {
    Prev,
    Next,
    Page(usize),
    Select,
}

struct PgnState {
    hovered: Option<HoverTarget>,
    select_open: bool,
    select_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl PgnState {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            hovered: None,
            select_open: false,
            select_bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }
}

/// Pagination bar matching riff-uiux's `Pagination`.
#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    page: usize,
    total: Option<usize>,
    page_size: usize,
    page_count: Option<usize>,
    page_sizes: Vec<usize>,
    siblings: usize,
    compact: bool,
    disabled: bool,
    accessibility_label: SharedString,
    width: Option<Pixels>,
    on_page_change: Option<PageChangeHandler>,
    on_page_size_change: Option<PageSizeChangeHandler>,
    pin: PaginationPin,
}

impl Pagination {
    pub fn new(id: impl Into<ElementId>, page: usize) -> Self {
        Self {
            id: id.into(),
            page,
            total: None,
            page_size: 20,
            page_count: None,
            page_sizes: Vec::new(),
            siblings: 1,
            compact: false,
            disabled: false,
            accessibility_label: "Pagination".into(),
            width: None,
            on_page_change: None,
            on_page_size_change: None,
            pin: PaginationPin::default(),
        }
    }

    /// Total number of rows — computes page count and displays `"1–25 of 1,284"`.
    pub fn total(mut self, total: usize) -> Self {
        self.total = Some(total);
        self
    }

    /// Rows per page (default `20`).
    pub fn page_size(mut self, page_size: usize) -> Self {
        self.page_size = page_size.max(1);
        self
    }

    /// Explicit page count when total row count is unknown (displays `"Page 3 of 12"`).
    pub fn page_count(mut self, page_count: usize) -> Self {
        self.page_count = Some(page_count.max(1));
        self
    }

    /// Enables the "Rows per page" selector with these options.
    pub fn page_sizes(mut self, sizes: impl IntoIterator<Item = usize>) -> Self {
        self.page_sizes = sizes.into_iter().collect();
        self
    }

    /// Page numbers on each side of the current page (default `1`).
    pub fn siblings(mut self, siblings: usize) -> Self {
        self.siblings = siblings;
        self
    }

    /// Only renders the range text and prev/next buttons.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = label.into();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_page_change(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_change = Some(Rc::new(handler));
        self
    }

    pub fn on_page_size_change(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_size_change = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: PaginationPin) -> Self {
        self.pin = pin;
        self
    }
}

fn paint_chevron_h(bounds: Bounds<Pixels>, left: bool, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.;
    let sy = bounds.size.height / 24.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut b = PathBuilder::stroke(sx * 1.5);
    if left {
        b.move_to(p(15., 6.));
        b.curve_to(p(9., 12.), p(9., 10.42));
        b.curve_to(p(15., 18.), p(9., 13.58));
    } else {
        b.move_to(p(9., 6.));
        b.curve_to(p(15., 12.), p(15., 10.42));
        b.curve_to(p(9., 18.), p(15., 13.58));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_chevron_down(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.;
    let sy = bounds.size.height / 24.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut b = PathBuilder::stroke(sx * 1.5);
    b.move_to(p(18., 9.));
    b.curve_to(p(12., 15.), p(13.58, 15.));
    b.curve_to(p(6., 9.), p(10.42, 15.));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn measure_tabular(
    text: &str,
    weight: FontWeight,
    font_family: &SharedString,
    window: &mut Window,
) -> Pixels {
    let mut f = gpui_kit::font(font_family.clone());
    f.weight = weight;
    f.features = paint::tabular_figures();
    let run = gpui_kit::TextRun {
        len: text.len(),
        font: f,
        color: Hsla::black(),
        ..Default::default()
    };
    window
        .text_system()
        .shape_line(SharedString::from(text.to_owned()), FONT_SIZE, &[run], None)
        .width
}

fn tabular_text_el(
    text: impl Into<SharedString>,
    font_family: SharedString,
    weight: FontWeight,
    color: Hsla,
    window: &mut Window,
) -> AnyElement {
    let text: SharedString = text.into();
    let mut f = gpui_kit::font(font_family);
    f.weight = weight;
    f.features = paint::tabular_figures();
    let run = gpui_kit::TextRun {
        len: text.len(),
        font: f,
        color,
        ..Default::default()
    };
    let line = window
        .text_system()
        .shape_line(text, FONT_SIZE, &[run], None);
    let width = line.width;
    let line_rc = std::sync::Arc::new(line);
    div()
        .flex_none()
        .w(width)
        .h(LINE_HEIGHT)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let ascent = line_rc.ascent.round();
                    let descent = line_rc.descent.round();
                    let box_h = ascent + descent;
                    let baseline = bounds.top() + (bounds.size.height - box_h) * 0.5 + ascent;
                    let sf = window.scale_factor();
                    let snapped = px((baseline.as_f32() * sf + 0.5).floor() / sf);
                    let origin = point(bounds.left(), snapped);
                    let taps = [paint::Tap {
                        offset: Point::default(),
                        weight: 1.,
                    }];
                    paint::paint_text_tracked(
                        &line_rc,
                        origin,
                        FONT_SIZE,
                        px(0.),
                        color,
                        Scale {
                            center: bounds.center(),
                            factor: 1.,
                        },
                        &taps,
                        window,
                    );
                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl RenderOnce for Pagination {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::from_theme(&theme);
        let state_entity: Entity<PgnState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| PgnState::new(cx));

        let page_size = self.page_size.max(1);
        let count = match self.total {
            Some(rows) => rows.div_ceil(page_size).max(1),
            None => self.page_count.unwrap_or(1).max(1),
        };
        let page = self.page.clamp(1, count);

        let mut base_state = PaginationState::new(page, count).disabled(self.disabled);
        if let Some(handler) = self.on_page_change.clone() {
            base_state = base_state.on_change(move |next, window, cx| {
                handler(next, window, cx);
            });
        }

        let (hovered, select_open, select_bounds) = {
            let st = state_entity.read(cx);
            (st.hovered, st.select_open, st.select_bounds.clone())
        };

        let digits = paint::format_grouped(count as u64).len();
        let ch_w = {
            let mut f = gpui_kit::font(theme.font_family.clone());
            f.weight = FontWeight::NORMAL;
            let run = gpui_kit::TextRun {
                len: 1,
                font: f,
                color: Hsla::black(),
                ..Default::default()
            };
            window
                .text_system()
                .shape_line("0".into(), FONT_SIZE, &[run], None)
                .width
        };
        let num_min_w = HEIGHT.max(px((ch_w.as_f32() * digits as f32 + 16.).round()));

        let sizes = if self.page_sizes.is_empty() {
            None
        } else {
            Some(normalized_sizes(&self.page_sizes, page_size))
        };

        // Determine if numbers fit when an explicit width is provided.
        let slot_list = slots(page, count, self.siblings);
        let numbers_visible = if self.compact {
            false
        } else if let Some(w) = self.width {
            let pages_w = HEIGHT * 2.
                + slot_list
                    .iter()
                    .map(|&p| if p == 0 { GAP_MIN_WIDTH } else { num_min_w })
                    .fold(px(0.), |a, b| a + b)
                + PAGES_GAP * (slot_list.len() + 1) as f32;
            pages_w <= w
        } else {
            true
        };

        // Build info section (rows-per-page + range text).
        let mut info = div().flex().items_center().gap(INFO_GAP).min_w_0();

        let mut select_overlay: Option<AnyElement> = None;
        if let Some(size_options) = sizes {
            let current_size_label = paint::format_grouped(page_size as u64);
            let max_opt_w = size_options
                .iter()
                .map(|&s| {
                    measure_tabular(
                        &paint::format_grouped(s as u64),
                        FontWeight::MEDIUM,
                        &theme.font_family,
                        window,
                    )
                })
                .fold(px(0.), Pixels::max);
            let select_w = max_opt_w + px(11. + 28. + 4.);
            let select_hovered =
                !self.disabled && (hovered == Some(HoverTarget::Select) || self.pin.hover_all);
            let select_bg = if select_hovered {
                look.surface_hover
            } else {
                look.surface
            };
            let st_h = state_entity.clone();
            let st_c = state_entity.clone();
            let sb_ref = select_bounds.clone();
            let chevron_col = look.muted;
            let disabled = self.disabled;

            let select_trigger = div()
                .id((self.id.clone(), "size-select"))
                .role(Role::Button)
                .aria_label("Rows per page")
                .aria_expanded(select_open)
                .relative()
                .h(HEIGHT)
                .min_w(select_w)
                .pl(px(11.))
                .pr(px(28.))
                .flex()
                .items_center()
                .rounded(look.radius)
                .bg(select_bg)
                .border_1()
                .border_color(look.line)
                .shadow(vec![look.shadow.clone()])
                .when(!disabled, |d| {
                    d.cursor_pointer()
                        .on_hover(move |h, _, cx| {
                            st_h.update(cx, |s, cx| {
                                let next = if *h {
                                    Some(HoverTarget::Select)
                                } else if s.hovered == Some(HoverTarget::Select) {
                                    None
                                } else {
                                    s.hovered
                                };
                                if s.hovered != next {
                                    s.hovered = next;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_c.update(cx, |s, cx| {
                                s.select_open = !s.select_open;
                                cx.notify();
                            });
                        })
                })
                .child(tabular_text_el(
                    current_size_label,
                    theme.font_family.clone(),
                    FontWeight::MEDIUM,
                    look.ink,
                    window,
                ))
                .child(
                    div()
                        .absolute()
                        .right(px(9.))
                        .size(SELECT_ICON_SIZE)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    paint_chevron_down(bounds, chevron_col, window);
                                },
                            )
                            .size_full(),
                        ),
                )
                .child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |bounds, _, _| {
                                sb_ref.set(bounds);
                            },
                            |_, (), _, _| {},
                        )
                        .size_full(),
                    ),
                );

            info = info.child(
                div()
                    .flex()
                    .items_center()
                    .gap(SIZE_GAP)
                    .when(self.disabled, |d| d.opacity(0.5))
                    .child(
                        div()
                            .text_size(FONT_SIZE)
                            .line_height(LINE_HEIGHT)
                            .text_color(look.muted)
                            .child("Rows per page"),
                    )
                    .child(select_trigger),
            );

            if select_open && !self.disabled {
                let trigger = select_bounds.get();
                let viewport = Bounds::new(Point::default(), window.viewport_size());
                let menu_w = trigger.size.width.max(px(72.));
                let menu_h = px(size_options.len() as f32 * 30. + 8.);
                let placed = overlay::place_side_with(
                    trigger,
                    size(menu_w, menu_h),
                    viewport,
                    OverlaySide::Bottom,
                    OverlayAlign::Start,
                    px(4.),
                    px(8.),
                    false,
                    PlaceOptions::default(),
                );
                let st_close = state_entity.clone();
                let menu_items: Vec<AnyElement> = size_options
                    .into_iter()
                    .map(|opt| {
                        let selected = opt == page_size;
                        let st_pick = state_entity.clone();
                        let on_size = self.on_page_size_change.clone();
                        let on_page = self.on_page_change.clone();
                        div()
                            .id(SharedString::from(format!("{}-sz-{opt}", self.id)))
                            .h(px(30.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .rounded(look.menu_item_radius)
                            .bg(if selected {
                                look.active
                            } else {
                                Hsla::transparent_black()
                            })
                            .text_color(if selected { look.ink } else { look.text })
                            .font_weight(if selected {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_size(FONT_SIZE)
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_pick.update(cx, |s, cx| {
                                    s.select_open = false;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_size {
                                    cb(opt, window, cx);
                                }
                                let keep = page_for_new_size(page, page_size, opt);
                                if keep != page
                                    && let Some(cb) = &on_page
                                {
                                    cb(keep, window, cx);
                                }
                            })
                            .child(paint::format_grouped(opt as u64))
                            .into_any_element()
                    })
                    .collect();

                let sb_out = select_bounds.clone();
                select_overlay = Some(
                    deferred(
                        anchored().position(placed.origin).child(
                            div()
                                .id((self.id.clone(), "size-menu"))
                                .w(menu_w)
                                .p(px(4.))
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .rounded(look.menu_radius)
                                .bg(look.overlay)
                                .shadow(look.menu_shadow.clone())
                                .font_family(theme.font_family.clone())
                                .on_mouse_down_out(move |ev: &MouseDownEvent, _, cx| {
                                    if sb_out.get().contains(&ev.position) {
                                        return;
                                    }
                                    st_close.update(cx, |s, cx| {
                                        s.select_open = false;
                                        cx.notify();
                                    });
                                })
                                .children(menu_items),
                        ),
                    )
                    .into_any_element(),
                );
            }
        }

        // Range text
        let range_el: AnyElement = match self.total {
            Some(0) => tabular_text_el(
                "0 of 0",
                theme.font_family.clone(),
                FontWeight::NORMAL,
                look.text,
                window,
            ),
            Some(rows) => {
                let first = (page - 1) * page_size + 1;
                let last = (page * page_size).min(rows);
                let left = format!(
                    "{}–{} ",
                    paint::format_grouped(first as u64),
                    paint::format_grouped(last as u64)
                );
                let right = format!(" {}", paint::format_grouped(rows as u64));
                div()
                    .flex()
                    .items_center()
                    .child(tabular_text_el(
                        left,
                        theme.font_family.clone(),
                        FontWeight::NORMAL,
                        look.text,
                        window,
                    ))
                    .child(tabular_text_el(
                        "of",
                        theme.font_family.clone(),
                        FontWeight::NORMAL,
                        look.muted,
                        window,
                    ))
                    .child(tabular_text_el(
                        right,
                        theme.font_family.clone(),
                        FontWeight::NORMAL,
                        look.text,
                        window,
                    ))
                    .into_any_element()
            }
            None => {
                let left = format!("Page {} ", paint::format_grouped(page as u64));
                let right = format!(" {}", paint::format_grouped(count as u64));
                div()
                    .flex()
                    .items_center()
                    .child(tabular_text_el(
                        left,
                        theme.font_family.clone(),
                        FontWeight::NORMAL,
                        look.text,
                        window,
                    ))
                    .child(tabular_text_el(
                        "of",
                        theme.font_family.clone(),
                        FontWeight::NORMAL,
                        look.muted,
                        window,
                    ))
                    .child(tabular_text_el(
                        right,
                        theme.font_family.clone(),
                        FontWeight::NORMAL,
                        look.text,
                        window,
                    ))
                    .into_any_element()
            }
        };
        info = info.child(range_el);

        // Build prev/numbers/next list
        let prev_disabled = self.disabled || page <= 1;
        let next_disabled = self.disabled || page >= count;

        let make_step = |is_prev: bool, step_disabled: bool| {
            let target = if is_prev {
                HoverTarget::Prev
            } else {
                HoverTarget::Next
            };
            let is_hovered = !step_disabled && (hovered == Some(target) || self.pin.hover_all);
            let is_focused = !is_prev && self.pin.focus_next;
            let bg = if is_hovered {
                look.surface_hover
            } else {
                look.surface
            };
            let fg = if is_hovered { look.ink } else { look.muted };
            let st_h = state_entity.clone();
            let base_c = base_state.clone();
            let dest = if is_prev {
                page.saturating_sub(1)
            } else {
                page.saturating_add(1)
            };
            let r = look.radius;
            let focus_col = look.focus;
            let aria = if is_prev {
                "Previous page"
            } else {
                "Next page"
            };
            let suffix = if is_prev { "prev" } else { "next" };

            div()
                .id((self.id.clone(), suffix))
                .role(Role::Button)
                .aria_label(aria)
                .relative()
                .flex_none()
                .size(HEIGHT)
                .flex()
                .items_center()
                .justify_center()
                .rounded(r)
                .bg(bg)
                .border_1()
                .border_color(look.line)
                .when(!step_disabled, |d| {
                    d.shadow(vec![look.shadow.clone()])
                        .cursor_pointer()
                        .on_hover(move |h, _, cx| {
                            st_h.update(cx, |s, cx| {
                                let next = if *h {
                                    Some(target)
                                } else if s.hovered == Some(target) {
                                    None
                                } else {
                                    s.hovered
                                };
                                if s.hovered != next {
                                    s.hovered = next;
                                    cx.notify();
                                }
                            });
                        })
                        .on_click(move |_, window, cx| {
                            base_c.request_page(dest, window, cx);
                        })
                })
                .when(step_disabled, |d| d.opacity(0.45))
                .child(
                    div().size(STEP_ICON_SIZE).flex_none().child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                paint_chevron_h(bounds, is_prev, fg, window);
                            },
                        )
                        .size_full(),
                    ),
                )
                .when(is_focused, |d| {
                    d.child(
                        div().absolute().inset_0().child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    paint::paint_focus_ring(
                                        bounds,
                                        r,
                                        focus_col,
                                        Scale {
                                            center: bounds.center(),
                                            factor: 1.,
                                        },
                                        window,
                                    );
                                },
                            )
                            .size_full(),
                        ),
                    )
                })
                .into_any_element()
        };

        let mut pages_children: Vec<AnyElement> = Vec::new();
        pages_children.push(make_step(true, prev_disabled));

        if numbers_visible {
            for (idx, p) in slot_list.into_iter().enumerate() {
                if p == 0 {
                    pages_children.push(
                        div()
                            .id(SharedString::from(format!("{}-gap-{idx}", self.id)))
                            .flex_none()
                            .min_w(GAP_MIN_WIDTH)
                            .h(HEIGHT)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(FONT_SIZE)
                            .line_height(LINE_HEIGHT)
                            .text_color(look.faint)
                            .child("…")
                            .into_any_element(),
                    );
                } else {
                    let is_current = p == page;
                    let target = HoverTarget::Page(p);
                    let is_hovered = !self.disabled
                        && !is_current
                        && (hovered == Some(target) || self.pin.hover_all);
                    let is_focused = self.pin.focus_page == Some(p);
                    let bg = if is_current {
                        look.active
                    } else if is_hovered {
                        look.wash
                    } else {
                        Hsla::transparent_black()
                    };
                    let fg = if is_current || is_hovered {
                        look.ink
                    } else {
                        look.text
                    };
                    let weight = if is_current {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    };
                    let st_h = state_entity.clone();
                    let base_c = base_state.clone();
                    let r = look.radius;
                    let focus_col = look.focus;
                    let label = paint::format_grouped(p as u64);

                    pages_children.push(
                        div()
                            .id(SharedString::from(format!("{}-p-{p}", self.id)))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format!("Page {label}")))
                            .relative()
                            .flex_none()
                            .min_w(num_min_w)
                            .h(HEIGHT)
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(r)
                            .bg(bg)
                            .when(!self.disabled && !is_current, |d| {
                                d.cursor_pointer()
                                    .on_hover(move |h, _, cx| {
                                        st_h.update(cx, |s, cx| {
                                            let next = if *h {
                                                Some(target)
                                            } else if s.hovered == Some(target) {
                                                None
                                            } else {
                                                s.hovered
                                            };
                                            if s.hovered != next {
                                                s.hovered = next;
                                                cx.notify();
                                            }
                                        });
                                    })
                                    .on_click(move |_, window, cx| {
                                        base_c.request_page(p, window, cx);
                                    })
                            })
                            .child(tabular_text_el(
                                label,
                                theme.font_family.clone(),
                                weight,
                                fg,
                                window,
                            ))
                            .when(is_focused, |d| {
                                d.child(
                                    div().absolute().inset_0().child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, (), window, _| {
                                                paint::paint_focus_ring(
                                                    bounds,
                                                    r,
                                                    focus_col,
                                                    Scale {
                                                        center: bounds.center(),
                                                        factor: 1.,
                                                    },
                                                    window,
                                                );
                                            },
                                        )
                                        .size_full(),
                                    ),
                                )
                            })
                            .into_any_element(),
                    );
                }
            }
        }

        pages_children.push(make_step(false, next_disabled));

        let pages_row = div()
            .ml_auto()
            .flex()
            .items_center()
            .gap(PAGES_GAP)
            .when(self.disabled, |d| d.opacity(0.5))
            .children(pages_children);

        BasePagination::new(self.id, base_state)
            .accessibility_label(self.accessibility_label)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(ROW_GAP_X)
            .gap_y(ROW_GAP_Y)
            .min_w_0()
            .when_some(self.width, |d, w| d.w(w))
            .font_family(theme.font_family)
            .text_size(FONT_SIZE)
            .line_height(LINE_HEIGHT)
            .text_color(look.muted)
            .child(info)
            .child(pages_row)
            .when_some(select_overlay, |d, ov| d.child(ov))
    }
}

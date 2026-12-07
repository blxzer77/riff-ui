//! riff-uiux `ScrollArea`: scrollable box with an overlaid slim pill scrollbar
//! that appears on hover/scroll/always, expands on hover, supports thumb
//! dragging and track paging, and optionally paints soft edge fades where
//! additional content overflows.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, ElementId, Entity, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, RenderOnce, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window, canvas,
    div, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px, quad,
};

use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
use style::{
    BAR_THICKNESS, FADE_CAP, Look, MIN_THUMB_LEN, THUMB_INSET, THUMB_SIZE, THUMB_SIZE_HOVER,
};

/// Which axes scroll inside a [`ScrollArea`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum ScrollOrientation {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

impl ScrollOrientation {
    pub fn wants_y(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }

    pub fn wants_x(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }
}

/// When the slim scrollbar is visible.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum ScrollbarVisibility {
    #[default]
    Hover,
    Scroll,
    Always,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollAreaPin {
    pub hovered: bool,
    pub bar_hovered: bool,
    pub dragging: bool,
    pub focused: bool,
}

/// Pure thumb geometry helper matching riff-uiux's `update()`.
pub(crate) fn thumb_geometry(
    viewport: f32,
    content: f32,
    scroll_pos: f32,
    track: f32,
) -> Option<(f32, f32)> {
    if content - viewport <= 1. || track <= 0. || content <= 0. {
        return None;
    }
    let min_len = MIN_THUMB_LEN.as_f32().min(track);
    let len = ((track * viewport / content).round())
        .max(min_len)
        .min(track);
    let max_scroll = (content - viewport).max(1.);
    let clamped_pos = scroll_pos.clamp(0., max_scroll);
    let offset = (track - len) * clamped_pos / max_scroll;
    Some((len, offset))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragAxis {
    Y,
    X,
}

struct DragSession {
    axis: DragAxis,
    start_pointer: f32,
    start_scroll: f32,
    px_per_track_px: f32,
}

struct ScrollAreaState {
    handle: ScrollHandle,
    focus_handle: FocusHandle,
    root_hovered: bool,
    bar_y_hovered: bool,
    bar_x_hovered: bool,
    drag: Option<DragSession>,
    scrolling_until: Option<Instant>,
    last_offset: Point<Pixels>,
    _idle_task: Option<Task<()>>,
    content_bounds: Rc<Cell<Bounds<Pixels>>>,
    viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    initial_scroll_applied: bool,
}

impl ScrollAreaState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            handle: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            root_hovered: false,
            bar_y_hovered: false,
            bar_x_hovered: false,
            drag: None,
            scrolling_until: None,
            last_offset: Point::default(),
            _idle_task: None,
            content_bounds: Rc::new(Cell::new(Bounds::default())),
            viewport_bounds: Rc::new(Cell::new(Bounds::default())),
            initial_scroll_applied: false,
        }
    }

    fn is_scrolling(&self) -> bool {
        self.scrolling_until.is_some_and(|t| Instant::now() < t)
    }

    fn note_scroll(&mut self, cx: &mut Context<Self>) {
        let dur = Duration::from_millis(800);
        self.scrolling_until = Some(Instant::now() + dur);
        self._idle_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(dur).await;
            let _ = this.update(cx, |s, cx| {
                s.scrolling_until = None;
                cx.notify();
            });
        }));
    }
}

/// Custom-scrollbar container matching riff-uiux's `ScrollArea`.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    orientation: ScrollOrientation,
    visibility: ScrollbarVisibility,
    fade: bool,
    fade_color: Option<Hsla>,
    width: Option<Pixels>,
    height: Option<Pixels>,
    max_height: Option<Pixels>,
    radius: Option<Pixels>,
    initial_scroll_y: Option<Pixels>,
    initial_scroll_x: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    children: Vec<AnyElement>,
    pin: ScrollAreaPin,
}

impl ScrollArea {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            orientation: ScrollOrientation::Vertical,
            visibility: ScrollbarVisibility::Hover,
            fade: false,
            fade_color: None,
            width: None,
            height: None,
            max_height: None,
            radius: None,
            initial_scroll_y: None,
            initial_scroll_x: None,
            accessibility_label: None,
            children: Vec::new(),
            pin: ScrollAreaPin::default(),
        }
    }

    pub fn orientation(mut self, orientation: ScrollOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn visibility(mut self, visibility: ScrollbarVisibility) -> Self {
        self.visibility = visibility;
        self
    }

    pub fn fade(mut self, fade: bool) -> Self {
        self.fade = fade;
        self
    }

    /// Background color used for the edge fade overlays (defaults to `theme.surface`).
    pub fn fade_color(mut self, color: Hsla) -> Self {
        self.fade_color = Some(color);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn h(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    pub fn max_height(mut self, max_height: Pixels) -> Self {
        self.max_height = Some(max_height);
        self
    }

    pub fn rounded(mut self, radius: Pixels) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn initial_scroll_y(mut self, y: Pixels) -> Self {
        self.initial_scroll_y = Some(y);
        self
    }

    pub fn initial_scroll_x(mut self, x: Pixels) -> Self {
        self.initial_scroll_x = Some(x);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        let l = label.into();
        self.accessibility_label = (!l.is_empty()).then_some(l);
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = AnyElement>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn pin(mut self, pin: ScrollAreaPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::from_theme(&theme);
        let fade_bg = self.fade_color.unwrap_or(look.fade_bg);
        let state_entity: Entity<ScrollAreaState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| ScrollAreaState::new(cx));

        let (
            handle,
            focus_handle,
            root_hovered,
            bar_y_hovered,
            bar_x_hovered,
            dragging,
            scrolling,
            content_bounds_cell,
            viewport_bounds_cell,
        ) = state_entity.update(cx, |s, cx| {
            if !s.initial_scroll_applied
                && (self.initial_scroll_y.is_some() || self.initial_scroll_x.is_some())
            {
                let ox = -self.initial_scroll_x.unwrap_or(px(0.));
                let oy = -self.initial_scroll_y.unwrap_or(px(0.));
                s.handle.set_offset(point(ox, oy));
                s.last_offset = point(ox, oy);
                s.initial_scroll_applied = true;
            }
            let current_off = s.handle.offset();
            if current_off != s.last_offset {
                s.last_offset = current_off;
                s.note_scroll(cx);
            }
            (
                s.handle.clone(),
                s.focus_handle.clone(),
                s.root_hovered,
                s.bar_y_hovered,
                s.bar_x_hovered,
                s.drag.is_some(),
                s.is_scrolling(),
                s.content_bounds.clone(),
                s.viewport_bounds.clone(),
            )
        });

        let want_y = self.orientation.wants_y();
        let want_x = self.orientation.wants_x();

        let vp_bounds = {
            let b = handle.bounds();
            if b.size.width > px(0.) || b.size.height > px(0.) {
                b
            } else {
                viewport_bounds_cell.get()
            }
        };
        let ct_bounds = content_bounds_cell.get();
        let max_off = handle.max_offset();
        let cur_off = handle.offset();

        // Derive viewport & content metrics cleanly even on initial frame.
        let vp_h = vp_bounds.size.height.as_f32();
        let vp_w = vp_bounds.size.width.as_f32();
        let content_h = (vp_h + max_off.y.as_f32()).max(ct_bounds.size.height.as_f32());
        let content_w = (vp_w + max_off.x.as_f32()).max(ct_bounds.size.width.as_f32());
        let scroll_y = (-cur_off.y.as_f32()).max(0.);
        let scroll_x = (-cur_off.x.as_f32()).max(0.);

        let has_y = want_y && content_h - vp_h > 1.;
        let has_x = want_x && content_w - vp_w > 1.;

        let show_bars = match self.visibility {
            ScrollbarVisibility::Always => true,
            ScrollbarVisibility::Hover => {
                root_hovered
                    || self.pin.hovered
                    || self.pin.bar_hovered
                    || scrolling
                    || dragging
                    || self.pin.dragging
            }
            ScrollbarVisibility::Scroll => scrolling || dragging || self.pin.dragging,
        };

        let is_focused = self.pin.focused || focus_handle.is_focused(window);
        let focus_col = look.focus;
        let radius = self.radius.unwrap_or(px(0.));

        let st_hover = state_entity.clone();
        let st_key = state_entity.clone();
        let st_move = state_entity.clone();
        let st_up = state_entity.clone();

        let vb_cell_for_measure = viewport_bounds_cell.clone();
        let cb_cell_for_measure = content_bounds_cell.clone();
        let st_measure_vp = state_entity.clone();
        let st_measure_ct = state_entity.clone();

        let mut root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .when_some(self.width, |d, w| d.w(w))
            .when_some(self.height, |d, h| d.h(h))
            .when_some(self.max_height, |d, mh| d.max_h(mh))
            .when(radius > px(0.), |d| d.rounded(radius))
            .on_hover(move |h, _, cx| {
                st_hover.update(cx, |s, cx| {
                    if s.root_hovered != *h {
                        s.root_hovered = *h;
                        cx.notify();
                    }
                });
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                let mut changed = false;
                st_move.update(cx, |s, cx| {
                    if let Some(d) = &s.drag {
                        let cur_ptr = match d.axis {
                            DragAxis::Y => ev.position.y.as_f32(),
                            DragAxis::X => ev.position.x.as_f32(),
                        };
                        let delta = (cur_ptr - d.start_pointer) * d.px_per_track_px;
                        let max = s.handle.max_offset();
                        let mut off = s.handle.offset();
                        match d.axis {
                            DragAxis::Y => {
                                let target =
                                    (d.start_scroll + delta).clamp(0., max.y.as_f32().max(0.));
                                off.y = px(-target);
                            }
                            DragAxis::X => {
                                let target =
                                    (d.start_scroll + delta).clamp(0., max.x.as_f32().max(0.));
                                off.x = px(-target);
                            }
                        }
                        s.handle.set_offset(off);
                        s.last_offset = off;
                        changed = true;
                        cx.notify();
                    }
                });
                if changed {
                    cx.stop_propagation();
                }
            })
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                st_up.update(cx, |s, cx| {
                    if s.drag.is_some() {
                        s.drag = None;
                        cx.notify();
                    }
                });
            });

        // Viewport div with native GPUI scrolling
        let vp_el = div()
            .id((self.id.clone(), "viewport"))
            .when_some(self.accessibility_label, |d, lbl| {
                d.role(Role::Region).aria_label(lbl)
            })
            .track_focus(&focus_handle)
            .track_scroll(&handle)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .when(radius > px(0.), |d| d.rounded(radius))
            .when(self.orientation == ScrollOrientation::Vertical, |d| {
                d.overflow_y_scroll()
            })
            .when(self.orientation == ScrollOrientation::Horizontal, |d| {
                d.flex().flex_row().overflow_x_scroll()
            })
            .when(self.orientation == ScrollOrientation::Both, |d| {
                d.flex().flex_row().overflow_scroll()
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                st_key.update(cx, |s, cx| {
                    let b = s.handle.bounds();
                    let max = s.handle.max_offset();
                    let mut off = s.handle.offset();
                    let step = 40.0_f32;
                    let page_y = (b.size.height.as_f32() * 0.9).max(step);
                    let mut handled = true;
                    match ev.keystroke.key.as_str() {
                        "down" if want_y => {
                            off.y = px((off.y.as_f32() - step).max(-max.y.as_f32()));
                        }
                        "up" if want_y => {
                            off.y = px((off.y.as_f32() + step).min(0.));
                        }
                        "right" if want_x => {
                            off.x = px((off.x.as_f32() - step).max(-max.x.as_f32()));
                        }
                        "left" if want_x => {
                            off.x = px((off.x.as_f32() + step).min(0.));
                        }
                        "pagedown" | "space" if want_y => {
                            off.y = px((off.y.as_f32() - page_y).max(-max.y.as_f32()));
                        }
                        "pageup" if want_y => {
                            off.y = px((off.y.as_f32() + page_y).min(0.));
                        }
                        "home" => {
                            if want_y {
                                off.y = px(0.);
                            }
                            if want_x {
                                off.x = px(0.);
                            }
                        }
                        "end" => {
                            if want_y {
                                off.y = -max.y;
                            }
                            if want_x {
                                off.x = -max.x;
                            }
                        }
                        _ => handled = false,
                    }
                    if handled {
                        cx.stop_propagation();
                        s.handle.set_offset(off);
                        s.last_offset = off;
                        s.note_scroll(cx);
                        cx.notify();
                    }
                });
            })
            .child(
                div()
                    .relative()
                    .when(self.orientation == ScrollOrientation::Vertical, |d| {
                        d.w_full()
                    })
                    .when(self.orientation != ScrollOrientation::Vertical, |d| {
                        d.flex().flex_row().flex_none()
                    })
                    .children(self.children)
                    .child(
                        div().absolute().inset_0().child(
                            canvas(
                                move |bounds, _, cx| {
                                    let prev = cb_cell_for_measure.replace(bounds);
                                    if (prev.size.width - bounds.size.width).abs() > px(0.5)
                                        || (prev.size.height - bounds.size.height).abs() > px(0.5)
                                    {
                                        let st = st_measure_ct.clone();
                                        cx.defer(move |cx| {
                                            st.update(cx, |_, cx| cx.notify());
                                        });
                                    }
                                },
                                |_, (), _, _| {},
                            )
                            .size_full(),
                        ),
                    ),
            );

        root = root.child(vp_el).child(
            div().absolute().inset_0().child(
                canvas(
                    move |bounds, _, cx| {
                        let prev = vb_cell_for_measure.replace(bounds);
                        if (prev.size.width - bounds.size.width).abs() > px(0.5)
                            || (prev.size.height - bounds.size.height).abs() > px(0.5)
                        {
                            let st = st_measure_vp.clone();
                            cx.defer(move |cx| {
                                st.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    move |bounds, (), window, _| {
                        if is_focused {
                            // CSS: outline: 2px solid; outline-offset: -2px (inside the box)
                            let inner = bounds.dilate(px(-2.));
                            paint::paint_focus_ring(
                                inner.dilate(px(-2.)),
                                radius,
                                focus_col,
                                Scale {
                                    center: bounds.center(),
                                    factor: 1.,
                                },
                                window,
                            );
                        }
                    },
                )
                .size_full(),
            ),
        );

        // Soft edge fades when `fade` is enabled and content overflows
        if self.fade {
            let cap = FADE_CAP.as_f32();
            if has_y {
                let top_h = scroll_y.min(cap);
                let bot_h = (content_h - vp_h - scroll_y).max(0.).min(cap);
                let bg_solid = fade_bg;
                let bg_clear = Hsla { a: 0., ..fade_bg };
                if top_h > 0.5 {
                    root = root.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(top_h))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        window.paint_quad(quad(
                                            bounds,
                                            Corners::default(),
                                            linear_gradient(
                                                180.,
                                                linear_color_stop(bg_solid, 0.),
                                                linear_color_stop(bg_clear, 1.),
                                            ),
                                            gpui_kit::Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            gpui_kit::BorderStyle::Solid,
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                    );
                }
                if bot_h > 0.5 {
                    root = root.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(bot_h))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        window.paint_quad(quad(
                                            bounds,
                                            Corners::default(),
                                            linear_gradient(
                                                180.,
                                                linear_color_stop(bg_clear, 0.),
                                                linear_color_stop(bg_solid, 1.),
                                            ),
                                            gpui_kit::Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            gpui_kit::BorderStyle::Solid,
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                    );
                }
            } else if has_x {
                let left_w = scroll_x.min(cap);
                let right_w = (content_w - vp_w - scroll_x).max(0.).min(cap);
                let bg_solid = fade_bg;
                let bg_clear = Hsla { a: 0., ..fade_bg };
                if left_w > 0.5 {
                    root = root.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(px(left_w))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        window.paint_quad(quad(
                                            bounds,
                                            Corners::default(),
                                            linear_gradient(
                                                90.,
                                                linear_color_stop(bg_solid, 0.),
                                                linear_color_stop(bg_clear, 1.),
                                            ),
                                            gpui_kit::Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            gpui_kit::BorderStyle::Solid,
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                    );
                }
                if right_w > 0.5 {
                    root = root.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .w(px(right_w))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        window.paint_quad(quad(
                                            bounds,
                                            Corners::default(),
                                            linear_gradient(
                                                90.,
                                                linear_color_stop(bg_clear, 0.),
                                                linear_color_stop(bg_solid, 1.),
                                            ),
                                            gpui_kit::Edges::all(px(0.)),
                                            Hsla::transparent_black(),
                                            gpui_kit::BorderStyle::Solid,
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                    );
                }
            }
        }

        // Overlay vertical scrollbar
        if has_y && show_bars {
            let bottom_inset = if has_x { BAR_THICKNESS } else { THUMB_INSET };
            let track_h = (vp_h - THUMB_INSET.as_f32() - bottom_inset.as_f32()).max(1.);
            if let Some((thumb_len, thumb_top)) = thumb_geometry(vp_h, content_h, scroll_y, track_h)
            {
                let bar_active = dragging || self.pin.dragging;
                let bar_hover = bar_y_hovered || self.pin.bar_hovered;
                let thumb_w = if bar_active || bar_hover {
                    THUMB_SIZE_HOVER
                } else {
                    THUMB_SIZE
                };
                let thumb_col = if bar_active {
                    look.thumb_active
                } else if bar_hover {
                    look.thumb_hover
                } else {
                    look.thumb
                };
                let st_bh = state_entity.clone();
                let st_track = state_entity.clone();
                let st_grab = state_entity.clone();
                let track_top_y = vp_bounds.top().as_f32() + THUMB_INSET.as_f32();
                let room_y = (content_h - vp_h).max(1.);
                let per_y = room_y / (track_h - thumb_len).max(1.);

                root = root.child(
                    div()
                        .id((self.id.clone(), "bar-y"))
                        .absolute()
                        .top(THUMB_INSET)
                        .bottom(bottom_inset)
                        .right_0()
                        .w(BAR_THICKNESS)
                        .on_hover(move |h, _, cx| {
                            st_bh.update(cx, |s, cx| {
                                if s.bar_y_hovered != *h {
                                    s.bar_y_hovered = *h;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let local_y = ev.position.y.as_f32() - track_top_y;
                            let step = vp_h * 0.9 * if local_y < thumb_top { -1. } else { 1. };
                            st_track.update(cx, |s, cx| {
                                let max = s.handle.max_offset();
                                let mut off = s.handle.offset();
                                off.y = px((off.y.as_f32() - step).clamp(-max.y.as_f32(), 0.));
                                s.handle.set_offset(off);
                                s.last_offset = off;
                                s.note_scroll(cx);
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .id((self.id.clone(), "thumb-y"))
                                .absolute()
                                .top(px(thumb_top))
                                .right(THUMB_INSET)
                                .w(thumb_w)
                                .h(px(thumb_len))
                                .rounded_full()
                                .bg(thumb_col)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    move |ev: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        st_grab.update(cx, |s, cx| {
                                            s.drag = Some(DragSession {
                                                axis: DragAxis::Y,
                                                start_pointer: ev.position.y.as_f32(),
                                                start_scroll: (-s.handle.offset().y.as_f32())
                                                    .max(0.),
                                                px_per_track_px: per_y,
                                            });
                                            cx.notify();
                                        });
                                    },
                                ),
                        ),
                );
            }
        }

        // Overlay horizontal scrollbar
        if has_x && show_bars {
            let right_inset = if has_y { BAR_THICKNESS } else { THUMB_INSET };
            let track_w = (vp_w - THUMB_INSET.as_f32() - right_inset.as_f32()).max(1.);
            if let Some((thumb_len, thumb_left)) =
                thumb_geometry(vp_w, content_w, scroll_x, track_w)
            {
                let bar_active = dragging || self.pin.dragging;
                let bar_hover = bar_x_hovered || self.pin.bar_hovered;
                let thumb_h = if bar_active || bar_hover {
                    THUMB_SIZE_HOVER
                } else {
                    THUMB_SIZE
                };
                let thumb_col = if bar_active {
                    look.thumb_active
                } else if bar_hover {
                    look.thumb_hover
                } else {
                    look.thumb
                };
                let st_bh = state_entity.clone();
                let st_track = state_entity.clone();
                let st_grab = state_entity.clone();
                let track_left_x = vp_bounds.left().as_f32() + THUMB_INSET.as_f32();
                let room_x = (content_w - vp_w).max(1.);
                let per_x = room_x / (track_w - thumb_len).max(1.);

                root = root.child(
                    div()
                        .id((self.id.clone(), "bar-x"))
                        .absolute()
                        .left(THUMB_INSET)
                        .right(right_inset)
                        .bottom_0()
                        .h(BAR_THICKNESS)
                        .on_hover(move |h, _, cx| {
                            st_bh.update(cx, |s, cx| {
                                if s.bar_x_hovered != *h {
                                    s.bar_x_hovered = *h;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let local_x = ev.position.x.as_f32() - track_left_x;
                            let step = vp_w * 0.9 * if local_x < thumb_left { -1. } else { 1. };
                            st_track.update(cx, |s, cx| {
                                let max = s.handle.max_offset();
                                let mut off = s.handle.offset();
                                off.x = px((off.x.as_f32() - step).clamp(-max.x.as_f32(), 0.));
                                s.handle.set_offset(off);
                                s.last_offset = off;
                                s.note_scroll(cx);
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .id((self.id.clone(), "thumb-x"))
                                .absolute()
                                .left(px(thumb_left))
                                .bottom(THUMB_INSET)
                                .h(thumb_h)
                                .w(px(thumb_len))
                                .rounded_full()
                                .bg(thumb_col)
                                .on_mouse_down(
                                    MouseButton::Left,
                                    move |ev: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        st_grab.update(cx, |s, cx| {
                                            s.drag = Some(DragSession {
                                                axis: DragAxis::X,
                                                start_pointer: ev.position.x.as_f32(),
                                                start_scroll: (-s.handle.offset().x.as_f32())
                                                    .max(0.),
                                                px_per_track_px: per_x,
                                            });
                                            cx.notify();
                                        });
                                    },
                                ),
                        ),
                );
            }
        }

        root
    }
}

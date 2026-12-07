//! riff-uiux `Breadcrumb`: hierarchical trail with quiet chevron or slash
//! separators, current page last in ink, middle items folded into an ellipsis
//! menu past `max_items` or on narrow widths, and long names truncated with
//! full text on hover.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, anchored, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px, size, svg,
};

use crate::button::ButtonIcon;
use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::{self, Scale};
use crate::theme::RiffTheme;
use crate::tooltip::Tooltip;
use style::{
    FONT_SIZE, ICON_SIZE, ITEM_GAP, LABEL_MAX_WIDTH, LINE_HEIGHT, Look, MENU_DEPTH_INDENT,
    MENU_GAP, MENU_ICON_SIZE, MENU_ITEM_GAP, MENU_ITEM_MIN_HEIGHT, MENU_ITEM_PAD_X, MENU_MAX_WIDTH,
    MENU_MIN_WIDTH, MENU_OFFSET, MENU_PADDING, MORE_HEIGHT, MORE_ICON_SIZE, MORE_WIDTH,
    SEP_MIN_WIDTH, SEP_PAD_X,
};

/// Callback invoked when a breadcrumb item is clicked or activated via keyboard.
pub type BreadcrumbClickHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// What sits between crumbs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum BreadcrumbSeparator {
    #[default]
    Chevron,
    Slash,
    Custom(SharedString),
}

/// One crumb in a [`Breadcrumb`] trail.
#[derive(Clone)]
pub struct BreadcrumbItem {
    pub label: SharedString,
    pub href: Option<SharedString>,
    pub icon: Option<ButtonIcon>,
    pub on_click: Option<BreadcrumbClickHandler>,
}

impl BreadcrumbItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            href: None,
            icon: None,
            on_click: None,
        }
    }

    /// Marks the crumb as a link target.
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        let h = href.into();
        self.href = (!h.is_empty()).then_some(h);
        self
    }

    /// Prepends a 14px icon before the label.
    pub fn icon(mut self, icon: impl Into<ButtonIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Click handler (makes the crumb interactive even without `href`).
    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    fn is_interactive(&self) -> bool {
        self.href.is_some() || self.on_click.is_some()
    }
}

/// Computes how many middle items fold into the `…` button given total item
/// count `n`, `max_items`, and extra width-induced folding.
pub(crate) fn folded_count(n: usize, max_items: usize, extra: usize) -> usize {
    let cap = max_items.max(2);
    let by_count = n.saturating_sub(cap);
    let max_fold = n.saturating_sub(2);
    by_count.saturating_add(extra).min(max_fold)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BreadcrumbPin {
    pub hover_crumb: Option<usize>,
    pub hover_all_links: bool,
    pub focus_crumb: Option<usize>,
    pub more_hover: bool,
    pub more_focus: bool,
    pub menu_open: bool,
    pub menu_active: Option<usize>,
}

struct BreadcrumbState {
    menu_open: bool,
    active_menu_index: usize,
    hovered_crumb: Option<usize>,
    more_hovered: bool,
    more_focus: FocusHandle,
    menu_focus: FocusHandle,
    more_bounds: Rc<Cell<Bounds<Pixels>>>,
    extra_fold: usize,
    last_sig: String,
}

impl BreadcrumbState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            menu_open: false,
            active_menu_index: 0,
            hovered_crumb: None,
            more_hovered: false,
            more_focus: cx.focus_handle(),
            menu_focus: cx.focus_handle(),
            more_bounds: Rc::new(Cell::new(Bounds::default())),
            extra_fold: 0,
            last_sig: String::new(),
        }
    }
}

/// Hierarchical navigation breadcrumb matching riff-uiux's `Breadcrumb`.
#[derive(IntoElement)]
pub struct Breadcrumb {
    id: ElementId,
    items: Vec<BreadcrumbItem>,
    separator: BreadcrumbSeparator,
    max_items: usize,
    accessibility_label: SharedString,
    width: Option<Pixels>,
    inline_menu: bool,
    pin: BreadcrumbPin,
}

impl Breadcrumb {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        Self {
            id: id.into(),
            items: items.into_iter().collect(),
            separator: BreadcrumbSeparator::Chevron,
            max_items: 4,
            accessibility_label: "Breadcrumb".into(),
            width: None,
            inline_menu: false,
            pin: BreadcrumbPin::default(),
        }
    }

    pub fn separator(mut self, separator: BreadcrumbSeparator) -> Self {
        self.separator = separator;
        self
    }

    pub fn max_items(mut self, max_items: usize) -> Self {
        self.max_items = max_items;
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

    /// Renders an open folded menu in normal flow below the trail (useful for
    /// static gallery stages).
    pub fn inline_menu(mut self, inline: bool) -> Self {
        self.inline_menu = inline;
        self
    }

    /// Pins visual states for story comparison.
    pub fn pin(mut self, pin: BreadcrumbPin) -> Self {
        self.pin = pin;
        self
    }
}

fn paint_chevron(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.;
    let sy = bounds.size.height / 24.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut b = PathBuilder::stroke(sx * 1.5);
    b.move_to(p(9., 6.));
    b.curve_to(p(15., 12.), p(15., 10.42));
    b.curve_to(p(9., 18.), p(15., 13.58));
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn paint_more_dots(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.;
    let sy = bounds.size.height / 24.;
    let r = sx * 1.15;
    for x in [6.0_f32, 12.0, 18.0] {
        paint::paint_circle(
            point(bounds.left() + sx * x, bounds.top() + sy * 12.),
            r,
            color,
            window,
        );
    }
}

fn paint_nest_icon(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.;
    let sy = bounds.size.height / 24.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);

    let mut stem = PathBuilder::stroke(sx * 1.5);
    stem.move_to(p(4., 4.));
    stem.line_to(p(4., 9.5));
    stem.curve_to(p(10., 15.), p(4., 15.));
    stem.line_to(p(19., 15.));
    if let Ok(path) = stem.build() {
        window.paint_path(path, color);
    }

    let mut head = PathBuilder::stroke(sx * 1.5);
    head.move_to(p(15., 10.));
    head.curve_to(p(20., 15.), p(20., 13.68));
    head.curve_to(p(15., 20.), p(20., 16.32));
    if let Ok(path) = head.build() {
        window.paint_path(path, color);
    }
}

fn estimate_label_width(
    text: &SharedString,
    weight: FontWeight,
    font_family: &SharedString,
    window: &mut Window,
) -> Pixels {
    let mut f = gpui_kit::font(font_family.clone());
    f.weight = weight;
    let run = gpui_kit::TextRun {
        len: text.len(),
        font: f,
        color: Hsla::black(),
        ..Default::default()
    };
    window
        .text_system()
        .shape_line(text.clone(), FONT_SIZE, &[run], None)
        .width
}

impl RenderOnce for Breadcrumb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.items.len();
        if n == 0 {
            return div().into_any_element();
        }

        let theme = RiffTheme::global(cx).clone();
        let look = Look::from_theme(&theme);
        let state_entity: Entity<BreadcrumbState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| BreadcrumbState::new(cx));

        let sig = {
            let mut s = String::new();
            for item in &self.items {
                s.push_str(item.label.as_ref());
                s.push('\0');
            }
            s.push_str(&format!("|{}", self.max_items));
            s
        };

        let (
            mut menu_open,
            active_menu_idx,
            hovered_crumb,
            more_hovered,
            more_focus,
            menu_focus,
            more_bounds,
            extra_fold,
        ) = state_entity.update(cx, |s, _| {
            if s.last_sig != sig {
                s.last_sig = sig.clone();
                s.extra_fold = 0;
            }
            (
                s.menu_open,
                s.active_menu_index,
                s.hovered_crumb,
                s.more_hovered,
                s.more_focus.clone(),
                s.menu_focus.clone(),
                s.more_bounds.clone(),
                s.extra_fold,
            )
        });

        if self.pin.menu_open {
            menu_open = true;
        }
        let active_menu_idx = self.pin.menu_active.unwrap_or(active_menu_idx);

        // If an explicit container width is set, compute width-based folding deterministically
        // right on the first frame so stories match Chrome's layout effect without waiting a tick.
        let mut hidden = folded_count(n, self.max_items, extra_fold);
        if let Some(container_w) = self.width {
            let sep_w = match &self.separator {
                BreadcrumbSeparator::Chevron => px(20.),
                BreadcrumbSeparator::Slash => px(20.),
                BreadcrumbSeparator::Custom(t) => {
                    (estimate_label_width(t, FontWeight::NORMAL, &theme.font_family, window)
                        + SEP_PAD_X * 2.)
                        .max(SEP_MIN_WIDTH)
                }
            };
            while hidden < n.saturating_sub(2) {
                let mut total = px(0.);
                for (i, item) in self.items.iter().enumerate() {
                    if i > 0 && i <= hidden {
                        if i == 1 {
                            total += sep_w + MORE_WIDTH;
                        }
                        continue;
                    }
                    if i > 0 {
                        total += sep_w;
                    }
                    let last = i == n - 1;
                    let w = estimate_label_width(
                        &item.label,
                        if last {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        },
                        &theme.font_family,
                        window,
                    )
                    .min(LABEL_MAX_WIDTH);
                    let icon_w = if item.icon.is_some() {
                        ICON_SIZE + ITEM_GAP
                    } else {
                        px(0.)
                    };
                    total += w + icon_w;
                }
                if total > container_w + px(1.) {
                    hidden += 1;
                } else {
                    break;
                }
            }
        }

        let folded: Vec<BreadcrumbItem> = if hidden > 0 {
            self.items[1..1 + hidden].to_vec()
        } else {
            Vec::new()
        };

        let make_sep = |key: String| {
            let col = look.faint;
            let content: AnyElement = match &self.separator {
                BreadcrumbSeparator::Chevron => div()
                    .size(ICON_SIZE)
                    .flex_none()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| paint_chevron(bounds, col, window),
                        )
                        .size_full(),
                    )
                    .into_any_element(),
                BreadcrumbSeparator::Slash => div()
                    .text_size(FONT_SIZE)
                    .line_height(LINE_HEIGHT)
                    .text_color(col)
                    .child("/")
                    .into_any_element(),
                BreadcrumbSeparator::Custom(s) => div()
                    .text_size(FONT_SIZE)
                    .line_height(LINE_HEIGHT)
                    .text_color(col)
                    .child(s.clone())
                    .into_any_element(),
            };
            div()
                .id(SharedString::from(format!("{}-{key}", self.id)))
                .flex_none()
                .min_w(SEP_MIN_WIDTH)
                .px(SEP_PAD_X)
                .flex()
                .items_center()
                .justify_center()
                .child(content)
                .into_any_element()
        };

        let mut nodes: Vec<AnyElement> = Vec::new();
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 && i <= hidden {
                if i == 1 {
                    nodes.push(make_sep("s-more".to_owned()));
                    let more_active = menu_open || more_hovered || self.pin.more_hover;
                    let more_focused = self.pin.more_focus || more_focus.is_focused(window);
                    let more_color = if more_active { look.ink } else { look.muted };
                    let more_bg = if more_active {
                        look.wash
                    } else {
                        Hsla::transparent_black()
                    };
                    let st_hover = state_entity.clone();
                    let st_click = state_entity.clone();
                    let st_key = state_entity.clone();
                    let menu_focus_for_open = menu_focus.clone();
                    let menu_focus_for_key = menu_focus.clone();
                    let mb_ref = more_bounds.clone();
                    let more_r = look.radius;
                    let more_focus_col = look.focus;
                    let aria_more = if folded.len() == 1 {
                        SharedString::from("Show 1 more crumb")
                    } else {
                        SharedString::from(format!("Show {} more crumbs", folded.len()))
                    };

                    let more_btn = div()
                        .id((self.id.clone(), "more"))
                        .role(Role::Button)
                        .aria_label(aria_more)
                        .aria_expanded(menu_open)
                        .track_focus(&more_focus)
                        .relative()
                        .flex_none()
                        .w(MORE_WIDTH)
                        .h(MORE_HEIGHT)
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(more_r)
                        .bg(more_bg)
                        .cursor_pointer()
                        .on_hover(move |hovered, _, cx| {
                            st_hover.update(cx, |s, cx| {
                                if s.more_hovered != *hovered {
                                    s.more_hovered = *hovered;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let opened = st_click.update(cx, |s, cx| {
                                s.menu_open = !s.menu_open;
                                s.active_menu_index = 0;
                                cx.notify();
                                s.menu_open
                            });
                            if opened {
                                menu_focus_for_open.focus(window, cx);
                            }
                        })
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            match ev.keystroke.key.as_str() {
                                "enter" | "space" | "down" => {
                                    cx.stop_propagation();
                                    st_key.update(cx, |s, cx| {
                                        s.menu_open = true;
                                        s.active_menu_index = 0;
                                        cx.notify();
                                    });
                                    menu_focus_for_key.focus(window, cx);
                                }
                                _ => {}
                            }
                        })
                        .child(
                            div().size(MORE_ICON_SIZE).flex_none().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        paint_more_dots(bounds, more_color, window);
                                    },
                                )
                                .size_full(),
                            ),
                        )
                        .child(
                            div().absolute().inset_0().child(
                                canvas(
                                    move |bounds, _, _| {
                                        mb_ref.set(bounds);
                                    },
                                    move |bounds, (), window, _| {
                                        if more_focused {
                                            paint::paint_focus_ring(
                                                bounds,
                                                more_r,
                                                more_focus_col,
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
                    nodes.push(more_btn.into_any_element());
                }
                continue;
            }

            if i > 0 {
                nodes.push(make_sep(format!("s-{i}")));
            }

            let is_last = i == n - 1;
            let interactive = !is_last && item.is_interactive();
            let is_hovered = interactive
                && (hovered_crumb == Some(i)
                    || self.pin.hover_all_links
                    || self.pin.hover_crumb == Some(i));
            let is_focused = interactive && self.pin.focus_crumb == Some(i);
            let color = if is_last || is_hovered {
                look.ink
            } else {
                look.muted
            };
            let weight = if is_last {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            };
            let natural_w = estimate_label_width(&item.label, weight, &theme.font_family, window);
            let is_truncated = !is_last && natural_w > LABEL_MAX_WIDTH + px(1.);

            let label_div = div()
                .min_w_0()
                .when(!is_last, |d| d.max_w(LABEL_MAX_WIDTH))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_size(FONT_SIZE)
                .line_height(LINE_HEIGHT)
                .font_weight(weight)
                .text_color(color)
                .child(item.label.clone());

            let st_hover = state_entity.clone();
            let on_click = item.on_click.clone();
            let crumb_r = look.radius;
            let focus_col = look.focus;
            let crumb_el = div()
                .id(SharedString::from(format!("{}-crumb-{i}", self.id)))
                .relative()
                .flex()
                .items_center()
                .gap(ITEM_GAP)
                .min_w_0()
                .max_w_full()
                .rounded(crumb_r)
                .when(is_last, |d| d.flex_shrink(1.))
                .when(!is_last, |d| d.flex_none())
                .when(interactive, |d| {
                    d.cursor_pointer()
                        .on_hover(move |hovered, _, cx| {
                            st_hover.update(cx, |s, cx| {
                                let next = if *hovered {
                                    Some(i)
                                } else if s.hovered_crumb == Some(i) {
                                    None
                                } else {
                                    s.hovered_crumb
                                };
                                if s.hovered_crumb != next {
                                    s.hovered_crumb = next;
                                    cx.notify();
                                }
                            });
                        })
                        .on_click(move |_, window, cx| {
                            if let Some(cb) = &on_click {
                                cb(window, cx);
                            }
                        })
                })
                .when_some(item.icon.clone(), |d, icon| {
                    d.child(
                        svg()
                            .path(icon.0)
                            .size(ICON_SIZE)
                            .text_color(color)
                            .flex_none(),
                    )
                })
                .child(label_div)
                .when(is_focused, |d| {
                    d.child(
                        div().absolute().inset_0().child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    paint::paint_focus_ring(
                                        bounds,
                                        crumb_r,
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
                });

            let wrapped: AnyElement = if is_truncated {
                Tooltip::new(SharedString::from(format!("{}-tip-{i}", self.id)))
                    .content(item.label.clone())
                    .child(crumb_el)
                    .into_any_element()
            } else {
                crumb_el.into_any_element()
            };

            nodes.push(wrapped);
        }

        // Build the folded menu panel when open and there are folded items.
        let menu_panel: Option<AnyElement> = if menu_open && !folded.is_empty() {
            let folded_len = folded.len();
            let st_key = state_entity.clone();
            let more_focus_esc = more_focus.clone();
            let folded_for_key = folded.clone();
            let menu_r = look.menu_radius;
            let menu_item_r = look.menu_item_radius;
            let menu_bg = look.surface;
            let menu_shadow = look.shadow.clone();

            let rows: Vec<AnyElement> = folded
                .iter()
                .enumerate()
                .map(|(idx, item)| {
                    let depth = idx.min(3) as f32;
                    let pad_left = MENU_ITEM_PAD_X + MENU_DEPTH_INDENT * depth;
                    let interactive = item.is_interactive();
                    let active = idx == active_menu_idx && interactive;
                    let row_bg = if active {
                        look.glow
                    } else {
                        Hsla::transparent_black()
                    };
                    let row_fg = if active { look.ink } else { look.text };
                    let icon_col = look.icon;
                    let st_h = state_entity.clone();
                    let st_c = state_entity.clone();
                    let mf_c = more_focus.clone();
                    let cb = item.on_click.clone();
                    let has_href = item.href.is_some();

                    let icon_slot: AnyElement = match &item.icon {
                        Some(icon) => svg()
                            .path(icon.0.clone())
                            .size(MENU_ICON_SIZE)
                            .text_color(icon_col)
                            .flex_none()
                            .into_any_element(),
                        None => div()
                            .size(MENU_ICON_SIZE)
                            .flex_none()
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        paint_nest_icon(bounds, icon_col, window);
                                    },
                                )
                                .size_full(),
                            )
                            .into_any_element(),
                    };

                    div()
                        .id(SharedString::from(format!("{}-mi-{idx}", self.id)))
                        .role(Role::MenuItem)
                        .flex()
                        .items_center()
                        .gap(MENU_ITEM_GAP)
                        .min_w_0()
                        .min_h(MENU_ITEM_MIN_HEIGHT)
                        .pl(pad_left)
                        .pr(MENU_ITEM_PAD_X)
                        .rounded(menu_item_r)
                        .bg(row_bg)
                        .text_color(row_fg)
                        .when(interactive, |d| {
                            d.cursor_pointer()
                                .on_hover(move |hovered, _, cx| {
                                    if *hovered {
                                        st_h.update(cx, |s, cx| {
                                            if s.active_menu_index != idx {
                                                s.active_menu_index = idx;
                                                cx.notify();
                                            }
                                        });
                                    }
                                })
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    if let Some(cb) = &cb {
                                        cb(window, cx);
                                    }
                                    st_c.update(cx, |s, cx| {
                                        s.menu_open = false;
                                        cx.notify();
                                    });
                                    if !has_href {
                                        mf_c.focus(window, cx);
                                    }
                                })
                        })
                        .child(icon_slot)
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_size(FONT_SIZE)
                                .line_height(LINE_HEIGHT)
                                .child(item.label.clone()),
                        )
                        .into_any_element()
                })
                .collect();

            let panel = div()
                .id((self.id.clone(), "menu"))
                .role(Role::Menu)
                .aria_label("More crumbs")
                .track_focus(&menu_focus)
                .min_w(MENU_MIN_WIDTH)
                .max_w(MENU_MAX_WIDTH)
                .p(MENU_PADDING)
                .flex()
                .flex_col()
                .gap(MENU_GAP)
                .rounded(menu_r)
                .bg(menu_bg)
                .shadow(menu_shadow)
                .font_family(theme.font_family.clone())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_key_down(
                    move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                        "down" => {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.active_menu_index = (s.active_menu_index + 1) % folded_len;
                                cx.notify();
                            });
                        }
                        "up" => {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.active_menu_index =
                                    (s.active_menu_index + folded_len - 1) % folded_len;
                                cx.notify();
                            });
                        }
                        "home" => {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.active_menu_index = 0;
                                cx.notify();
                            });
                        }
                        "end" => {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.active_menu_index = folded_len.saturating_sub(1);
                                cx.notify();
                            });
                        }
                        "escape" => {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.menu_open = false;
                                cx.notify();
                            });
                            more_focus_esc.focus(window, cx);
                        }
                        "tab" => {
                            st_key.update(cx, |s, cx| {
                                s.menu_open = false;
                                cx.notify();
                            });
                        }
                        "enter" | "space" => {
                            cx.stop_propagation();
                            let idx = st_key.read(cx).active_menu_index;
                            if let Some(item) = folded_for_key.get(idx) {
                                if let Some(cb) = &item.on_click {
                                    cb(window, cx);
                                }
                                let refocus = item.href.is_none();
                                st_key.update(cx, |s, cx| {
                                    s.menu_open = false;
                                    cx.notify();
                                });
                                if refocus {
                                    more_focus_esc.focus(window, cx);
                                }
                            }
                        }
                        _ => {}
                    },
                )
                .children(rows);

            Some(panel.into_any_element())
        } else {
            None
        };

        let st_outside = state_entity.clone();
        let mb_for_place = more_bounds.clone();

        let trail = div()
            .id(self.id.clone())
            .role(Role::Navigation)
            .aria_label(self.accessibility_label)
            .min_w_0()
            .when_some(self.width, |d, w| d.w(w))
            .font_family(theme.font_family)
            .text_size(FONT_SIZE)
            .line_height(LINE_HEIGHT)
            .text_color(look.muted)
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .children(nodes),
            )
            .when_some(menu_panel, |d, panel| {
                if self.inline_menu {
                    d.child(div().mt(MENU_OFFSET).ml(px(54.)).child(panel))
                } else {
                    let trigger = mb_for_place.get();
                    let viewport = Bounds::new(Point::default(), window.viewport_size());
                    let est_h = px((folded.len() as f32) * 35. + 10.);
                    let placed = overlay::place_side_with(
                        trigger,
                        size(MENU_MIN_WIDTH, est_h),
                        viewport,
                        OverlaySide::Bottom,
                        OverlayAlign::Start,
                        MENU_OFFSET,
                        px(8.),
                        false,
                        PlaceOptions::default(),
                    );
                    let pos = point((placed.origin.x - px(4.)).max(px(8.)), placed.origin.y);
                    let mb_out = mb_for_place.clone();
                    d.child(deferred(
                        anchored().position(pos).child(
                            div()
                                .id((self.id.clone(), "menu-wrap"))
                                .on_mouse_down_out(move |ev: &MouseDownEvent, _, cx| {
                                    if mb_out.get().contains(&ev.position) {
                                        return;
                                    }
                                    st_outside.update(cx, |s, cx| {
                                        s.menu_open = false;
                                        cx.notify();
                                    });
                                })
                                .child(panel),
                        ),
                    ))
                }
            });

        trail.into_any_element()
    }
}

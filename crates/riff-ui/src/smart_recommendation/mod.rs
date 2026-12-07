//! riff-uiux `SmartRecommendation`: suggestion card with a confidence signal,
//! selectable alternatives menu, and one-click accept with undo.

mod style;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, deferred, div, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px,
};

use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH};

const SIGNAL_TEXT: [&str; 4] = ["No signal", "Weak signal", "Good signal", "Strong signal"];

/// One option offered by [`SmartRecommendation`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recommendation {
    pub id: SharedString,
    pub label: SharedString,
    pub reason: SharedString,
    /// Confidence level clamped to `0..=3`.
    pub signal: u8,
}

impl Recommendation {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        reason: impl Into<SharedString>,
        signal: u8,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            reason: reason.into(),
            signal: signal.min(3),
        }
    }
}

pub type RecommendationHandler = Rc<dyn Fn(&Recommendation, &mut Window, &mut App) + 'static>;

#[derive(Clone, PartialEq, Eq)]
enum HoverTarget {
    Head,
    Alt,
    Primary,
    Undo,
    Option(usize),
}

struct RecState {
    chosen: usize,
    accepted: Option<usize>,
    open: bool,
    menu: bool,
    hovered: Option<HoverTarget>,
}

/// Lowercases the leading letter only when followed by a lowercase letter
/// (`"Incremental sync"` -> `"incremental sync"`, `"AWS backup"` -> `"AWS backup"`).
pub(crate) fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let Some(second) = chars.next() else {
        return s.to_owned();
    };
    if first.is_uppercase() && second.is_lowercase() {
        let mut out = String::with_capacity(s.len());
        for c in first.to_lowercase() {
            out.push(c);
        }
        out.push(second);
        out.push_str(chars.as_str());
        out
    } else {
        s.to_owned()
    }
}

/// Suggestion card with a confidence signal, alternatives menu, and accept/undo.
#[derive(IntoElement)]
pub struct SmartRecommendation {
    id: ElementId,
    title: SharedString,
    options: Vec<Recommendation>,
    default_open: bool,
    on_accept: Option<RecommendationHandler>,
    on_undo: Option<RecommendationHandler>,
}

impl SmartRecommendation {
    pub fn new(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = Recommendation>,
    ) -> Self {
        Self {
            id: id.into(),
            title: "Smart recommendation".into(),
            options: options.into_iter().collect(),
            default_open: true,
            on_accept: None,
            on_undo: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_accept(
        mut self,
        handler: impl Fn(&Recommendation, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_accept = Some(Rc::new(handler));
        self
    }

    pub fn on_undo(
        mut self,
        handler: impl Fn(&Recommendation, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_undo = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SmartRecommendation {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.options.is_empty() {
            return div().into_any_element();
        }
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_open = self.default_open;

        let state: Entity<RecState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                RecState {
                    chosen: 0,
                    accepted: None,
                    open: init_open,
                    menu: false,
                    hovered: None,
                }
            });

        let snap = state.read(cx);
        let at = if snap.chosen < self.options.len() {
            snap.chosen
        } else {
            0
        };
        let done = snap.accepted == Some(at);
        let open = snap.open;
        let menu_open = snap.menu;
        let hovered = snap.hovered.clone();

        let current = self.options[at].clone();
        let is_recommended = at == 0;
        let signal = current.signal.min(3) as usize;
        let accept_text: SharedString = format!("Accept {}", lower_first(&current.label)).into();

        // Card header
        let st_hh = state.clone();
        let st_hc = state.clone();
        let head_hov = hovered == Some(HoverTarget::Head);
        let head = div()
            .id(ElementId::from((self.id.clone(), "head")))
            .role(Role::Button)
            .aria_label(self.title.clone())
            .test_support()
            .w_full()
            .h(px(40.))
            .px(px(10.))
            .rounded(look.head_radius)
            .when(head_hov, |d| d.bg(look.head_hover))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor(CursorStyle::PointingHand)
            .on_hover(move |h, _, cx| {
                st_hh.update(cx, |s, cx| {
                    s.hovered = if *h { Some(HoverTarget::Head) } else { None };
                    cx.notify();
                });
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_hc.update(cx, |s, cx| {
                    s.open = !s.open;
                    cx.notify();
                });
            })
            .child(icon_spark(look.accent_text))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .when(!is_recommended, |d| {
                d.child(
                    div()
                        .flex_none()
                        .py(px(1.))
                        .px(px(8.))
                        .rounded_full()
                        .bg(look.pill_bg)
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.pill_fg)
                        .child("Alternative"),
                )
            })
            .child(
                div()
                    .ml_auto()
                    .flex_none()
                    .child(icon_chevron(look.muted, open)),
            );

        let card = div()
            .pt(px(6.))
            .px(px(8.))
            .pb(px(8.))
            .bg(look.card)
            .border_1()
            .border_color(look.border)
            .rounded(look.card_radius)
            .shadow(look.card_shadow.clone())
            .child(head)
            .when(open, |d| {
                d.child(
                    div()
                        .px(px(10.))
                        .pb(px(8.))
                        .text_size(px(14.))
                        .line_height(px(21.))
                        .text_color(look.text)
                        .child(current.reason.clone()),
                )
            });

        // Footer left: signal bars + label
        let signal_el = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.))
            .whitespace_nowrap()
            .text_color(look.muted)
            .child(signal_bars(signal, true, &look))
            .child(SIGNAL_TEXT[signal]);

        // Footer right: actions
        let mut actions = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .max_w_full()
            .ml_auto();

        if self.options.len() > 1 && !done {
            let st_ah = state.clone();
            let st_ac = state.clone();
            let alt_hov = hovered == Some(HoverTarget::Alt);

            let mut alt_wrap = div().relative().flex_none().child(
                div()
                    .id(ElementId::from((self.id.clone(), "alt")))
                    .role(Role::Button)
                    .aria_label("Alternatives")
                    .test_support()
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(look.btn_radius)
                    .bg(if alt_hov { look.btn_hover } else { look.btn_bg })
                    .shadow(look.btn_shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .text_color(look.ink)
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_ah.update(cx, |s, cx| {
                            s.hovered = if *h { Some(HoverTarget::Alt) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_ac.update(cx, |s, cx| {
                            s.menu = !s.menu;
                            cx.notify();
                        });
                    })
                    .child("Alternatives"),
            );

            if menu_open {
                let mut menu_box = div()
                    .absolute()
                    .bottom(px(40.))
                    .right_0()
                    .w(px(260.))
                    .p(px(4.))
                    .rounded(look.menu_radius)
                    .bg(look.menu_bg)
                    .shadow(look.menu_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(2.));

                for (idx, opt) in self.options.iter().enumerate() {
                    let selected = idx == at;
                    let is_hov = hovered == Some(HoverTarget::Option(idx));
                    let st_oh = state.clone();
                    let st_oc = state.clone();
                    let opt_sig = opt.signal.min(3) as usize;

                    let row = div()
                        .id(ElementId::from((self.id.clone(), format!("opt-{idx}"))))
                        .role(Role::MenuItem)
                        .aria_label(opt.label.clone())
                        .test_support()
                        .w_full()
                        .min_h(px(34.))
                        .px(px(10.))
                        .rounded(look.option_radius)
                        .when(selected, |d| d.bg(look.option_on))
                        .when(!selected && is_hov, |d| d.bg(look.option_hover))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .text_size(px(13.))
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_oh.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(HoverTarget::Option(idx))
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_oc.update(cx, |s, cx| {
                                s.chosen = idx;
                                s.menu = false;
                                s.open = true;
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .min_w_0()
                                .child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(opt.label.clone()),
                                )
                                .when(idx == 0, |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .px(px(6.))
                                            .rounded_full()
                                            .bg(look.tag_bg)
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .line_height(px(16.))
                                            .text_color(look.accent_text)
                                            .child("Recommended"),
                                    )
                                }),
                        )
                        .child(signal_bars(opt_sig, false, &look));

                    menu_box = menu_box.child(row);
                }
                alt_wrap = alt_wrap.child(deferred(menu_box).with_priority(1));
            }

            actions = actions.child(alt_wrap);
        }

        if done {
            let st_uh = state.clone();
            let st_uc = state.clone();
            let undo_hov = hovered == Some(HoverTarget::Undo);
            let on_undo = self.on_undo.clone();
            let cur_u = current.clone();

            actions = actions
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .min_w_0()
                        .pr(px(4.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ok)
                        .child(icon_check14(look.ok))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(format!("{} accepted", current.label)),
                        ),
                )
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "undo")))
                        .role(Role::Button)
                        .aria_label("Undo")
                        .test_support()
                        .flex_none()
                        .h(px(32.))
                        .px(px(12.))
                        .rounded(look.btn_radius)
                        .bg(if undo_hov {
                            look.btn_hover
                        } else {
                            look.btn_bg
                        })
                        .shadow(look.btn_shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_uh.update(cx, |s, cx| {
                                s.hovered = if *h { Some(HoverTarget::Undo) } else { None };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_uc.update(cx, |s, cx| {
                                s.accepted = None;
                                cx.notify();
                            });
                            if let Some(cb) = &on_undo {
                                cb(&cur_u, window, cx);
                            }
                        })
                        .child("Undo"),
                );
        } else {
            let st_ph = state.clone();
            let st_pc = state.clone();
            let p_hov = hovered == Some(HoverTarget::Primary);
            let on_accept = self.on_accept.clone();
            let cur_a = current.clone();
            let p_bg = linear_gradient(
                180.,
                linear_color_stop(
                    if p_hov {
                        look.primary_hover_top
                    } else {
                        look.primary_top
                    },
                    0.,
                ),
                linear_color_stop(
                    if p_hov {
                        look.primary_hover_bot
                    } else {
                        look.primary_bot
                    },
                    1.,
                ),
            );

            actions = actions.child(
                div()
                    .id(ElementId::from((self.id.clone(), "accept")))
                    .role(Role::Button)
                    .aria_label(accept_text.clone())
                    .test_support()
                    .min_w_0()
                    .max_w_full()
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(look.btn_radius)
                    .bg(p_bg)
                    .shadow(look.primary_shadow.clone())
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .text_color(look.primary_fg)
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_ph.update(cx, |s, cx| {
                            s.hovered = if *h { Some(HoverTarget::Primary) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_pc.update(cx, |s, cx| {
                            s.accepted = Some(at);
                            s.menu = false;
                            cx.notify();
                        });
                        if let Some(cb) = &on_accept {
                            cb(&cur_a, window, cx);
                        }
                    })
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(accept_text),
                    ),
            );
        }

        let foot = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(10.))
            .gap_y(px(8.))
            .min_h(px(50.))
            .py(px(8.))
            .pl(px(16.))
            .pr(px(8.))
            .child(signal_el)
            .child(actions);

        div()
            .id(self.id)
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(card)
            .child(foot)
            .into_any_element()
    }
}

fn signal_bars(level: usize, highlight_zero_first: bool, look: &Look) -> AnyElement {
    let active_color = match level {
        1 => look.amber,
        2 => look.accent,
        3 => look.ok,
        _ => look.bar_off,
    };
    let heights = [px(6.), px(9.), px(12.)];
    let mut row = div().flex().flex_none().items_end().gap(px(2.));
    for (i, h) in heights.into_iter().enumerate() {
        let on = level > i;
        let bg = if on {
            active_color
        } else if level == 0 && highlight_zero_first && i == 0 {
            look.bar_zero
        } else {
            look.bar_off
        };
        row = row.child(div().w(px(3.)).h(h).rounded(px(1.)).bg(bg));
    }
    row.into_any_element()
}

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn icon_spark(color: Hsla) -> AnyElement {
    div()
        .w(px(16.))
        .h(px(16.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let sw = b.size.width * (1.4 / 16.0);
                    let r = b.size.width * (1.5 / 16.0);
                    let mut pb = PathBuilder::stroke(sw);
                    // M9 3.5H4A1.5 1.5 0 0 0 2.5 5v7A1.5 1.5 0 0 0 4 13.5h7a1.5 1.5 0 0 0 1.5-1.5V8
                    pb.move_to(p16(b, 9.0, 3.5));
                    pb.line_to(p16(b, 4.0, 3.5));
                    pb.arc_to(point(r, r), px(0.), false, false, p16(b, 2.5, 5.0));
                    pb.line_to(p16(b, 2.5, 12.0));
                    pb.arc_to(point(r, r), px(0.), false, false, p16(b, 4.0, 13.5));
                    pb.line_to(p16(b, 11.0, 13.5));
                    pb.arc_to(point(r, r), px(0.), false, false, p16(b, 12.5, 12.0));
                    pb.line_to(p16(b, 12.5, 8.0));
                    // M12.5 1.5v4 M10.5 3.5h4
                    pb.move_to(p16(b, 12.5, 1.5));
                    pb.line_to(p16(b, 12.5, 5.5));
                    pb.move_to(p16(b, 10.5, 3.5));
                    pb.line_to(p16(b, 14.5, 3.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_chevron(color: Hsla, open: bool) -> AnyElement {
    div()
        .w(px(16.))
        .h(px(16.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
                    if open {
                        pb.move_to(p16(b, 4.5, 6.25));
                        pb.line_to(p16(b, 8.0, 9.75));
                        pb.line_to(p16(b, 11.5, 6.25));
                    } else {
                        // rotated -90deg (pointing right): (x,y)->(8+(y-8), 8-(x-8))
                        pb.move_to(p16(b, 6.25, 11.5));
                        pb.line_to(p16(b, 9.75, 8.0));
                        pb.line_to(p16(b, 6.25, 4.5));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check14(color: Hsla) -> AnyElement {
    div()
        .w(px(14.))
        .h(px(14.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
                    pb.move_to(p16(b, 3.5, 8.5));
                    pb.line_to(p16(b, 6.5, 11.5));
                    pb.line_to(p16(b, 12.5, 4.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

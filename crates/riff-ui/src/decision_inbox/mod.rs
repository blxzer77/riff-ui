//! riff-uiux `DecisionInbox`: open decisions with two quick answers each in a
//! subtle tray with a framed card — answered items confirm briefly, then fold away.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, hex, paint_circle};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH};

const FOLD_DELAY_MS: u64 = 1100;

/// Which of a [`Decision`]'s two buttons was picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionAnswer {
    Primary,
    Secondary,
}

/// One item in [`DecisionInbox`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub id: SharedString,
    pub title: SharedString,
    pub detail: Option<SharedString>,
    pub primary: SharedString,
    pub secondary: SharedString,
    pub collapsed: bool,
}

impl Decision {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        primary: impl Into<SharedString>,
        secondary: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            primary: primary.into(),
            secondary: secondary.into(),
            collapsed: false,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

pub type DecideHandler = Rc<dyn Fn(&Decision, DecisionAnswer, &mut Window, &mut App) + 'static>;

#[derive(Clone, Debug)]
struct RowState {
    open: bool,
    answered: Option<SharedString>,
    gone: bool,
}

#[derive(Clone, PartialEq, Eq)]
enum HoverTarget {
    Folded(SharedString),
    Primary(SharedString),
    Secondary(SharedString),
}

struct InboxState {
    rows: HashMap<SharedString, RowState>,
    hovered: Option<HoverTarget>,
}

impl InboxState {
    fn new(decisions: &[Decision]) -> Self {
        let mut rows = HashMap::new();
        for d in decisions {
            rows.insert(
                d.id.clone(),
                RowState {
                    open: !d.collapsed,
                    answered: None,
                    gone: false,
                },
            );
        }
        Self {
            rows,
            hovered: None,
        }
    }

    fn decide(
        &mut self,
        decisions: &[Decision],
        decision: &Decision,
        answer: DecisionAnswer,
        immediate_fold: bool,
        cx: &mut Context<Self>,
    ) {
        let label = match answer {
            DecisionAnswer::Primary => decision.primary.clone(),
            DecisionAnswer::Secondary => decision.secondary.clone(),
        };
        let entry = self.rows.entry(decision.id.clone()).or_insert(RowState {
            open: true,
            answered: None,
            gone: false,
        });
        entry.answered = Some(label);
        cx.notify();

        let id = decision.id.clone();
        let order: Vec<SharedString> = decisions.iter().map(|d| d.id.clone()).collect();
        if immediate_fold {
            self.fold_and_advance(&id, &order, cx);
        } else {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(FOLD_DELAY_MS))
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.fold_and_advance(&id, &order, cx);
                });
            })
            .detach();
        }
    }

    fn fold_and_advance(
        &mut self,
        id: &SharedString,
        order: &[SharedString],
        cx: &mut Context<Self>,
    ) {
        if let Some(row) = self.rows.get_mut(id) {
            row.gone = true;
        }
        let next_folded = order.iter().find(|other| {
            *other != id
                && self
                    .rows
                    .get(*other)
                    .is_some_and(|r| !r.open && r.answered.is_none() && !r.gone)
        });
        if let Some(next_id) = next_folded
            && let Some(row) = self.rows.get_mut(next_id)
        {
            row.open = true;
        }
        cx.notify();
    }
}

/// Tray of open decisions with two quick answers each.
#[derive(IntoElement)]
pub struct DecisionInbox {
    id: ElementId,
    decisions: Vec<Decision>,
    on_decide: Option<DecideHandler>,
    immediate_fold: bool,
}

impl DecisionInbox {
    pub fn new(id: impl Into<ElementId>, decisions: impl IntoIterator<Item = Decision>) -> Self {
        Self {
            id: id.into(),
            decisions: decisions.into_iter().collect(),
            on_decide: None,
            immediate_fold: false,
        }
    }

    pub fn on_decide(
        mut self,
        handler: impl Fn(&Decision, DecisionAnswer, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(handler));
        self
    }

    /// Skip the 1.1s confirmation delay before folding answered rows (useful in tests).
    pub fn immediate_fold(mut self, immediate: bool) -> Self {
        self.immediate_fold = immediate;
        self
    }
}

impl RenderOnce for DecisionInbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_decisions = self.decisions.clone();

        let state: Entity<InboxState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                InboxState::new(&init_decisions)
            });

        let snap = state.read(cx);
        let rows = snap.rows.clone();
        let hovered = snap.hovered.clone();

        let open_count = self
            .decisions
            .iter()
            .filter(|d| {
                rows.get(&d.id)
                    .map(|r| r.answered.is_none())
                    .unwrap_or(true)
            })
            .count();

        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .pt(px(11.))
            .px(px(18.))
            .pb(px(10.))
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(20.))
            .text_color(if open_count > 0 { look.alert } else { look.ok })
            .child(if open_count > 0 {
                icon_alert(look.alert)
            } else {
                icon_done(look.ok)
            })
            .child(if open_count > 0 {
                let count = format_grouped(open_count as u64);
                let verb = if open_count == 1 { "needs" } else { "need" };
                format!("{count} {verb} your input")
            } else {
                "All caught up".to_owned()
            });

        let all_decisions = Rc::new(self.decisions);
        let mut card = div()
            .w_full()
            .overflow_hidden()
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .rounded(look.card_radius)
            .shadow(look.card_shadow);

        let mut visible_index = 0usize;
        for d in all_decisions.iter() {
            let rs = rows.get(&d.id).cloned().unwrap_or(RowState {
                open: !d.collapsed,
                answered: None,
                gone: false,
            });
            if rs.gone {
                continue;
            }
            let show_divider = visible_index > 0;
            visible_index += 1;

            let title_el: AnyElement = if rs.open {
                div()
                    .w_full()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(d.title.clone())
                    .into_any_element()
            } else {
                let st_h = state.clone();
                let st_c = state.clone();
                let did_h = d.id.clone();
                let did_c = d.id.clone();
                let is_hov = hovered == Some(HoverTarget::Folded(d.id.clone()));
                div()
                    .id(ElementId::from((self.id.clone(), format!("fold-{}", d.id))))
                    .role(Role::Button)
                    .aria_label(d.title.clone())
                    .test_support()
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(if is_hov { look.muted } else { look.faint })
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            s.hovered = if *h {
                                Some(HoverTarget::Folded(did_h.clone()))
                            } else {
                                None
                            };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_c.update(cx, |s, cx| {
                            if let Some(row) = s.rows.get_mut(&did_c) {
                                row.open = true;
                            }
                            cx.notify();
                        });
                    })
                    .child(d.title.clone())
                    .into_any_element()
            };

            let mut item = div()
                .w_full()
                .when(show_divider, |el| el.border_t_1().border_color(look.line))
                .pt(px(16.))
                .px(px(20.))
                .pb(if rs.open { px(14.) } else { px(16.) })
                .child(title_el);

            if rs.open {
                if let Some(detail) = &d.detail {
                    item = item.child(
                        div()
                            .mt(px(4.))
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(look.muted)
                            .child(detail.clone()),
                    );
                }

                let actions: AnyElement = if let Some(answered) = rs.answered {
                    div()
                        .mt(px(12.))
                        .min_h(px(30.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(look.ok)
                        .child(icon_done(look.ok))
                        .child(answered)
                        .into_any_element()
                } else {
                    let is_p_hov = hovered == Some(HoverTarget::Primary(d.id.clone()));
                    let is_s_hov = hovered == Some(HoverTarget::Secondary(d.id.clone()));
                    let p_bg = linear_gradient(
                        180.,
                        linear_color_stop(
                            if is_p_hov {
                                look.primary_hover_top
                            } else {
                                look.primary_top
                            },
                            0.,
                        ),
                        linear_color_stop(
                            if is_p_hov {
                                look.primary_hover_bot
                            } else {
                                look.primary_bot
                            },
                            1.,
                        ),
                    );

                    let st_ph = state.clone();
                    let st_pc = state.clone();
                    let st_sh = state.clone();
                    let st_sc = state.clone();
                    let did_ph = d.id.clone();
                    let did_sh = d.id.clone();
                    let d_p = d.clone();
                    let d_s = d.clone();
                    let all_p = all_decisions.clone();
                    let all_s = all_decisions.clone();
                    let cb_p = self.on_decide.clone();
                    let cb_s = self.on_decide.clone();
                    let imm = self.immediate_fold;

                    let primary_btn = div()
                        .id(ElementId::from((self.id.clone(), format!("pri-{}", d.id))))
                        .role(Role::Button)
                        .aria_label(d.primary.clone())
                        .test_support()
                        .min_h(px(30.))
                        .py(px(5.))
                        .px(px(12.))
                        .rounded(look.btn_radius)
                        .bg(p_bg)
                        .shadow(look.primary_shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(look.primary_fg)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_ph.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(HoverTarget::Primary(did_ph.clone()))
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_pc.update(cx, |s, cx| {
                                s.decide(&all_p, &d_p, DecisionAnswer::Primary, imm, cx);
                            });
                            if let Some(cb) = &cb_p {
                                cb(&d_p, DecisionAnswer::Primary, window, cx);
                            }
                        })
                        .child(d.primary.clone());

                    let secondary_btn = div()
                        .id(ElementId::from((self.id.clone(), format!("sec-{}", d.id))))
                        .role(Role::Button)
                        .aria_label(d.secondary.clone())
                        .test_support()
                        .min_h(px(30.))
                        .py(px(5.))
                        .px(px(12.))
                        .rounded(look.btn_radius)
                        .bg(if is_s_hov {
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
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_sh.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(HoverTarget::Secondary(did_sh.clone()))
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_sc.update(cx, |s, cx| {
                                s.decide(&all_s, &d_s, DecisionAnswer::Secondary, imm, cx);
                            });
                            if let Some(cb) = &cb_s {
                                cb(&d_s, DecisionAnswer::Secondary, window, cx);
                            }
                        })
                        .child(d.secondary.clone());

                    div()
                        .mt(px(12.))
                        .min_h(px(30.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(primary_btn)
                        .child(secondary_btn)
                        .into_any_element()
                };

                item = item.child(actions);
            }

            card = card.child(item);
        }

        if open_count == 0 {
            card = card.child(
                div()
                    .py(px(18.))
                    .px(px(20.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child("Nothing waiting on you – new decisions show up here."),
            );
        }

        div()
            .id(self.id)
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(head)
            .child(card)
    }
}

fn svg16(paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static) -> AnyElement {
    div()
        .w(px(16.))
        .h(px(16.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| paint(bounds, window),
            )
            .size_full(),
        )
        .into_any_element()
}

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn icon_alert(color: Hsla) -> AnyElement {
    svg16(move |b, window| {
        let r = b.size.width * (1.5 / 16.0);
        let mut pb = PathBuilder::fill();
        pb.move_to(p16(b, 6.7, 2.3));
        pb.arc_to(point(r, r), px(0.), false, true, p16(b, 9.3, 2.3));
        pb.line_to(p16(b, 14.7, 11.7));
        pb.arc_to(point(r, r), px(0.), false, true, p16(b, 13.4, 14.0));
        pb.line_to(p16(b, 2.6, 14.0));
        pb.arc_to(point(r, r), px(0.), false, true, p16(b, 1.3, 11.7));
        pb.close();
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }

        let white = hex(0xffffff);
        let sw = b.size.width * (1.5 / 16.0);
        let mut stem = PathBuilder::stroke(sw);
        stem.move_to(p16(b, 8.0, 5.6));
        stem.line_to(p16(b, 8.0, 9.2));
        if let Ok(p) = stem.build() {
            window.paint_path(p, white);
        }
        let cap_r = sw * 0.5;
        paint_circle(p16(b, 8.0, 5.6), cap_r, white, window);
        paint_circle(p16(b, 8.0, 9.2), cap_r, white, window);
        paint_circle(
            p16(b, 8.0, 11.4),
            b.size.width * (0.85 / 16.0),
            white,
            window,
        );
    })
}

fn icon_done(color: Hsla) -> AnyElement {
    svg16(move |b, window| {
        paint_circle(b.center(), b.size.width * (7.0 / 16.0), color, window);
        let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 16.0));
        pb.move_to(p16(b, 5.0, 8.2));
        pb.line_to(p16(b, 7.0, 10.2));
        pb.line_to(p16(b, 11.0, 6.0));
        if let Ok(p) = pb.build() {
            window.paint_path(p, hex(0xffffff));
        }
    })
}

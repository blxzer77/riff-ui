//! riff-uiux `ChangeSummary`: what moved since last time — one metric per row
//! with a colored directional trend badge inside a framed tray card.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::paint::paint_circle;
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_BP};

/// Semantic tone of a [`MetricChange`] row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChangeTone {
    Good,
    Bad,
    #[default]
    Neutral,
}

/// Arrow direction for [`ChangeTone::Good`] / [`ChangeTone::Bad`] rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeDirection {
    Up,
    Down,
}

/// One metric row in [`ChangeSummary`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetricChange {
    pub label: SharedString,
    pub change: SharedString,
    pub tone: ChangeTone,
    pub direction: Option<ChangeDirection>,
}

impl MetricChange {
    pub fn new(label: impl Into<SharedString>, change: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            change: change.into(),
            tone: ChangeTone::Neutral,
            direction: None,
        }
    }

    pub fn tone(mut self, tone: ChangeTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn direction(mut self, direction: ChangeDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    pub(crate) fn resolved_direction(&self) -> ChangeDirection {
        self.direction.unwrap_or(match self.tone {
            ChangeTone::Bad => ChangeDirection::Down,
            ChangeTone::Good | ChangeTone::Neutral => ChangeDirection::Up,
        })
    }
}

struct SummaryState {
    hovered_row: Option<usize>,
    measured_width: Cell<Pixels>,
}

/// Framed metric recap card showing one metric change per row.
#[derive(IntoElement)]
pub struct ChangeSummary {
    id: ElementId,
    title: SharedString,
    period: Option<SharedString>,
    icon: Option<AnyElement>,
    changes: Vec<MetricChange>,
    width: Option<Pixels>,
}

impl ChangeSummary {
    pub fn new(id: impl Into<ElementId>, changes: impl IntoIterator<Item = MetricChange>) -> Self {
        Self {
            id: id.into(),
            title: "What's changed".into(),
            period: None,
            icon: None,
            changes: changes.into_iter().collect(),
            width: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn period(mut self, period: impl Into<SharedString>) -> Self {
        self.period = Some(period.into());
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for ChangeSummary {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_w = self.width.unwrap_or(MAX_WIDTH);

        let state: Entity<SummaryState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                SummaryState {
                    hovered_row: None,
                    measured_width: Cell::new(init_w),
                }
            });

        let snap = state.read(cx);
        let hovered_row = snap.hovered_row;
        let width_now = self.width.unwrap_or_else(|| snap.measured_width.get());
        let narrow = width_now <= NARROW_BP;

        let icon_el = self.icon.unwrap_or_else(|| icon_changes(look.accent));

        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .pt(px(11.))
            .px(px(18.))
            .pb(px(10.))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.accent)
                    .child(
                        div()
                            .flex_none()
                            .w(px(16.))
                            .h(px(16.))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon_el),
                    )
                    .child(div().min_w_0().child(self.title.clone())),
            )
            .when_some(self.period, |d, period| {
                d.child(
                    div()
                        .flex_shrink(1.0)
                        .min_w_0()
                        .max_w(relative(0.5))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .child(period),
                )
            });

        let card = if !self.changes.is_empty() {
            let mut list = div()
                .w_full()
                .overflow_hidden()
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .rounded(look.card_radius)
                .shadow(look.card_shadow);

            for (idx, item) in self.changes.iter().enumerate() {
                let (badge_bg, badge_fg) = match item.tone {
                    ChangeTone::Good => (look.good_bg, look.good_fg),
                    ChangeTone::Bad => (look.bad_bg, look.bad_fg),
                    ChangeTone::Neutral => (look.neutral_bg, look.neutral_fg),
                };
                let dir = item.resolved_direction();
                let badge_icon = match item.tone {
                    ChangeTone::Neutral => icon_dash(badge_fg),
                    ChangeTone::Good | ChangeTone::Bad => {
                        icon_arrow(badge_fg, dir == ChangeDirection::Down)
                    }
                };
                let trend = div()
                    .flex_none()
                    .w(px(20.))
                    .h(px(20.))
                    .rounded(px(6.))
                    .bg(badge_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(badge_icon);

                let st_h = state.clone();
                let is_hov = hovered_row == Some(idx);

                let label_el = div()
                    .min_w_0()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .when(!narrow, |d| {
                        d.flex_grow(0.8)
                            .flex_basis(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                    })
                    .child(item.label.clone());

                let change_el = div()
                    .min_w_0()
                    .flex()
                    .when(narrow, |d| d.items_start())
                    .when(!narrow, |d| {
                        d.flex_grow(1.2).flex_basis(px(0.)).items_center()
                    })
                    .gap(px(8.))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child(trend)
                    .child(div().flex_1().min_w_0().child(item.change.clone()));

                let row = div()
                    .id(ElementId::from((self.id.clone(), format!("row-{idx}"))))
                    .w_full()
                    .when(idx > 0, |d| d.border_t_1().border_color(look.line))
                    .when(is_hov, |d| d.bg(look.row_hover))
                    .when(narrow, |d| {
                        d.flex().flex_col().gap(px(4.)).py(px(11.)).px(px(16.))
                    })
                    .when(!narrow, |d| {
                        d.flex()
                            .items_center()
                            .gap(px(16.))
                            .min_h(px(52.))
                            .px(px(20.))
                    })
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            s.hovered_row = if *h { Some(idx) } else { None };
                            cx.notify();
                        });
                    })
                    .child(label_el)
                    .child(change_el);

                list = list.child(row);
            }
            Some(list)
        } else {
            None
        };

        let st_m = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_m.update(cx, |s, _| s.measured_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(head)
            .when_some(card, |d, c| d.child(c))
    }
}

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn p12(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 12.0),
        b.origin.y + b.size.height * (y / 12.0),
    )
}

fn icon_changes(color: Hsla) -> AnyElement {
    div()
        .w(px(16.))
        .h(px(16.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let sw = b.size.width * (1.5 / 16.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p16(b, 2.5, 4.0));
                    pb.line_to(p16(b, 6.5, 4.0));
                    pb.move_to(p16(b, 2.5, 8.0));
                    pb.line_to(p16(b, 10.5, 8.0));
                    pb.move_to(p16(b, 6.5, 12.0));
                    pb.line_to(p16(b, 13.5, 12.0));
                    pb.move_to(p16(b, 9.5, 4.0));
                    pb.line_to(p16(b, 10.5, 4.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    let r = sw * 0.5;
                    for (x, y) in [
                        (2.5, 4.0),
                        (6.5, 4.0),
                        (2.5, 8.0),
                        (10.5, 8.0),
                        (6.5, 12.0),
                        (13.5, 12.0),
                        (9.5, 4.0),
                        (10.5, 4.0),
                    ] {
                        paint_circle(p16(b, x, y), r, color, window);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_arrow(color: Hsla, down: bool) -> AnyElement {
    div()
        .w(px(12.))
        .h(px(12.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let sw = b.size.width * (1.6 / 12.0);
                    let mut pb = PathBuilder::stroke(sw);
                    if down {
                        pb.move_to(p12(b, 6.0, 2.5));
                        pb.line_to(p12(b, 6.0, 9.5));
                        pb.move_to(p12(b, 3.0, 6.5));
                        pb.line_to(p12(b, 6.0, 9.5));
                        pb.line_to(p12(b, 9.0, 6.5));
                    } else {
                        pb.move_to(p12(b, 6.0, 9.5));
                        pb.line_to(p12(b, 6.0, 2.5));
                        pb.move_to(p12(b, 3.0, 5.5));
                        pb.line_to(p12(b, 6.0, 2.5));
                        pb.line_to(p12(b, 9.0, 5.5));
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

fn icon_dash(color: Hsla) -> AnyElement {
    div()
        .w(px(12.))
        .h(px(12.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let sw = b.size.width * (1.6 / 12.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(p12(b, 3.0, 6.0));
                    pb.line_to(p12(b, 9.0, 6.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    let r = sw * 0.5;
                    paint_circle(p12(b, 3.0, 6.0), r, color, window);
                    paint_circle(p12(b, 9.0, 6.0), r, color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

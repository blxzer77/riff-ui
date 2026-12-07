//! riff-uiux `CompactBreakdown`: compact total-and-parts breakdown card with
//! period switcher, delta pill, segmented bar, and ranked interactive rows.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_BP};

/// One part in [`CompactBreakdown`].
#[derive(Clone, Debug)]
pub struct BreakdownItem {
    pub id: Option<SharedString>,
    pub label: SharedString,
    pub value: f64,
    pub color: Option<Hsla>,
}

impl BreakdownItem {
    pub fn new(label: impl Into<SharedString>, value: f64) -> Self {
        Self {
            id: None,
            label: label.into(),
            value: if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            },
            color: None,
        }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// Period toggle option for [`CompactBreakdown`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakdownPeriod {
    pub id: SharedString,
    pub label: SharedString,
}

impl BreakdownPeriod {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

pub type ValueFormatter = Rc<dyn Fn(f64) -> String + 'static>;
pub type PeriodHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

pub fn format_whole_number(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    let rounded = v.round();
    if rounded < 0.0 {
        format!("-{}", format_grouped((-rounded) as u64))
    } else {
        format_grouped(rounded as u64)
    }
}

pub(crate) fn format_share(pct: f64) -> String {
    if pct > 0.0 && pct < 1.0 {
        "<1%".to_owned()
    } else if pct > 99.0 && pct < 100.0 {
        ">99%".to_owned()
    } else {
        format!("{}%", pct.round() as i64)
    }
}

pub(crate) fn format_delta_pct(delta: f64) -> String {
    let abs = delta.abs();
    let tenths = (abs * 10.0).round() as u64;
    let whole = tenths / 10;
    let frac = tenths % 10;
    if frac == 0 {
        format!("{}%", format_grouped(whole))
    } else {
        format!("{}.{frac}%", format_grouped(whole))
    }
}

struct BreakdownState {
    period: Option<SharedString>,
    hovered_key: Option<String>,
    measured_width: Cell<Pixels>,
}

/// Compact breakdown card showing a total split into ranked colored parts.
#[derive(IntoElement)]
pub struct CompactBreakdown {
    id: ElementId,
    title: SharedString,
    items: Vec<BreakdownItem>,
    periods: Vec<BreakdownPeriod>,
    period: Option<SharedString>,
    default_period: Option<SharedString>,
    on_period_change: Option<PeriodHandler>,
    delta: Option<f64>,
    format: ValueFormatter,
    total_label: SharedString,
    footer: Option<Option<SharedString>>,
    width: Option<Pixels>,
}

impl CompactBreakdown {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = BreakdownItem>) -> Self {
        Self {
            id: id.into(),
            title: "Breakdown".into(),
            items: items.into_iter().collect(),
            periods: Vec::new(),
            period: None,
            default_period: None,
            on_period_change: None,
            delta: None,
            format: Rc::new(format_whole_number),
            total_label: "Total".into(),
            footer: None,
            width: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn periods(mut self, periods: impl IntoIterator<Item = BreakdownPeriod>) -> Self {
        self.periods = periods.into_iter().collect();
        self
    }

    pub fn period(mut self, period: impl Into<SharedString>) -> Self {
        self.period = Some(period.into());
        self
    }

    pub fn default_period(mut self, period: impl Into<SharedString>) -> Self {
        self.default_period = Some(period.into());
        self
    }

    pub fn on_period_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_period_change = Some(Rc::new(handler));
        self
    }

    pub fn delta(mut self, delta: f64) -> Self {
        if delta.is_finite() {
            self.delta = Some(delta);
        }
        self
    }

    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    pub fn total_label(mut self, label: impl Into<SharedString>) -> Self {
        self.total_label = label.into();
        self
    }

    /// Pass `Some(text)` for a custom footer line or `None` to hide the tray footer.
    pub fn footer(mut self, footer: Option<impl Into<SharedString>>) -> Self {
        self.footer = Some(footer.map(Into::into));
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for CompactBreakdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_period = self
            .default_period
            .clone()
            .or_else(|| self.periods.first().map(|p| p.id.clone()));
        let init_w = self.width.unwrap_or(MAX_WIDTH);

        let state: Entity<BreakdownState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                BreakdownState {
                    period: init_period,
                    hovered_key: None,
                    measured_width: Cell::new(init_w),
                }
            });

        let snap = state.read(cx);
        let active_period = self.period.clone().or_else(|| snap.period.clone());
        let hovered_key = snap.hovered_key.clone();
        let width_now = self.width.unwrap_or_else(|| snap.measured_width.get());
        let hide_share = width_now <= NARROW_BP;

        // Deduplicate keys & resolve palette colors in original item order
        let mut counts: HashMap<String, usize> = HashMap::new();
        let resolved: Vec<(String, SharedString, f64, Hsla)> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let raw = item.id.as_ref().unwrap_or(&item.label).to_string();
                let n = counts.entry(raw.clone()).or_insert(0);
                let key = if *n == 0 {
                    raw
                } else {
                    format!("{raw}#{}", *n)
                };
                *n += 1;
                let color = item
                    .color
                    .unwrap_or(look.palette[i.min(look.palette.len() - 1)]);
                (key, item.label.clone(), item.value.max(0.0), color)
            })
            .collect();

        let total: f64 = resolved.iter().map(|(_, _, v, _)| *v).sum();
        let safe_total = total.max(1e-4);

        let mut ranked = resolved.clone();
        ranked.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
        let largest = ranked.iter().find(|(_, _, v, _)| *v > 0.0).cloned();

        let hovered_item = hovered_key
            .as_ref()
            .and_then(|k| resolved.iter().find(|(ik, _, _, _)| ik == k))
            .cloned();
        let active_any = hovered_item.is_some();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header: title + optional period switch
        let mut head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .min_h(px(30.))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(self.title.clone()),
            );

        if self.periods.len() > 1 {
            let mut sw = div()
                .flex()
                .flex_none()
                .items_center()
                .p(px(2.))
                .rounded(look.switch_radius)
                .bg(look.well)
                .shadow(look.switch_shadow);

            let controlled = self.period.is_some();
            for p in &self.periods {
                let is_on = active_period.as_ref() == Some(&p.id);
                let st_c = state.clone();
                let pid = p.id.clone();
                let on_change = self.on_period_change.clone();

                sw = sw.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("per-{}", p.id))))
                        .role(Role::Button)
                        .aria_label(p.label.clone())
                        .test_support()
                        .h(px(24.))
                        .px(px(8.))
                        .rounded(look.option_radius)
                        .when(is_on, |d| {
                            d.bg(look.pill_bg).shadow(look.pill_shadow.clone())
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .text_color(if is_on { look.ink } else { look.muted })
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if !controlled {
                                st_c.update(cx, |s, cx| {
                                    s.period = Some(pid.clone());
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_change {
                                cb(&pid, window, cx);
                            }
                        })
                        .child(p.label.clone()),
                );
            }
            head = head.child(sw);
        }

        // Headline figure + delta pill
        let shown_val = hovered_item.as_ref().map(|x| x.2).unwrap_or(total);
        let mut big_font = tnum_font.clone();
        big_font.weight = FontWeight::SEMIBOLD;
        let big_el = crate::paint::tracked_font_text_el(
            (self.format)(shown_val),
            big_font,
            px(26.),
            px(32.),
            px(26. * -0.02),
            look.ink,
            window,
        );
        let mut figure = div()
            .mt(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(big_el);

        if let Some(delta) = self.delta
            && !active_any
        {
            let up = delta >= 0.0;
            let (bg, fg) = if up {
                (look.up_bg, look.up_fg)
            } else {
                (look.down_bg, look.down_fg)
            };
            figure = figure.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .h(px(20.))
                    .pl(px(4.))
                    .pr(px(6.))
                    .rounded_full()
                    .bg(bg)
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(delta_arrow(fg, up))
                    .child(format_delta_pct(delta)),
            );
        }

        // Caption line
        let caption: AnyElement = if let Some((_, lbl, val, col)) = &hovered_item {
            let pct = (*val / safe_total) * 100.0;
            div()
                .h(px(18.))
                .flex()
                .items_center()
                .gap(px(6.))
                .font(tnum_font.clone())
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .child(
                    div()
                        .flex_none()
                        .w(px(8.))
                        .h(px(8.))
                        .rounded(px(2.5))
                        .bg(*col),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(lbl.clone()),
                )
                .child(div().flex_none().child(format!("· {}", format_share(pct))))
                .into_any_element()
        } else {
            div()
                .h(px(18.))
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .child(self.total_label)
                .into_any_element()
        };

        // Segmented proportional bar
        let bar_items: Vec<_> = resolved
            .iter()
            .filter(|(_, _, v, _)| (*v / safe_total) * 100.0 > 0.05)
            .collect();
        let mut bar = div()
            .mt(px(12.))
            .h(px(8.))
            .flex()
            .items_center()
            .gap(px(2.));
        let bar_len = bar_items.len();
        for (i, (key, _, val, col)) in bar_items.into_iter().enumerate() {
            let share = (*val / safe_total) as f32;
            let is_act = hovered_key.as_deref() == Some(key.as_str());
            let is_dim = active_any && !is_act;
            let st_h = state.clone();
            let k_h = key.clone();

            let mut seg = div()
                .id(ElementId::from((self.id.clone(), format!("seg-{key}"))))
                .flex_basis(px(0.))
                .min_w(px(2.))
                .h(if is_act { px(12.) } else { px(8.) })
                .bg(*col)
                .when(is_dim, |d| d.opacity(0.25))
                .on_hover(move |h, _, cx| {
                    st_h.update(cx, |s, cx| {
                        s.hovered_key = if *h { Some(k_h.clone()) } else { None };
                        cx.notify();
                    });
                });
            // flex_grow proportional to share
            seg.style().flex_grow = Some(share * 100.0);
            if bar_len == 1 {
                seg = seg.rounded(px(4.));
            } else if i == 0 {
                seg = seg.rounded_l(px(4.)).rounded_r(px(2.5));
            } else if i + 1 == bar_len {
                seg = seg.rounded_l(px(2.5)).rounded_r(px(4.));
            } else {
                seg = seg.rounded(px(2.5));
            }
            bar = bar.child(seg);
        }

        // Ranked list
        let mut list = div().mt(px(8.)).flex().flex_col();
        for (key, lbl, val, col) in &ranked {
            let pct = (*val / safe_total) * 100.0;
            let is_act = hovered_key.as_deref() == Some(key.as_str());
            let is_dim = active_any && !is_act;
            let st_h = state.clone();
            let k_h = key.clone();

            let row = div()
                .id(ElementId::from((self.id.clone(), format!("row-{key}"))))
                .mx(px(-8.))
                .px(px(8.))
                .h(px(30.))
                .rounded(look.row_radius)
                .when(is_act, |d| d.bg(look.hover))
                .when(is_dim, |d| d.opacity(0.45))
                .flex()
                .items_center()
                .gap(px(9.))
                .on_hover(move |h, _, cx| {
                    st_h.update(cx, |s, cx| {
                        s.hovered_key = if *h { Some(k_h.clone()) } else { None };
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(8.))
                        .h(px(8.))
                        .rounded(px(2.5))
                        .bg(*col),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(look.text)
                        .child(lbl.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .font(tnum_font.clone())
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child((self.format)(*val)),
                )
                .when(!hide_share, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .w(px(34.))
                            .flex()
                            .justify_end()
                            .whitespace_nowrap()
                            .font(tnum_font.clone())
                            .text_color(look.muted)
                            .child(format_share(pct)),
                    )
                });
            list = list.child(row);
        }

        let card = div()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow)
            .pt(px(12.))
            .px(px(14.))
            .pb(px(8.))
            .child(head)
            .child(figure)
            .child(caption)
            .child(bar)
            .child(list);

        // Tray footer
        let foot: Option<AnyElement> = match self.footer {
            Some(None) => None,
            Some(Some(custom)) => Some(
                div()
                    .min_h(px(34.))
                    .pt(px(4.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .child(custom)
                    .into_any_element(),
            ),
            None => Some(
                div()
                    .min_h(px(34.))
                    .pt(px(4.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .when_some(largest, |d, (_, lbl, _, _)| {
                        d.child("Largest: ").child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(lbl),
                        )
                    })
                    .into_any_element(),
            ),
        };

        let st_m = state;
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.title)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(19.))
            .text_color(look.text)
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
            .child(card)
            .when_some(foot, |d, f| d.child(f))
    }
}

fn p12(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 12.0),
        b.origin.y + b.size.height * (y / 12.0),
    )
}

fn delta_arrow(color: Hsla, up: bool) -> AnyElement {
    div()
        .w(px(12.))
        .h(px(12.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.6 / 12.0));
                    if up {
                        pb.move_to(p12(b, 6.0, 9.5));
                        pb.line_to(p12(b, 6.0, 2.5));
                        pb.move_to(p12(b, 2.8, 5.6));
                        pb.line_to(p12(b, 6.0, 2.4));
                        pb.line_to(p12(b, 9.2, 5.6));
                    } else {
                        pb.move_to(p12(b, 6.0, 2.5));
                        pb.line_to(p12(b, 6.0, 9.5));
                        pb.move_to(p12(b, 2.8, 6.4));
                        pb.line_to(p12(b, 6.0, 9.6));
                        pb.line_to(p12(b, 9.2, 6.4));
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

//! Model Usage — stacked per-company AI model usage bars with metric switcher
//! (`Tokens`, `Cost`, `Requests`), hover model breakdown tooltip, and task breakdown.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeMap;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, canvas, deferred, div, font, point,
    px, relative,
};

use crate::paint::{hex, mix, tabular_figures};
use crate::theme::RiffTheme;

use style::{Look, NARROW_BP, PLOT_HEIGHT, SHADES};

/// Metric dimension shown by [`ModelUsage`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UsageMetric {
    Tokens,
    Cost,
    Requests,
}

impl UsageMetric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tokens => "Tokens",
            Self::Cost => "Cost",
            Self::Requests => "Requests",
        }
    }
}

/// Numeric usage breakdown across the three supported metrics.
#[derive(Clone, Copy, Debug, Default)]
pub struct UsageAmounts {
    pub tokens: f64,
    pub cost: f64,
    pub requests: f64,
}

impl UsageAmounts {
    pub fn new(tokens: f64, cost: f64, requests: f64) -> Self {
        Self {
            tokens,
            cost,
            requests,
        }
    }

    pub fn get(self, m: UsageMetric) -> f64 {
        let v = match m {
            UsageMetric::Tokens => self.tokens,
            UsageMetric::Cost => self.cost,
            UsageMetric::Requests => self.requests,
        };
        if v.is_finite() && v > 0.0 { v } else { 0.0 }
    }
}

/// Usage for one AI model belonging to a company.
#[derive(Clone, Debug)]
pub struct UsageModel {
    pub id: SharedString,
    pub name: SharedString,
    pub usage: UsageAmounts,
    pub tasks: BTreeMap<String, UsageAmounts>,
}

impl UsageModel {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        usage: UsageAmounts,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            usage,
            tasks: BTreeMap::new(),
        }
    }

    pub fn task(mut self, kind: impl Into<String>, usage: UsageAmounts) -> Self {
        self.tasks.insert(kind.into(), usage);
        self
    }
}

/// One AI company (one stacked bar) in [`ModelUsage`].
#[derive(Clone, Debug)]
pub struct UsageCompany {
    pub id: SharedString,
    pub name: SharedString,
    pub color: Option<Hsla>,
    pub models: Vec<UsageModel>,
}

impl UsageCompany {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        models: impl IntoIterator<Item = UsageModel>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            color: None,
            models: models.into_iter().collect(),
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// Custom metadata for a task kind.
#[derive(Clone, Debug)]
pub struct TaskKindSpec {
    pub label: SharedString,
    pub color: Hsla,
}

fn trim_dec(v: f64, max_dec: usize) -> String {
    let s = format!("{v:.max_dec$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

fn commas_i64(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub(crate) fn format_compact_mu(v: f64) -> String {
    if !v.is_finite() || v <= 0.0 {
        return "0".to_owned();
    }
    if v >= 1e12 {
        format!("{}T", trim_dec(v / 1e12, if v >= 1e13 { 0 } else { 1 }))
    } else if v >= 1e9 {
        format!("{}B", trim_dec(v / 1e9, if v >= 1e10 { 0 } else { 1 }))
    } else if v >= 1e6 {
        format!("{}M", trim_dec(v / 1e6, if v >= 1e7 { 1 } else { 2 }))
    } else if v >= 1e3 {
        format!("{}k", trim_dec(v / 1e3, if v >= 1e4 { 0 } else { 1 }))
    } else if v < 10.0 {
        trim_dec(v, 1)
    } else {
        format!("{}", v.round() as i64)
    }
}

pub(crate) fn format_metric_value(v: f64, m: UsageMetric, compact: bool) -> String {
    match m {
        UsageMetric::Cost => {
            if compact || v >= 1e5 {
                format!("${}", format_compact_mu(v))
            } else if v >= 1e3 {
                format!("${}", commas_i64(v.round() as i64))
            } else {
                format!("${v:.2}")
            }
        }
        UsageMetric::Tokens => format_compact_mu(v),
        UsageMetric::Requests => {
            if compact || v >= 1e6 {
                format_compact_mu(v)
            } else {
                commas_i64(v.round() as i64)
            }
        }
    }
}

pub(crate) fn format_share_pct(part: f64, total: f64) -> String {
    if total <= 0.0 || part <= 0.0 {
        return "0%".to_owned();
    }
    let pct = ((part / total) * 100.0).round() as i64;
    if pct < 1 {
        "<1%".to_owned()
    } else {
        format!("{pct}%")
    }
}

pub(crate) fn nice_ceil_mu(max_val: f64) -> f64 {
    if !max_val.is_finite() || max_val <= 0.0 {
        return 1.0;
    }
    let mag = 10f64.powf(max_val.log10().floor());
    for mult in [1.0, 1.2, 1.6, 2.0, 2.4, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0] {
        if mult * mag >= max_val {
            return mult * mag;
        }
    }
    10.0 * mag
}

fn builtin_task_spec(kind: &str, theme: &RiffTheme) -> (&'static str, Hsla, bool) {
    match kind {
        "search" => ("Search", theme.red, true),
        "analyze" => ("Analyze", theme.amber, true),
        "code" => ("Code", theme.green, true),
        "test" => ("Test", theme.blue, true),
        "plan" => ("Plan", theme.purple, true),
        "read" => ("Read", theme.teal, true),
        "write" => ("Write", theme.cyan, true),
        "check" => ("Check", theme.pink, true),
        _ => ("", hex(0x8a8a8a), false),
    }
}

fn task_icon(kind: &str, color: Hsla) -> AnyElement {
    let kind_owned = kind.to_owned();
    let known = matches!(
        kind,
        "search" | "analyze" | "code" | "test" | "plan" | "read" | "write" | "check"
    );
    if !known {
        return div()
            .w(px(8.))
            .h(px(8.))
            .rounded(px(2.))
            .bg(color)
            .into_any_element();
    }
    div()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let stroke = |pts: &[(f32, f32)], w: &mut Window| {
                        if pts.len() < 2 {
                            return;
                        }
                        let mut pb = PathBuilder::stroke(px(1.2));
                        pb.move_to(pt(pts[0].0, pts[0].1));
                        for p in &pts[1..] {
                            pb.line_to(pt(p.0, p.1));
                        }
                        if let Ok(path) = pb.build() {
                            w.paint_path(path, color);
                        }
                    };
                    let circle = |cx_v: f32, cy_v: f32, r: f32, w: &mut Window| {
                        let steps = 20;
                        let mut pts = Vec::with_capacity(steps + 1);
                        for i in 0..=steps {
                            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                            pts.push((cx_v + a.cos() * r, cy_v + a.sin() * r));
                        }
                        stroke(&pts, w);
                    };

                    match kind_owned.as_str() {
                        "search" => {
                            circle(11.0, 11.0, 8.0, window);
                            stroke(&[(17.0, 17.0), (21.0, 21.0)], window);
                        }
                        "analyze" => {
                            stroke(&[(3.0, 3.0), (3.0, 20.0), (21.0, 20.0)], window);
                            stroke(&[(8.0, 16.0), (8.0, 12.0)], window);
                            stroke(&[(12.5, 16.0), (12.5, 8.0)], window);
                            stroke(&[(17.0, 16.0), (17.0, 10.0)], window);
                        }
                        "code" => {
                            stroke(&[(7.5, 7.5), (3.0, 12.0), (7.5, 16.5)], window);
                            stroke(&[(16.5, 7.5), (21.0, 12.0), (16.5, 16.5)], window);
                            stroke(&[(14.0, 4.0), (10.0, 20.0)], window);
                        }
                        "test" => {
                            stroke(&[(9.0, 3.0), (15.0, 3.0)], window);
                            stroke(
                                &[
                                    (10.0, 3.0),
                                    (10.0, 9.5),
                                    (5.0, 19.5),
                                    (19.0, 19.5),
                                    (14.0, 9.5),
                                    (14.0, 3.0),
                                ],
                                window,
                            );
                            stroke(&[(7.0, 15.0), (17.0, 15.0)], window);
                        }
                        "plan" => {
                            stroke(&[(9.0, 6.0), (20.0, 6.0)], window);
                            stroke(&[(9.0, 12.0), (20.0, 12.0)], window);
                            stroke(&[(9.0, 18.0), (20.0, 18.0)], window);
                            stroke(&[(4.0, 6.0), (4.6, 6.0)], window);
                            stroke(&[(4.0, 12.0), (4.6, 12.0)], window);
                            stroke(&[(4.0, 18.0), (4.6, 18.0)], window);
                        }
                        "read" => {
                            stroke(
                                &[
                                    (3.0, 4.5),
                                    (9.0, 5.0),
                                    (12.0, 6.5),
                                    (15.0, 5.0),
                                    (21.0, 4.5),
                                    (21.0, 18.5),
                                    (15.0, 19.0),
                                    (12.0, 20.5),
                                    (9.0, 19.0),
                                    (3.0, 18.5),
                                    (3.0, 4.5),
                                ],
                                window,
                            );
                            stroke(&[(12.0, 6.5), (12.0, 20.5)], window);
                        }
                        "write" => {
                            stroke(
                                &[
                                    (4.0, 20.0),
                                    (5.0, 15.5),
                                    (17.5, 3.5),
                                    (20.5, 6.5),
                                    (8.5, 19.0),
                                    (4.0, 20.0),
                                ],
                                window,
                            );
                            stroke(&[(13.0, 20.0), (20.0, 20.0)], window);
                        }
                        "check" => {
                            circle(12.0, 12.0, 9.0, window);
                            stroke(&[(8.0, 12.5), (10.5, 15.0), (16.0, 9.0)], window);
                        }
                        _ => {}
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

struct UsageState {
    metric: UsageMetric,
    hovered_company: Option<usize>,
    root_width: Cell<Pixels>,
}

/// AI model usage chart per company with metric switcher and task breakdown.
#[derive(IntoElement)]
pub struct ModelUsage {
    id: ElementId,
    companies: Vec<UsageCompany>,
    metrics: Vec<UsageMetric>,
    default_metric: Option<UsageMetric>,
    title: SharedString,
    previous: Option<UsageAmounts>,
    since: SharedString,
    kinds: BTreeMap<String, TaskKindSpec>,
}

impl ModelUsage {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            companies: Vec::new(),
            metrics: vec![
                UsageMetric::Tokens,
                UsageMetric::Cost,
                UsageMetric::Requests,
            ],
            default_metric: None,
            title: "This week".into(),
            previous: None,
            since: "last week".into(),
            kinds: BTreeMap::new(),
        }
    }

    pub fn companies(mut self, companies: impl IntoIterator<Item = UsageCompany>) -> Self {
        self.companies = companies.into_iter().collect();
        self
    }

    pub fn metrics(mut self, metrics: impl IntoIterator<Item = UsageMetric>) -> Self {
        self.metrics = metrics.into_iter().collect();
        self
    }

    pub fn default_metric(mut self, metric: UsageMetric) -> Self {
        self.default_metric = Some(metric);
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn previous(mut self, previous: UsageAmounts) -> Self {
        self.previous = Some(previous);
        self
    }

    pub fn since(mut self, since: impl Into<SharedString>) -> Self {
        self.since = since.into();
        self
    }

    pub fn kind(mut self, key: impl Into<String>, spec: TaskKindSpec) -> Self {
        self.kinds.insert(key.into(), spec);
        self
    }
}

impl RenderOnce for ModelUsage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let first_metric = self.metrics.first().copied().unwrap_or(UsageMetric::Tokens);
        let init_metric = self
            .default_metric
            .filter(|m| self.metrics.contains(m))
            .unwrap_or(first_metric);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                UsageState {
                    metric: init_metric,
                    hovered_company: None,
                    root_width: Cell::new(px(0.)),
                }
            });
        let (active_metric, hovered_idx, root_w) = {
            let st = state.read(cx);
            (st.metric, st.hovered_company, st.root_width.get())
        };
        let narrow = root_w > px(0.) && root_w <= NARROW_BP;

        let company_color = |idx: usize| -> Hsla {
            self.companies
                .get(idx)
                .and_then(|c| c.color)
                .unwrap_or(look.palette[idx % look.palette.len()])
        };

        // Sort each company's models descending by first_metric (stable shade order across metric switches)
        let sorted_models: Vec<Vec<&UsageModel>> = self
            .companies
            .iter()
            .map(|c| {
                let mut v: Vec<&UsageModel> = c.models.iter().collect();
                v.sort_by(|a, b| {
                    b.usage
                        .get(first_metric)
                        .partial_cmp(&a.usage.get(first_metric))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                v
            })
            .collect();

        let col_totals: Vec<f64> = sorted_models
            .iter()
            .map(|ms| ms.iter().map(|m| m.usage.get(active_metric)).sum())
            .collect();
        let grand_total: f64 = col_totals.iter().sum();
        let is_empty = grand_total <= 0.0;

        let min_floor = if active_metric == UsageMetric::Cost {
            0.0
        } else if grand_total > 0.0 {
            2.0
        } else {
            0.0
        };
        let max_col = col_totals.iter().copied().fold(min_floor, f64::max);
        let ceil = nice_ceil_mu(max_col);

        let prev_val = self.previous.map(|p| p.get(active_metric)).unwrap_or(0.0);
        let delta_pct = if prev_val > 0.0 {
            Some((((grand_total - prev_val) / prev_val) * 100.0).round() as i64)
        } else {
            None
        };

        // Discover task kinds ordered by total on first_metric
        let mut task_totals_first: BTreeMap<String, f64> = BTreeMap::new();
        for c in &self.companies {
            for m in &c.models {
                for (k, amt) in &m.tasks {
                    *task_totals_first.entry(k.clone()).or_insert(0.0) += amt.get(first_metric);
                }
            }
        }
        let mut task_order: Vec<(String, f64)> = task_totals_first.into_iter().collect();
        task_order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let task_keys: Vec<String> = task_order.into_iter().map(|(k, _)| k).collect();

        let task_val = |kind: &str, only_co: Option<usize>| -> f64 {
            self.companies
                .iter()
                .enumerate()
                .filter(|(i, _)| only_co.is_none() || only_co == Some(*i))
                .map(|(_, c)| {
                    c.models
                        .iter()
                        .map(|m| {
                            m.tasks
                                .get(kind)
                                .map(|a| a.get(active_metric))
                                .unwrap_or(0.0)
                        })
                        .sum::<f64>()
                })
                .sum()
        };
        let task_sum: f64 = task_keys.iter().map(|k| task_val(k, hovered_idx)).sum();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header: `.ui-mu__sum` holds `.ui-mu__title` + `.ui-mu__total` (total + change pill)
        let mut total_group = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(4.))
            .child(
                div()
                    .font(tnum_font.clone())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .child(format_metric_value(grand_total, active_metric, false)),
            );

        if let Some(pct) = delta_pct {
            let down = pct < 0;
            let sign = if pct > 0 { "+" } else { "" };
            total_group = total_group.child(
                div()
                    .px(px(8.))
                    .rounded_full()
                    .bg(if down { look.down_bg } else { look.up_bg })
                    .font(tnum_font.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(22.))
                    .text_color(if down { look.down } else { look.up })
                    .whitespace_nowrap()
                    .child(format!("{sign}{pct}% since {}", self.since)),
            );
        }

        let summary = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(4.))
            .min_w_0()
            .child(
                div()
                    .text_color(look.text)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.title.clone()),
            )
            .child(total_group);

        let mut head = div()
            .mb(if narrow { px(22.) } else { px(30.) })
            .flex()
            .when(narrow, |d| d.flex_col().items_start())
            .when(!narrow, |d| d.items_center().justify_between())
            .gap(px(12.))
            .min_w_0()
            .child(summary);

        if self.metrics.len() > 1 {
            let mut tabs = div().flex().flex_none().gap(px(2.));
            for &m in &self.metrics {
                let on = active_metric == m;
                let st_m = state.clone();
                let ink_hov = look.ink;
                tabs = tabs.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("tab-{}", m.label()),
                        )))
                        .role(Role::Button)
                        .aria_label(m.label())
                        .test_support()
                        .h(px(26.))
                        .px(px(10.))
                        .rounded_full()
                        .when(on, |d| d.bg(look.sel).text_color(look.strong))
                        .when(!on, |d| {
                            d.text_color(look.text)
                                .hover(move |s| s.text_color(ink_hov))
                        })
                        .flex()
                        .items_center()
                        .font_weight(FontWeight::MEDIUM)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_m.update(cx, |s, cx| {
                                s.metric = m;
                                cx.notify();
                            });
                        })
                        .child(m.label()),
                );
            }
            head = head.child(tabs);
        }

        // Chart area
        let chart_ml = if narrow { px(36.) } else { px(44.) };
        let grid_col = look.grid;
        let grid_canvas = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                for frac in [0.0f32, 0.5, 1.0] {
                    let y = b.origin.y + b.size.height * frac;
                    let mut pb = PathBuilder::stroke(px(1.));
                    pb.move_to(point(b.left(), y));
                    pb.line_to(point(b.right(), y));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, grid_col);
                    }
                }
            },
        )
        .absolute()
        .inset_0();

        let mut cols = div()
            .relative()
            .h_full()
            .flex()
            .gap(if narrow { px(6.) } else { px(12.) })
            .px(if narrow { px(2.) } else { px(8.) });

        for (ci, co) in self.companies.iter().enumerate() {
            let total_c = col_totals[ci];
            let frac = if ceil > 0.0 {
                (total_c / ceil).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let bar_h = PLOT_HEIGHT * frac;
            let color = company_color(ci);
            let is_on = hovered_idx == Some(ci);
            let is_dim = hovered_idx.is_some() && !is_on;

            let mut stack = div()
                .w(relative(0.62))
                .max_w(px(64.))
                .h(bar_h)
                .rounded_t(px(10.))
                .rounded_b(px(4.))
                .overflow_hidden()
                .flex()
                .flex_col_reverse()
                .gap(px(3.));

            for (mi, m) in sorted_models[ci].iter().enumerate() {
                let mv = m.usage.get(active_metric);
                if mv <= 0.0 {
                    continue;
                }
                let shade = SHADES[mi.min(SHADES.len() - 1)];
                let seg_col = mix(look.card, color, shade);
                stack = stack.child(
                    div()
                        .w_full()
                        .flex_grow(mv as f32)
                        .flex_basis(px(0.))
                        .min_h(px(3.))
                        .rounded(px(3.))
                        .bg(seg_col),
                );
            }

            let st_h = state.clone();
            cols = cols.child(
                div()
                    .id(ElementId::from((self.id.clone(), format!("col-{}", co.id))))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!(
                        "{}: {}",
                        co.name,
                        format_metric_value(total_c, active_metric, false)
                    )))
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .when(is_dim, |d| d.opacity(0.35))
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            if *h {
                                s.hovered_company = Some(ci);
                            } else if s.hovered_company == Some(ci) {
                                s.hovered_company = None;
                            }
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .absolute()
                            .bottom(bar_h + px(6.))
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .whitespace_nowrap()
                            .when(is_on, |d| {
                                d.text_color(look.strong).font_weight(FontWeight::MEDIUM)
                            })
                            .when(!is_on, |d| d.text_color(look.muted))
                            .child(format_metric_value(total_c, active_metric, true)),
                    )
                    .child(stack),
            );
        }

        let mut chart = div()
            .relative()
            .h(PLOT_HEIGHT)
            .ml(chart_ml)
            .child(grid_canvas)
            .child(cols);

        // Left Y-axis ticks
        if !is_empty {
            for (i, mult) in [1.0f64, 0.5, 0.0].into_iter().enumerate() {
                let y_px = PLOT_HEIGHT * (i as f32 * 0.5) - px(9.);
                chart = chart.child(
                    div()
                        .absolute()
                        .left(-chart_ml)
                        .top(y_px)
                        .w(chart_ml - px(10.))
                        .flex()
                        .justify_end()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(format_metric_value(ceil * mult, active_metric, true)),
                );
            }
        } else {
            let empty_msg = if self.title.to_lowercase().starts_with("this") {
                format!("No usage {}", self.title.to_lowercase())
            } else {
                "No usage yet".to_owned()
            };
            chart = chart.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .px(px(10.))
                            .bg(look.card)
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(empty_msg),
                    ),
            );
        }

        // Hover tooltip
        if let Some(ci) = hovered_idx
            && let Some(co) = self.companies.get(ci)
        {
            let color = company_color(ci);
            let on_left = ci * 2 >= self.companies.len();
            let x_frac = (ci as f32 + 0.5) / self.companies.len().max(1) as f32;

            let mut list = div().flex().flex_col().gap(px(2.));
            for (mi, m) in sorted_models[ci].iter().enumerate() {
                let mv = m.usage.get(active_metric);
                let shade = SHADES[mi.min(SHADES.len() - 1)];
                let sw_col = mix(look.card, color, shade);
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .min_w_0()
                        .child(
                            div()
                                .flex_none()
                                .w(px(8.))
                                .h(px(8.))
                                .rounded(px(2.))
                                .bg(sw_col),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(look.text)
                                .child(m.name.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .text_color(look.muted)
                                .child(format_share_pct(mv, col_totals[ci])),
                        )
                        .child(
                            div()
                                .flex_none()
                                .min_w(px(44.))
                                .flex()
                                .justify_end()
                                .font(tnum_font.clone())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.strong)
                                .child(format_metric_value(mv, active_metric, false)),
                        ),
                );
            }

            let tip = div()
                .min_w(px(200.))
                .max_w(px(260.))
                .py(px(12.))
                .px(px(14.))
                .rounded(look.radius)
                .bg(look.card)
                .shadow(look.pop_shadow.clone())
                .text_size(px(13.))
                .line_height(px(18.))
                .child(
                    div()
                        .mb(px(6.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .child(co.name.clone()),
                )
                .child(list)
                .child(
                    div()
                        .mt(px(6.))
                        .pt(px(6.))
                        .border_t_1()
                        .border_color(look.line)
                        .flex()
                        .justify_between()
                        .child(div().text_color(look.text).child("Total"))
                        .child(
                            div()
                                .font(tnum_font.clone())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.strong)
                                .child(format_metric_value(col_totals[ci], active_metric, false)),
                        ),
                );

            let anchor = if on_left {
                div()
                    .absolute()
                    .top(px(36.))
                    .right(relative(1.0 - x_frac))
                    .mr(px(44.))
                    .child(tip)
            } else {
                div()
                    .absolute()
                    .top(px(36.))
                    .left(relative(x_frac))
                    .ml(px(44.))
                    .child(tip)
            };
            chart = chart.child(deferred(anchor).with_priority(2));
        }

        // X-axis company labels
        let mut axis = div()
            .mt(px(10.))
            .ml(chart_ml)
            .px(if narrow { px(2.) } else { px(8.) })
            .flex()
            .gap(if narrow { px(6.) } else { px(12.) })
            .text_size(px(12.))
            .line_height(px(18.));

        for (ci, co) in self.companies.iter().enumerate() {
            let is_on = hovered_idx == Some(ci);
            let is_dim = hovered_idx.is_some() && !is_on;
            axis = axis.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(is_on, |d| {
                        d.text_color(look.strong).font_weight(FontWeight::MEDIUM)
                    })
                    .when(!is_on, |d| d.text_color(look.text))
                    .when(is_dim, |d| d.opacity(0.5))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(co.name.clone()),
                    ),
            );
        }

        // Bottom task breakdown
        let tasks_wrap = if task_keys.is_empty() {
            None
        } else {
            let hovered_co = hovered_idx.and_then(|i| self.companies.get(i));
            let title_row: AnyElement = if let Some(co) = hovered_co {
                div()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child("Tasks")
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(co.name.clone()),
                    )
                    .into_any_element()
            } else {
                div()
                    .px(px(8.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.muted)
                    .child("Tasks across all models")
                    .into_any_element()
            };

            let render_task = |kind: &str| -> AnyElement {
                let tv = task_val(kind, hovered_idx);
                let pct_str = format_share_pct(tv, task_sum);
                let bar_frac = if task_sum > 0.0 {
                    (tv / task_sum).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                let (lbl, col) = if let Some(custom) = self.kinds.get(kind) {
                    (custom.label.clone(), custom.color)
                } else {
                    let (bl, bc, known) = builtin_task_spec(kind, &theme);
                    if known {
                        (SharedString::from(bl), bc)
                    } else {
                        let mut chars = kind.chars();
                        let cap = match chars.next() {
                            Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
                            None => String::new(),
                        };
                        (SharedString::from(cap), bc)
                    }
                };
                let icon_bg = mix(Hsla::transparent_black(), col, 0.12);
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(30.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(tv <= 0.0, |d| d.opacity(0.4))
                    .child(
                        div()
                            .flex_none()
                            .w(px(20.))
                            .h(px(20.))
                            .rounded_full()
                            .bg(icon_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(task_icon(kind, col)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(look.text)
                            .child(lbl),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(56.))
                            .h(px(4.))
                            .rounded(px(2.))
                            .bg(look.tag)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(bar_frac)).rounded(px(2.)).bg(col)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(34.))
                            .flex()
                            .justify_end()
                            .font(tnum_font.clone())
                            .text_color(look.ink)
                            .child(pct_str),
                    )
                    .into_any_element()
            };

            let mut grid = div().flex().flex_col();
            if narrow {
                for k in &task_keys {
                    grid = grid.child(render_task(k));
                }
            } else {
                for pair in task_keys.chunks(2) {
                    let mut row = div()
                        .w_full()
                        .flex()
                        .gap(px(16.))
                        .child(render_task(&pair[0]));
                    if let Some(second) = pair.get(1) {
                        row = row.child(render_task(second));
                    } else {
                        row = row.child(div().flex_1().min_w_0());
                    }
                    grid = grid.child(row);
                }
            }

            Some(
                div()
                    .mt(px(18.))
                    .mx(px(-8.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(look.line)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(title_row)
                    .child(grid),
            )
        };

        let st_root = state.clone();
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| {
                        s.root_width.set(b.size.width);
                    });
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .when(narrow, |d| d.pt(px(16.)).px(px(14.)).pb(px(10.)))
            .when(!narrow, |d| d.pt(px(20.)).px(px(22.)).pb(px(16.)))
            .rounded(look.radius)
            .bg(look.card)
            .shadow(look.card_shadow)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.text)
            .child(width_probe)
            .child(head)
            .child(chart)
            .child(axis)
            .when_some(tasks_wrap, |d, tw| d.child(tw))
    }
}

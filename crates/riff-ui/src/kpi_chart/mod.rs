//! riff-uiux `KpiChart`: metric card with a multi-line chart, nice Y-axis
//! scaling, interactive pointer scrubbing, and floating sorted tooltip.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, PathBuilder,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, TextRun, Window, canvas, deferred, div, font, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, PLOT_HEIGHT};

/// One line series in [`KpiChart`].
#[derive(Clone, Debug)]
pub struct KpiSeries {
    pub label: SharedString,
    pub color: Hsla,
    pub values: Vec<Option<f64>>,
}

impl KpiSeries {
    pub fn new(
        label: impl Into<SharedString>,
        color: Hsla,
        values: impl IntoIterator<Item = f64>,
    ) -> Self {
        Self {
            label: label.into(),
            color,
            values: values
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
        }
    }

    pub fn with_gaps(
        label: impl Into<SharedString>,
        color: Hsla,
        values: impl IntoIterator<Item = Option<f64>>,
    ) -> Self {
        Self {
            label: label.into(),
            color,
            values: values
                .into_iter()
                .map(|o| o.filter(|v| v.is_finite()))
                .collect(),
        }
    }
}

pub type KpiFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Default compact formatter matching `kpi-chart.tsx`: `1.2k`, `3.4M`, `2B`.
pub fn format_kpi_compact(n: f64) -> String {
    if !n.is_finite() {
        return "0".to_owned();
    }
    let abs = n.abs();
    let trim = |v: f64, dec: usize| -> String {
        let s = format!("{v:.dec$}");
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            s
        }
    };
    if abs >= 1e9 {
        let dec = if abs >= 1e10 { 0 } else { 1 };
        format!("{}B", trim(n / 1e9, dec))
    } else if abs >= 1e6 {
        let dec = if abs >= 1e7 { 0 } else { 1 };
        format!("{}M", trim(n / 1e6, dec))
    } else if abs >= 1e3 {
        let dec = if abs >= 1e4 { 0 } else { 1 };
        format!("{}k", trim(n / 1e3, dec))
    } else if abs > 0.0 && abs < 1.0 {
        let exp = abs.log10().floor() as i32;
        let dec = (1 - exp).clamp(0, 6) as usize;
        trim(n, dec)
    } else {
        format!("{}", n.round() as i64)
    }
}

/// Nice 2-tick axis ceiling matching `s(max)` in `kpi-chart.tsx`.
pub(crate) fn nice_ceil(v: f64) -> f64 {
    let v = if v.is_finite() && v >= 0.0 { v } else { 0.0 };
    let half = if v == 0.0 { 1.0 } else { v / 2.0 };
    let mag = 10f64.powf(half.log10().floor());
    const STEPS: [f64; 10] = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];
    let mult = STEPS
        .iter()
        .copied()
        .find(|&s| s * mag >= half - 1e-12)
        .unwrap_or(10.0);
    mult * mag * 2.0
}

fn detect_percent_scale(fmt: &KpiFormatter) -> f64 {
    let s1 = fmt(1.0);
    let s50 = fmt(50.0);
    if !s1.trim_end().ends_with('%') || !s50.trim_end().ends_with('%') {
        return 0.0;
    }
    let digits: String = s1
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if let Ok(parsed) = digits.parse::<f64>()
        && (parsed - 100.0).abs() < 1e-6
    {
        return 1.0;
    }
    100.0
}

struct ChartState {
    hover_index: Option<usize>,
    plot_bounds: Cell<Bounds<Pixels>>,
}

/// KPI metric card with a multi-line chart and interactive pointer tooltip.
#[derive(IntoElement)]
pub struct KpiChart {
    id: ElementId,
    title: SharedString,
    value: SharedString,
    delta: Option<f64>,
    labels: Vec<SharedString>,
    tooltip_labels: Option<Vec<SharedString>>,
    series: Vec<KpiSeries>,
    format: KpiFormatter,
    footer: Option<SharedString>,
    default_index: Option<usize>,
    empty_text: SharedString,
}

impl KpiChart {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            value: value.into(),
            delta: None,
            labels: Vec::new(),
            tooltip_labels: None,
            series: Vec::new(),
            format: Rc::new(format_kpi_compact),
            footer: None,
            default_index: None,
            empty_text: "No data yet".into(),
        }
    }

    pub fn delta(mut self, delta: f64) -> Self {
        if delta.is_finite() {
            self.delta = Some(delta);
        }
        self
    }

    pub fn labels(mut self, labels: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    pub fn tooltip_labels(
        mut self,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.tooltip_labels = Some(labels.into_iter().map(Into::into).collect());
        self
    }

    pub fn series(mut self, series: impl IntoIterator<Item = KpiSeries>) -> Self {
        self.series = series.into_iter().collect();
        self
    }

    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    pub fn footer(mut self, footer: impl Into<SharedString>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    pub fn default_index(mut self, index: usize) -> Self {
        self.default_index = Some(index);
        self
    }

    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_text = text.into();
        self
    }
}

impl RenderOnce for KpiChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);

        let state: Entity<ChartState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                ChartState {
                    hover_index: None,
                    plot_bounds: Cell::new(Bounds::default()),
                }
            });

        let count = self.labels.len();
        let clamp_idx = |i: usize| -> Option<usize> {
            if count == 0 {
                None
            } else {
                Some(i.min(count - 1))
            }
        };

        let vals: Vec<Vec<Option<f64>>> = self
            .series
            .iter()
            .map(|s| {
                (0..count)
                    .map(|i| s.values.get(i).copied().flatten().filter(|v| v.is_finite()))
                    .collect()
            })
            .collect();

        let flat: Vec<f64> = vals.iter().flatten().copied().flatten().collect();
        let pct_scale = detect_percent_scale(&self.format);
        let is_empty = flat.is_empty() || (pct_scale == 0.0 && flat.iter().all(|&v| v == 0.0));

        let hover_idx = state.read(cx).hover_index;
        let active_idx = if is_empty {
            None
        } else {
            hover_idx.or(self.default_index).and_then(clamp_idx)
        };

        let raw_max = flat.iter().copied().fold(0.0f64, f64::max);
        let y_max = if pct_scale > 0.0 {
            if raw_max == 0.0 {
                pct_scale
            } else {
                nice_ceil(raw_max.max(pct_scale / 10.0))
            }
        } else {
            nice_ceil(raw_max)
        };
        let raw_min = flat.iter().copied().fold(0.0f64, f64::min);
        let y_min = if raw_min < 0.0 {
            -nice_ceil(-raw_min)
        } else {
            0.0
        };
        let y_span = (y_max - y_min).max(1e-9);

        let x_frac = move |i: usize| -> f32 {
            if count > 1 {
                i as f32 / (count - 1) as f32
            } else {
                0.5
            }
        };
        let y_frac = move |v: f64| -> f32 { ((y_max - v) / y_span) as f32 };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let mut y_font = tnum_font.clone();
        y_font.weight = FontWeight::NORMAL;
        let y_labels = if is_empty {
            Vec::new()
        } else {
            vec![
                (self.format)(y_max),
                (self.format)((y_max + y_min) / 2.0),
                (self.format)(y_min),
            ]
        };

        // Measure Y-axis column width so the X-axis aligns cleanly with the plot
        let mut y_col_w = px(0.);
        for lbl in &y_labels {
            let shaped = window.text_system().shape_line(
                SharedString::from(lbl.clone()),
                px(12.),
                &[TextRun {
                    len: lbl.len(),
                    font: y_font.clone(),
                    color: look.muted,
                    ..Default::default()
                }],
                None,
            );
            y_col_w = y_col_w.max(px(shaped.width.as_f32().ceil()));
        }

        // Value + delta row
        let mut val_font = tnum_font.clone();
        val_font.weight = FontWeight::MEDIUM;
        let value_el = crate::paint::tracked_font_text_el(
            self.value,
            val_font,
            px(28.),
            px(34.),
            px(28. * -0.02),
            look.ink,
            window,
        );
        let has_delta = matches!(self.delta, Some(d) if d != 0.0);
        let mut value_row = div()
            .mt(px(8.))
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(10.))
            .child(value_el);

        if let Some(d) = self.delta
            && d != 0.0
        {
            let up = d > 0.0;
            let sign = if up { "+" } else { "−" };
            let txt = format!("{sign}{}", (self.format)(d.abs()));
            value_row = value_row.child(
                div()
                    .flex_none()
                    .pb(px(3.))
                    .whitespace_nowrap()
                    .font(tnum_font.clone())
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(if up { look.up } else { look.down })
                    .child(txt),
            );
        }

        // Plot canvas: gridlines + series polylines + isolated dots + active guide & dots
        let series_draw: Vec<(Hsla, Vec<Option<f32>>)> = self
            .series
            .iter()
            .enumerate()
            .map(|(si, s)| {
                let ys = vals[si].iter().map(|v| v.map(y_frac)).collect();
                (s.color, ys)
            })
            .collect();
        let st_bounds = state.clone();
        let grid_col = look.grid;
        let guide_col = look.guide;
        let card_bg = look.card;

        let plot_canvas = canvas(
            move |b, _, cx| {
                st_bounds.update(cx, |s, _| s.plot_bounds.set(b));
            },
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                // 3 horizontal 1px gridlines at 0%, 50%, 100%
                for frac in [0.0f32, 0.5, 1.0] {
                    let y = b.origin.y + b.size.height * frac;
                    let mut gb = PathBuilder::stroke(px(1.));
                    gb.move_to(point(b.left(), y));
                    gb.line_to(point(b.right(), y));
                    if let Ok(p) = gb.build() {
                        window.paint_path(p, grid_col);
                    }
                }
                if is_empty {
                    return;
                }

                // Series polylines + isolated points
                for (color, ys) in &series_draw {
                    let mut pb = PathBuilder::stroke(px(2.));
                    let mut has_seg = false;
                    let mut prev_pt = None;
                    for (i, y_opt) in ys.iter().enumerate() {
                        if let Some(yf) = *y_opt {
                            let pt = point(
                                b.origin.x + b.size.width * x_frac(i),
                                b.origin.y + b.size.height * yf,
                            );
                            if prev_pt.is_some() {
                                pb.line_to(pt);
                                has_seg = true;
                            } else {
                                pb.move_to(pt);
                            }
                            prev_pt = Some(pt);
                        } else {
                            prev_pt = None;
                        }
                    }
                    if has_seg && let Ok(p) = pb.build() {
                        window.paint_path(p, *color);
                    }
                    // Round joints and isolated single points
                    for (i, y_opt) in ys.iter().enumerate() {
                        if let Some(yf) = *y_opt {
                            let pt = point(
                                b.origin.x + b.size.width * x_frac(i),
                                b.origin.y + b.size.height * yf,
                            );
                            let prev_none = i == 0 || ys[i - 1].is_none();
                            let next_none = i + 1 >= ys.len() || ys[i + 1].is_none();
                            if prev_none && next_none {
                                paint_circle(pt, px(6.), card_bg, window);
                                paint_circle(pt, px(4.), *color, window);
                            } else {
                                paint_circle(pt, px(1.), *color, window);
                            }
                        }
                    }
                }

                // Active guide line + dots
                if let Some(k) = active_idx {
                    let gx = b.origin.x + b.size.width * x_frac(k);
                    let mut gl = PathBuilder::stroke(px(1.));
                    gl.move_to(point(gx, b.top() - px(4.)));
                    gl.line_to(point(gx, b.bottom()));
                    if let Ok(p) = gl.build() {
                        window.paint_path(p, guide_col);
                    }
                    for (color, ys) in &series_draw {
                        if let Some(yf) = ys.get(k).copied().flatten() {
                            let pt = point(gx, b.origin.y + b.size.height * yf);
                            paint_circle(pt, px(7.), card_bg, window);
                            paint_circle(pt, px(5.), *color, window);
                        }
                    }
                }
            },
        )
        .size_full();

        // Interactive scrub plot wrapper
        let st_move = state.clone();
        let st_down = state.clone();
        let st_leave = state.clone();
        let update_from_x = move |x: Pixels, st: &Entity<ChartState>, cx: &mut App| {
            if count == 0 || is_empty {
                return;
            }
            let b = st.read(cx).plot_bounds.get();
            if b.size.width <= px(0.) {
                return;
            }
            let ratio = ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
            let idx = if count > 1 {
                (ratio * (count - 1) as f32).round() as usize
            } else {
                0
            };
            st.update(cx, |s, cx| {
                if s.hover_index != Some(idx) {
                    s.hover_index = Some(idx);
                    cx.notify();
                }
            });
        };

        let mut plot = div()
            .id(ElementId::from((self.id.clone(), "plot")))
            .role(Role::Group)
            .aria_label(format!("{} chart", self.title))
            .test_support()
            .relative()
            .flex_1()
            .h(PLOT_HEIGHT)
            .when(!is_empty, |d| {
                d.cursor(CursorStyle::Crosshair)
                    .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                        update_from_x(ev.position.x, &st_move, cx);
                    })
                    .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        update_from_x(ev.position.x, &st_down, cx);
                    })
                    .on_hover(move |h, _, cx| {
                        if !*h {
                            st_leave.update(cx, |s, cx| {
                                if s.hover_index.is_some() {
                                    s.hover_index = None;
                                    cx.notify();
                                }
                            });
                        }
                    })
            })
            .child(plot_canvas);

        if is_empty {
            plot = plot.child(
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
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child(self.empty_text),
                    ),
            );
        }

        // Floating tooltip when an index is active (default_index or hover)
        if let Some(k) = active_idx {
            let mut rows: Vec<(SharedString, Hsla, Option<f64>)> = self
                .series
                .iter()
                .enumerate()
                .map(|(si, s)| (s.label.clone(), s.color, vals[si][k]))
                .collect();
            rows.sort_by(|a, b| {
                b.2.unwrap_or(f64::NEG_INFINITY)
                    .partial_cmp(&a.2.unwrap_or(f64::NEG_INFINITY))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            let header = self
                .tooltip_labels
                .as_ref()
                .and_then(|tl| tl.get(k))
                .or_else(|| self.labels.get(k))
                .cloned()
                .unwrap_or_default();

            let mut list = div().flex().flex_col().gap(px(4.));
            for (lbl, col, val_opt) in rows {
                let num_str = val_opt
                    .map(|v| (self.format)(v))
                    .unwrap_or_else(|| "—".into());
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .child(
                            div()
                                .flex_none()
                                .w(px(10.))
                                .h(px(2.))
                                .rounded(px(1.))
                                .bg(col),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(look.label)
                                .child(lbl),
                        )
                        .child(
                            div()
                                .flex_none()
                                .pl(px(16.))
                                .font(tnum_font.clone())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(num_str),
                        ),
                );
            }

            let tip_card = div()
                .min_w(px(176.))
                .pt(px(10.))
                .px(px(12.))
                .pb(px(12.))
                .bg(look.overlay)
                .border_1()
                .border_color(look.line)
                .rounded(look.tip_radius)
                .shadow(look.tip_shadow)
                .child(
                    div()
                        .mb(px(6.))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(header),
                )
                .child(list);

            let frac = x_frac(k);
            let on_left = frac > 0.5;
            let anchor = if on_left {
                div()
                    .absolute()
                    .top(px(-12.))
                    .right(relative(1.0 - frac))
                    .mr(px(14.))
                    .child(tip_card)
            } else {
                div()
                    .absolute()
                    .top(px(-12.))
                    .left(relative(frac))
                    .ml(px(14.))
                    .child(tip_card)
            };
            plot = plot.child(deferred(anchor).with_priority(1));
        }

        // Y-axis column
        let mut yaxis = div()
            .flex_none()
            .w(y_col_w)
            .h(PLOT_HEIGHT + px(18.))
            .my(px(-9.))
            .flex()
            .flex_col()
            .justify_between()
            .items_end()
            .font(tnum_font.clone())
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(look.muted);
        for lbl in y_labels {
            yaxis = yaxis.child(lbl);
        }

        let top_row = div()
            .w_full()
            .h(PLOT_HEIGHT)
            .flex()
            .items_stretch()
            .gap(px(12.))
            .child(yaxis)
            .child(plot);

        // X-axis row (start, middle, end)
        let mut x_indices = Vec::new();
        if count > 0 {
            let mid = ((count as f32 / 2.0 - 0.5).round() as usize).min(count - 1);
            for i in [0, mid, count - 1] {
                if !x_indices.contains(&i) {
                    x_indices.push(i);
                }
            }
        }
        let mut xaxis = div()
            .flex_1()
            .h(px(20.))
            .flex()
            .items_center()
            .justify_between()
            .font(tnum_font)
            .text_size(px(12.))
            .line_height(px(20.))
            .text_color(look.muted);
        for i in x_indices {
            if let Some(lbl) = self.labels.get(i) {
                xaxis = xaxis.child(
                    div()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(lbl.clone()),
                );
            }
        }

        let x_row = div()
            .w_full()
            .h(px(20.))
            .flex()
            .pl(y_col_w + px(12.))
            .child(xaxis);

        let chart_grid = div()
            .mt(if has_delta { px(29.) } else { px(24.) })
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(top_row)
            .child(x_row);

        div()
            .id(self.id)
            .w_full()
            .max_w(MAX_WIDTH)
            .pt(px(20.))
            .px(px(20.))
            .pb(px(18.))
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .rounded(look.card_radius)
            .shadow(look.card_shadow)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .child(self.title),
            )
            .child(value_row)
            .child(chart_grid)
            .when_some(self.footer, |d, f| {
                d.child(
                    div()
                        .mt(px(16.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(f),
                )
            })
    }
}

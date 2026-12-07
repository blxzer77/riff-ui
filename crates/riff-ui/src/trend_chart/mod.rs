//! Trend Chart — standalone line, area, grouped bar, or sparkline chart with
//! current-vs-previous styling, pointer/keyboard scrub, and floating tooltip or
//! compact sparkline tag.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, Corners, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, TextRun, Window, canvas, deferred, div,
    fill, font, linear_color_stop, linear_gradient, point, px, relative, size,
};

use crate::paint::tabular_figures;
use crate::theme::RiffTheme;

use style::{DEFAULT_HEIGHT, Look, NARROW_BP, SPARKLINE_HEIGHT};

/// How `TrendChart` renders its series.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrendChartVariant {
    #[default]
    Line,
    Area,
    Bar,
    Sparkline,
}

/// Which axes `TrendChart` draws around the plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrendChartAxis {
    Both,
    XOnly,
    None,
}

/// One data series on a [`TrendChart`].
#[derive(Clone, Debug)]
pub struct TrendSeries {
    pub label: SharedString,
    pub values: Vec<Option<f64>>,
    pub color: Option<Hsla>,
    pub previous: bool,
}

impl TrendSeries {
    pub fn new(label: impl Into<SharedString>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            label: label.into(),
            values: values
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
            color: None,
            previous: false,
        }
    }

    pub fn from_options(
        label: impl Into<SharedString>,
        values: impl IntoIterator<Item = Option<f64>>,
    ) -> Self {
        Self {
            label: label.into(),
            values: values
                .into_iter()
                .map(|o| o.filter(|v| v.is_finite()))
                .collect(),
            color: None,
            previous: false,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn previous(mut self, previous: bool) -> Self {
        self.previous = previous;
        self
    }
}

type FormatFn = Arc<dyn Fn(f64) -> String + 'static>;
type IndexCb = Arc<dyn Fn(Option<usize>, &mut Window, &mut App) + 'static>;

/// Compact number formatter matching `trend-chart.tsx`'s `c$1`.
pub fn format_trend_compact(n: f64) -> String {
    if !n.is_finite() {
        return "0".to_owned();
    }
    let abs = n.abs();
    let trim1 = |v: f64| -> String {
        let r = (v * 10.0).round() / 10.0;
        let s = format!("{r:.1}");
        s.strip_suffix(".0").unwrap_or(&s).to_owned()
    };
    if abs >= 1e12 {
        if abs >= 1e13 {
            format!("{}T", (n / 1e12).round() as i64)
        } else {
            format!("{}T", trim1(n / 1e12))
        }
    } else if abs >= 1e9 {
        if abs >= 1e10 {
            format!("{}B", (n / 1e9).round() as i64)
        } else {
            format!("{}B", trim1(n / 1e9))
        }
    } else if abs >= 1e6 {
        if abs >= 1e7 {
            format!("{}M", (n / 1e6).round() as i64)
        } else {
            format!("{}M", trim1(n / 1e6))
        }
    } else if abs >= 1e3 {
        if abs >= 1e4 {
            format!("{}k", (n / 1e3).round() as i64)
        } else {
            format!("{}k", trim1(n / 1e3))
        }
    } else if abs > 0.0 && abs < 1.0 {
        let exp = abs.log10().floor() as i32;
        let dec = (1 - exp).max(0) as usize;
        let s = format!("{n:.dec$}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        format!("{}", n.round() as i64)
    }
}

pub(crate) fn nice_ceil(max_val: f64) -> f64 {
    if !max_val.is_finite() || max_val <= 0.0 {
        return 1.0;
    }
    let half = max_val / 2.0;
    let mag = 10f64.powf(half.log10().floor());
    let mult = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0]
        .into_iter()
        .find(|m| m * mag >= half)
        .unwrap_or(10.0);
    mult * mag * 2.0
}

pub(crate) fn nice_zoom_range(min_v: f64, max_v: f64) -> (f64, f64) {
    let span = if (max_v - min_v).abs() > 0.0 {
        max_v - min_v
    } else if max_v.abs() > 0.0 {
        max_v.abs()
    } else {
        1.0
    };
    let mut lo = min_v - span * 0.2;
    let hi = max_v + span * 0.2;
    if min_v >= 0.0 && lo < 0.0 {
        lo = 0.0;
    }
    let half = (hi - lo) / 2.0;
    let mag = 10f64.powf(half.log10().floor());
    for m in [
        1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 15.0, 20.0,
    ] {
        let step = m * mag;
        let base = (lo / step).floor() * step;
        if base + 2.0 * step >= hi {
            return (base, base + 2.0 * step);
        }
    }
    (lo, hi)
}

#[derive(Default)]
struct TrendState {
    hovered: Option<usize>,
    last_idx: usize,
    plot_bounds: Cell<Bounds<Pixels>>,
    root_width: Cell<Pixels>,
    focus: Option<FocusHandle>,
}

/// Standalone trend chart (`line`, `area`, `bar`, or `sparkline`).
#[derive(IntoElement)]
pub struct TrendChart {
    id: ElementId,
    labels: Vec<SharedString>,
    tooltip_labels: Option<Vec<SharedString>>,
    series: Vec<TrendSeries>,
    variant: TrendChartVariant,
    format: FormatFn,
    axis_format: Option<FormatFn>,
    height: Option<Pixels>,
    fill_height: bool,
    axis: Option<TrendChartAxis>,
    tooltip: bool,
    zero: bool,
    index: Option<Option<usize>>,
    default_index: Option<usize>,
    on_index_change: Option<IndexCb>,
    label: SharedString,
    empty_text: SharedString,
}

impl TrendChart {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            labels: Vec::new(),
            tooltip_labels: None,
            series: Vec::new(),
            variant: TrendChartVariant::Line,
            format: Arc::new(format_trend_compact),
            axis_format: None,
            height: None,
            fill_height: false,
            axis: None,
            tooltip: true,
            zero: true,
            index: None,
            default_index: None,
            on_index_change: None,
            label: "Chart".into(),
            empty_text: "No data yet".into(),
        }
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

    pub fn series(mut self, series: impl IntoIterator<Item = TrendSeries>) -> Self {
        self.series = series.into_iter().collect();
        self
    }

    pub fn variant(mut self, variant: TrendChartVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Arc::new(f);
        self
    }

    pub fn axis_format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.axis_format = Some(Arc::new(f));
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height.max(px(16.)));
        self
    }

    /// Stretch the plot vertically to fill its flex/grid parent (at least `height`).
    pub fn fill_height(mut self, fill: bool) -> Self {
        self.fill_height = fill;
        self
    }

    pub fn axis(mut self, axis: TrendChartAxis) -> Self {
        self.axis = Some(axis);
        self
    }

    pub fn tooltip(mut self, tooltip: bool) -> Self {
        self.tooltip = tooltip;
        self
    }

    pub fn zero(mut self, zero: bool) -> Self {
        self.zero = zero;
        self
    }

    pub fn index(mut self, index: Option<usize>) -> Self {
        self.index = Some(index);
        self
    }

    pub fn default_index(mut self, index: usize) -> Self {
        self.default_index = Some(index);
        self
    }

    pub fn on_index_change(
        mut self,
        cb: impl Fn(Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_index_change = Some(Arc::new(cb));
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn empty_text(mut self, empty_text: impl Into<SharedString>) -> Self {
        self.empty_text = empty_text.into();
        self
    }
}

fn paint_circle(center: Point<Pixels>, radius: Pixels, color: Hsla, window: &mut Window) {
    let d = radius * 2.0;
    window.paint_quad(
        fill(
            Bounds {
                origin: point(center.x - radius, center.y - radius),
                size: size(d, d),
            },
            color,
        )
        .corner_radii(radius),
    );
}

fn paint_dashed_polyline(
    pts: &[Point<Pixels>],
    stroke_w: Pixels,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 2 {
        return;
    }
    let cycle = dash + gap;
    let mut phase = 0.0f32;
    for pair in pts.windows(2) {
        let p0 = pair[0];
        let p1 = pair[1];
        let dx = (p1.x - p0.x).as_f32();
        let dy = (p1.y - p0.y).as_f32();
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-3 {
            continue;
        }
        let ux = dx / len;
        let uy = dy / len;
        let mut d = 0.0f32;
        while d < len {
            let in_cycle = phase % cycle;
            if in_cycle < dash {
                let seg_end = (d + (dash - in_cycle)).min(len);
                let mut pb = PathBuilder::stroke(stroke_w);
                pb.move_to(point(p0.x + px(ux * d), p0.y + px(uy * d)));
                pb.line_to(point(p0.x + px(ux * seg_end), p0.y + px(uy * seg_end)));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
                phase += seg_end - d;
                d = seg_end;
            } else {
                let skip = (cycle - in_cycle).min(len - d);
                phase += skip;
                d += skip;
            }
        }
    }
}

impl RenderOnce for TrendChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let is_spark = self.variant == TrendChartVariant::Sparkline;
        let is_bar = self.variant == TrendChartVariant::Bar;
        let is_area = self.variant == TrendChartVariant::Area;
        let resolved_axis = self.axis.unwrap_or(if is_spark {
            TrendChartAxis::None
        } else {
            TrendChartAxis::Both
        });
        let show_y = resolved_axis == TrendChartAxis::Both;
        let show_x = matches!(resolved_axis, TrendChartAxis::Both | TrendChartAxis::XOnly);
        let is_compact_tag = is_spark || (!show_x && !show_y);
        let plot_h = self.height.unwrap_or(if is_spark {
            SPARKLINE_HEIGHT
        } else {
            DEFAULT_HEIGHT
        });
        let count = self.labels.len();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                TrendState {
                    focus: Some(cx.focus_handle()),
                    ..Default::default()
                }
            });
        let (hovered_state, prev_last, root_w, focus) = {
            let s = state.read(cx);
            (
                s.hovered,
                s.last_idx,
                s.root_width.get(),
                s.focus.clone().unwrap_or_else(|| cx.focus_handle()),
            )
        };
        let narrow = root_w > px(0.) && root_w <= NARROW_BP;
        // `.ui-tr` is itself the query container, so CSS `@container` never matches `.ui-tr[data-axis]`.
        let col_gap = px(12.);

        // Resolve series colors & aligned values
        let mut pal_i = 0usize;
        let series_colors: Vec<Hsla> = self
            .series
            .iter()
            .map(|s| {
                if let Some(c) = s.color {
                    c
                } else if s.previous {
                    look.soft
                } else {
                    let c = look.palette[pal_i % look.palette.len()];
                    pal_i += 1;
                    c
                }
            })
            .collect();

        let vals: Vec<Vec<Option<f64>>> = self
            .series
            .iter()
            .map(|s| {
                (0..count)
                    .map(|i| s.values.get(i).copied().flatten().filter(|v| v.is_finite()))
                    .collect()
            })
            .collect();

        let flat: Vec<f64> = vals.iter().flatten().flatten().copied().collect();
        let is_empty = flat.is_empty() || (!is_spark && flat.iter().all(|v| *v == 0.0));

        let pos_max = flat.iter().copied().fold(0.0f64, f64::max);
        let neg_min = flat.iter().copied().fold(0.0f64, f64::min);
        let sym = if pos_max > 0.0 && neg_min < 0.0 {
            nice_ceil(pos_max).max(nice_ceil(-neg_min))
        } else {
            0.0
        };
        let raw_min = flat.iter().copied().fold(f64::INFINITY, f64::min);
        let raw_max = flat.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let (raw_min, raw_max) = if flat.is_empty() {
            (0.0, 1.0)
        } else {
            (raw_min, raw_max)
        };
        let zoomed = if !self.zero && !is_bar && !is_spark && !flat.is_empty() {
            Some(nice_zoom_range(raw_min, raw_max))
        } else {
            None
        };
        let (y_min, y_max) = if let Some((lo, hi)) = zoomed {
            (lo, hi)
        } else {
            let hi = if sym > 0.0 {
                sym
            } else if pos_max > 0.0 || neg_min == 0.0 {
                nice_ceil(pos_max)
            } else {
                0.0
            };
            let lo = if sym > 0.0 {
                -sym
            } else if neg_min < 0.0 {
                -nice_ceil(-neg_min)
            } else {
                0.0
            };
            (lo, hi)
        };
        let y_span = (y_max - y_min).max(1e-9);

        let y_frac = move |v: f64| -> f32 {
            if is_spark {
                if (raw_max - raw_min).abs() < 1e-12 {
                    0.5
                } else {
                    (0.10 + ((raw_max - v) / (raw_max - raw_min)) * 0.80) as f32
                }
            } else {
                ((y_max - v) / y_span) as f32
            }
        };
        let x_frac = move |i: usize| -> f32 {
            if is_bar {
                (i as f32 + 0.5) / count.max(1) as f32
            } else if count > 1 {
                i as f32 / (count - 1) as f32
            } else {
                0.5
            }
        };
        let zero_frac = if is_spark {
            1.0f32
        } else {
            y_frac(0.0).clamp(0.0, 1.0)
        };

        let clamp_idx = |i: Option<usize>| -> Option<usize> {
            if count == 0 {
                None
            } else {
                i.map(|v| v.min(count - 1))
            }
        };
        let controlled = self.index.is_some();
        let active_idx = if is_empty {
            None
        } else if let Some(ctrl) = self.index {
            clamp_idx(ctrl)
        } else {
            clamp_idx(hovered_state.or(self.default_index))
        };
        let shown_idx = active_idx.unwrap_or(prev_last).min(count.saturating_sub(1));

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let axis_fmt = self.axis_format.as_ref().unwrap_or(&self.format);
        let y_labels = if show_y && !is_empty {
            vec![
                axis_fmt(y_max),
                axis_fmt((y_max + y_min) / 2.0),
                axis_fmt(y_min),
            ]
        } else {
            Vec::new()
        };

        let mut y_col_w = px(0.);
        let mut axis_font = tnum_font.clone();
        axis_font.weight = FontWeight::NORMAL;
        for lbl in &y_labels {
            let shaped = window.text_system().shape_line(
                SharedString::from(lbl.clone()),
                px(12.),
                &[TextRun {
                    len: lbl.len(),
                    font: axis_font.clone(),
                    color: look.muted,
                    ..Default::default()
                }],
                None,
            );
            y_col_w = y_col_w.max(px(shaped.width.as_f32().ceil()));
        }

        // Pre-compute draw payloads for canvas
        let draw_series: Vec<(Hsla, bool, Vec<Option<f32>>)> = self
            .series
            .iter()
            .enumerate()
            .map(|(si, s)| {
                let ys = vals[si].iter().map(|v| v.map(y_frac)).collect();
                (series_colors[si], s.previous, ys)
            })
            .collect();
        let draw_grid = !is_spark && (show_x || show_y);
        let draw_zero = !is_spark && y_min < 0.0 && y_max > 0.0;
        let st_bounds = state.clone();
        let grid_col = look.grid;
        let zero_col = look.zero;
        let guide_col = look.guide;
        let card_bg = look.card;

        let plot_canvas = canvas(
            move |b, _, cx| {
                st_bounds.update(cx, |s, _| s.plot_bounds.set(b));
            },
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                if draw_grid {
                    for frac in [0.0f32, 0.5, 1.0] {
                        let y = b.origin.y + b.size.height * frac;
                        let mut gb = PathBuilder::stroke(px(1.));
                        gb.move_to(point(b.left(), y));
                        gb.line_to(point(b.right(), y));
                        if let Ok(p) = gb.build() {
                            window.paint_path(p, grid_col);
                        }
                    }
                }
                if draw_zero {
                    let y = b.origin.y + b.size.height * zero_frac;
                    let mut zb = PathBuilder::stroke(px(1.));
                    zb.move_to(point(b.left(), y));
                    zb.line_to(point(b.right(), y));
                    if let Ok(p) = zb.build() {
                        window.paint_path(p, zero_col);
                    }
                }
                if is_empty {
                    return;
                }

                if is_bar {
                    let s_len = draw_series.len().max(1);
                    let slot_frac = 1.0 / count.max(1) as f32;
                    let fill_ratio = if count > 24 {
                        0.72
                    } else if count > 12 {
                        0.62
                    } else {
                        0.50
                    };
                    let ge_px =
                        (b.size.width.as_f32() * slot_frac * fill_ratio / s_len as f32).min(28.0);
                    let bar_w = (ge_px - 2.0).max(1.0);
                    let zero_y = b.origin.y.as_f32() + b.size.height.as_f32() * zero_frac;

                    for (ti, (col, prev, ys)) in draw_series.iter().enumerate() {
                        for (ni, y_opt) in ys.iter().enumerate() {
                            let Some(yf) = *y_opt else { continue };
                            let y_px = b.origin.y.as_f32() + b.size.height.as_f32() * yf;
                            let neg = y_px > zero_y;
                            let top = y_px.min(zero_y);
                            let h = (zero_y - y_px).abs().max(2.0);
                            let left = b.origin.x.as_f32()
                                + (ni as f32 + 0.5) * slot_frac * b.size.width.as_f32()
                                + (ti as f32 - s_len as f32 / 2.0) * ge_px
                                + 1.0;
                            let dim = active_idx.is_some() && active_idx != Some(ni);
                            let alpha_mul = match (*prev, dim) {
                                (true, true) => 0.12,
                                (true, false) => 0.30,
                                (false, true) => 0.35,
                                (false, false) => 1.0,
                            };
                            let mut c = *col;
                            c.a *= alpha_mul;
                            let corners = if neg {
                                Corners {
                                    top_left: px(2.),
                                    top_right: px(2.),
                                    bottom_right: px(4.),
                                    bottom_left: px(4.),
                                }
                            } else {
                                Corners {
                                    top_left: px(4.),
                                    top_right: px(4.),
                                    bottom_right: px(2.),
                                    bottom_left: px(2.),
                                }
                            };
                            window.paint_quad(
                                fill(
                                    Bounds {
                                        origin: point(px(left), px(top)),
                                        size: size(px(bar_w), px(h)),
                                    },
                                    c,
                                )
                                .corner_radii(corners),
                            );
                        }
                    }
                    return;
                }

                // Line / Area / Sparkline
                let zero_y = b.origin.y + b.size.height * zero_frac;
                if is_area || is_spark {
                    let top_a = if is_spark { 0.16 } else { 0.20 };
                    for (col, prev, ys) in &draw_series {
                        if *prev {
                            continue;
                        }
                        let mut runs: Vec<Vec<Point<Pixels>>> = Vec::new();
                        for (i, y_opt) in ys.iter().enumerate() {
                            if let Some(yf) = *y_opt {
                                if i == 0 || ys[i - 1].is_none() || runs.is_empty() {
                                    runs.push(Vec::new());
                                }
                                let pt = point(
                                    b.origin.x + b.size.width * x_frac(i),
                                    b.origin.y + b.size.height * yf,
                                );
                                runs.last_mut().unwrap().push(pt);
                            }
                        }
                        for run in runs {
                            if run.len() < 2 {
                                continue;
                            }
                            let mut fp = PathBuilder::fill();
                            fp.move_to(run[0]);
                            for pt in &run[1..] {
                                fp.line_to(*pt);
                            }
                            fp.line_to(point(run.last().unwrap().x, zero_y));
                            fp.line_to(point(run[0].x, zero_y));
                            fp.close();
                            if let Ok(path) = fp.build() {
                                let mut c_top = *col;
                                c_top.a *= top_a;
                                let mut c_bot = *col;
                                c_bot.a = 0.0;
                                window.paint_path(
                                    path,
                                    linear_gradient(
                                        180.,
                                        linear_color_stop(c_top, 0.),
                                        linear_color_stop(c_bot, 1.),
                                    ),
                                );
                            }
                        }
                    }
                }

                for (col, prev, ys) in &draw_series {
                    let mut runs: Vec<Vec<Point<Pixels>>> = Vec::new();
                    for (i, y_opt) in ys.iter().enumerate() {
                        if let Some(yf) = *y_opt {
                            if i == 0 || ys[i - 1].is_none() || runs.is_empty() {
                                runs.push(Vec::new());
                            }
                            let pt = point(
                                b.origin.x + b.size.width * x_frac(i),
                                b.origin.y + b.size.height * yf,
                            );
                            runs.last_mut().unwrap().push(pt);
                        }
                    }
                    for run in &runs {
                        if run.len() == 1 {
                            paint_circle(run[0], px(6.), card_bg, window);
                            paint_circle(run[0], px(4.), *col, window);
                        } else if *prev {
                            paint_dashed_polyline(run, px(1.5), 4.0, 4.0, *col, window);
                        } else {
                            let mut pb = PathBuilder::stroke(px(2.));
                            pb.move_to(run[0]);
                            for pt in &run[1..] {
                                pb.line_to(*pt);
                            }
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, *col);
                            }
                            for pt in run {
                                paint_circle(*pt, px(1.), *col, window);
                            }
                        }
                    }
                }

                if let Some(k) = active_idx {
                    let gx = b.origin.x + b.size.width * x_frac(k);
                    if !is_spark {
                        let mut gl = PathBuilder::stroke(px(1.));
                        gl.move_to(point(gx, b.top() - px(4.)));
                        gl.line_to(point(gx, b.bottom()));
                        if let Ok(p) = gl.build() {
                            window.paint_path(p, guide_col);
                        }
                    }
                    for (col, prev, ys) in &draw_series {
                        if let Some(yf) = ys.get(k).copied().flatten() {
                            let pt = point(gx, b.origin.y + b.size.height * yf);
                            let r = if *prev || is_spark { px(4.) } else { px(5.) };
                            paint_circle(pt, r + px(2.), card_bg, window);
                            paint_circle(pt, r, *col, window);
                        }
                    }
                }
            },
        )
        .size_full();

        // Pointer & keyboard handlers
        let st_move = state.clone();
        let st_down = state.clone();
        let st_leave = state.clone();
        let st_key = state.clone();
        let on_change_move = self.on_index_change.clone();
        let on_change_down = self.on_index_change.clone();
        let on_change_leave = self.on_index_change.clone();
        let on_change_key = self.on_index_change.clone();

        let pick_from_x =
            move |x: Pixels, st: &Entity<TrendState>, cx: &mut App| -> Option<usize> {
                if count == 0 || is_empty {
                    return None;
                }
                let b = st.read(cx).plot_bounds.get();
                if b.size.width <= px(0.) {
                    return None;
                }
                let ratio = ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
                let idx = if is_bar {
                    ((ratio * count as f32).floor() as usize).min(count - 1)
                } else if count > 1 {
                    (ratio * (count - 1) as f32).round() as usize
                } else {
                    0
                };
                Some(idx.min(count - 1))
            };

        let mut plot = div()
            .id(ElementId::from((self.id.clone(), "plot")))
            .role(Role::Group)
            .aria_label(if is_empty {
                SharedString::from(format!("{} – {}", self.label, self.empty_text))
            } else {
                SharedString::from(format!(
                    "{} – use the arrow keys to read the values",
                    self.label
                ))
            })
            .test_support()
            .relative()
            .flex_1()
            .min_w_0()
            .when(self.fill_height, |d| d.h_full().min_h(plot_h))
            .when(!self.fill_height, |d| d.h(plot_h))
            .rounded(px(4.))
            .when(!is_empty, |d| {
                d.track_focus(&focus)
                    .cursor(CursorStyle::Crosshair)
                    .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                        let next = pick_from_x(ev.position.x, &st_move, cx);
                        let changed = st_move.update(cx, |s, cx| {
                            if s.hovered != next {
                                if !controlled {
                                    s.hovered = next;
                                }
                                if let Some(i) = next {
                                    s.last_idx = i;
                                }
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if changed && let Some(cb) = &on_change_move {
                            cb(next, window, cx);
                        }
                    })
                    .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                        let next = pick_from_x(ev.position.x, &st_down, cx);
                        let changed = st_down.update(cx, |s, cx| {
                            if s.hovered != next {
                                if !controlled {
                                    s.hovered = next;
                                }
                                if let Some(i) = next {
                                    s.last_idx = i;
                                }
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        });
                        if changed && let Some(cb) = &on_change_down {
                            cb(next, window, cx);
                        }
                    })
                    .on_hover(move |inside, window, cx| {
                        if !*inside {
                            let changed = st_leave.update(cx, |s, cx| {
                                if s.hovered.is_some() {
                                    if !controlled {
                                        s.hovered = None;
                                    }
                                    cx.notify();
                                    true
                                } else {
                                    false
                                }
                            });
                            if changed && let Some(cb) = &on_change_leave {
                                cb(None, window, cx);
                            }
                        }
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let cur = active_idx;
                        let next = match ev.keystroke.key.as_str() {
                            "right" => Some(cur.map(|i| (i + 1).min(count - 1)).unwrap_or(0)),
                            "left" => Some(cur.map(|i| i.saturating_sub(1)).unwrap_or(count - 1)),
                            "home" => Some(0),
                            "end" => Some(count - 1),
                            "escape" => None,
                            _ => return,
                        };
                        if !controlled {
                            st_key.update(cx, |s, cx| {
                                s.hovered = next;
                                if let Some(i) = next {
                                    s.last_idx = i;
                                }
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_change_key {
                            cb(next, window, cx);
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
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(self.empty_text),
                    ),
            );
        }

        // Tooltip or compact sparkline tag
        if self.tooltip
            && let Some(k) = active_idx
        {
            let mut rows: Vec<(usize, SharedString, bool, Hsla, Option<f64>)> = self
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    (
                        i,
                        s.label.clone(),
                        s.previous,
                        series_colors[i],
                        vals[i].get(k).copied().flatten(),
                    )
                })
                .collect();
            rows.sort_by(|a, b| {
                a.2.cmp(&b.2).then_with(|| {
                    b.4.unwrap_or(f64::NEG_INFINITY)
                        .partial_cmp(&a.4.unwrap_or(f64::NEG_INFINITY))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            });

            let date_str = self
                .tooltip_labels
                .as_ref()
                .and_then(|tl| tl.get(k))
                .or_else(|| self.labels.get(k))
                .cloned()
                .unwrap_or_default();

            let frac = x_frac(k);
            let on_left = frac > 0.5;

            if is_compact_tag {
                let primary = rows
                    .iter()
                    .find(|r| !r.2 && r.4.is_some())
                    .or_else(|| rows.iter().find(|r| r.4.is_some()));
                let py_frac = primary
                    .and_then(|r| vals[r.0].get(k).copied().flatten().map(y_frac))
                    .unwrap_or(0.5);

                let tag = div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded_full()
                    .bg(look.chip)
                    .text_color(look.chip_ink)
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .whitespace_nowrap()
                    .when_some(primary.and_then(|r| r.4), |d, v| {
                        d.child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child((self.format)(v)),
                        )
                    })
                    .child(div().opacity(0.66).child(date_str));

                let top_px = plot_h * py_frac - px(11.);
                let anchor = if on_left {
                    div()
                        .absolute()
                        .top(top_px)
                        .right(relative(1.0 - frac))
                        .mr(px(10.))
                        .child(tag)
                } else {
                    div()
                        .absolute()
                        .top(top_px)
                        .left(relative(frac))
                        .ml(px(10.))
                        .child(tag)
                };
                plot = plot.child(deferred(anchor).with_priority(2));
            } else {
                let mut list = div().flex().flex_col().gap(px(4.));
                for (_, lbl, prev, col, val_opt) in rows {
                    let num_str = val_opt
                        .map(|v| (self.format)(v))
                        .unwrap_or_else(|| "—".into());
                    let swatch: AnyElement = if prev {
                        div()
                            .flex_none()
                            .mt(px(9.))
                            .w(px(10.))
                            .h(px(2.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().w(px(2.)).h(px(2.)).rounded_full().bg(col))
                            .child(div().w(px(2.)).h(px(2.)).rounded_full().bg(col))
                            .child(div().w(px(2.)).h(px(2.)).rounded_full().bg(col))
                            .into_any_element()
                    } else {
                        div()
                            .flex_none()
                            .mt(px(9.))
                            .w(px(10.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(col)
                            .into_any_element()
                    };

                    list = list.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .child(swatch)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(64.))
                                    .text_color(look.label)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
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
                    .min_w(if narrow { px(144.) } else { px(168.) })
                    .pt(px(10.))
                    .px(px(12.))
                    .pb(px(12.))
                    .bg(look.pop)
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
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(date_str),
                    )
                    .child(list);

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
                plot = plot.child(deferred(anchor).with_priority(2));
            }
        }

        // Top row: optional Y-axis + plot
        let mut top_row = div()
            .w_full()
            .when(self.fill_height, |d| d.flex_1().min_h(plot_h))
            .when(!self.fill_height, |d| d.h(plot_h))
            .flex()
            .items_stretch();
        if show_y {
            let mut yaxis = div()
                .flex_none()
                .w(y_col_w)
                .h(plot_h + px(18.))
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
            top_row = top_row.gap(col_gap).child(yaxis);
        }
        top_row = top_row.child(plot);

        // X-axis row
        let mut x_row_opt = None;
        if show_x {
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
                .relative()
                .flex_1()
                .h(px(20.))
                .font(tnum_font.clone())
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(look.muted);

            for idx in x_indices {
                let is_mid = idx != 0 && idx != count.saturating_sub(1);
                if narrow && is_mid {
                    continue;
                }
                let Some(lbl) = self.labels.get(idx) else {
                    continue;
                };
                let is_start = !is_bar && count > 1 && idx == 0;
                let is_end = !is_bar && count > 1 && idx == count - 1;
                if is_start {
                    xaxis = xaxis.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .whitespace_nowrap()
                            .child(lbl.clone()),
                    );
                } else if is_end {
                    xaxis = xaxis.child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .whitespace_nowrap()
                            .child(lbl.clone()),
                    );
                } else {
                    let shaped = window.text_system().shape_line(
                        lbl.clone(),
                        px(12.),
                        &[TextRun {
                            len: lbl.len(),
                            font: axis_font.clone(),
                            color: look.muted,
                            ..Default::default()
                        }],
                        None,
                    );
                    let half_w = px(shaped.width.as_f32() * 0.5);
                    xaxis = xaxis.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(relative(x_frac(idx)))
                            .ml(-half_w)
                            .whitespace_nowrap()
                            .child(lbl.clone()),
                    );
                }
            }

            let x_row = div()
                .w_full()
                .h(px(20.))
                .flex()
                .when(show_y, |d| d.pl(y_col_w + col_gap))
                .child(xaxis);
            x_row_opt = Some(x_row);
        }

        // Track container width for responsive breakpoint (`<= 320px`)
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

        let _ = shown_idx;

        div()
            .id(self.id)
            .relative()
            .w_full()
            .when(self.fill_height, |d| d.flex_1().h_full().min_h(plot_h))
            .min_w_0()
            .flex()
            .flex_col()
            .when(show_x, |d| d.gap(px(8.)))
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.ink)
            .child(width_probe)
            .child(top_row)
            .when_some(x_row_opt, |d, xr| d.child(xr))
    }
}

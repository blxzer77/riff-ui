//! Breakdown Chart — stacked bar chart with Measure, Slice, and Segment pickers,
//! hover breakdown tooltip, linked data table, and toggleable segment legend.

mod style;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, TextRun, Window, canvas, deferred, div,
    font, point, px, relative,
};

use crate::paint::{hex, tabular_figures};
use crate::theme::RiffTheme;

use style::{DEFAULT_PALETTE, Look, MAX_WIDTH, PLOT_HEIGHT};

/// One flat data record aggregated by [`BreakdownChart`].
#[derive(Clone, Debug, Default)]
pub struct BreakdownRecord {
    pub dims: BTreeMap<String, String>,
    pub nums: BTreeMap<String, f64>,
}

impl BreakdownRecord {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dim(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.dims.insert(key.into(), value.into());
        self
    }

    pub fn num(mut self, key: impl Into<String>, value: f64) -> Self {
        self.nums.insert(key.into(), value);
        self
    }
}

/// Dimension metadata (ordered values and optional per-value colors).
#[derive(Clone, Debug)]
pub struct BreakdownDimension {
    pub key: SharedString,
    pub label: SharedString,
    pub values: Vec<SharedString>,
    pub colors: BTreeMap<String, Hsla>,
}

impl BreakdownDimension {
    pub fn new(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            values: values.into_iter().map(Into::into).collect(),
            colors: BTreeMap::new(),
        }
    }

    pub fn color(mut self, value: impl Into<String>, color: Hsla) -> Self {
        self.colors.insert(value.into(), color);
        self
    }
}

/// Measure definition: counts matching records when `field` is `None`, or sums `field`.
#[derive(Clone, Debug)]
pub struct BreakdownMeasure {
    pub key: SharedString,
    pub label: SharedString,
    pub unit: SharedString,
    pub field: Option<SharedString>,
}

impl BreakdownMeasure {
    pub fn count(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        unit: impl Into<SharedString>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            unit: unit.into(),
            field: None,
        }
    }

    pub fn sum(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        unit: impl Into<SharedString>,
        field: impl Into<SharedString>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            unit: unit.into(),
            field: Some(field.into()),
        }
    }
}

pub(crate) fn nice_ceil_5(max_val: f64) -> f64 {
    if !max_val.is_finite() || max_val <= 0.0 {
        return 5.0;
    }
    let step = max_val / 5.0;
    let mag = 10f64.powf(step.log10().floor());
    let mult = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .find(|m| m * mag >= step)
        .unwrap_or(10.0);
    mult * mag * 5.0
}

fn format_commas(n: f64) -> String {
    let rounded = (n * 10.0).round() / 10.0;
    let neg = rounded < 0.0;
    let abs = rounded.abs();
    let whole = abs.trunc() as u64;
    let frac = ((abs - whole as f64) * 10.0).round() as u64;
    let (whole, frac) = if frac >= 10 {
        (whole + 1, 0)
    } else {
        (whole, frac)
    };
    let digits = whole.to_string();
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
    if frac > 0 {
        out.push('.');
        out.push(char::from(b'0' + frac as u8));
    }
    out
}

pub(crate) fn format_bc_value(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    if v > 0.0 && v < 0.05 {
        return "<0.1".to_owned();
    }
    format_commas(v)
}

pub(crate) fn format_bc_tick(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    let abs = v.abs();
    let trim1 = |x: f64| -> String {
        let s = format!("{x:.1}");
        s.strip_suffix(".0").unwrap_or(&s).to_owned()
    };
    if abs >= 1e9 {
        format!("{}B", trim1(v / 1e9))
    } else if abs >= 1e6 {
        format!("{}M", trim1(v / 1e6))
    } else if abs >= 1e3 {
        format!("{}K", trim1(v / 1e3))
    } else {
        trim1(v)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenMenu {
    Measure,
    Slice,
    Segment,
}

struct ChartState {
    measure: SharedString,
    slice: SharedString,
    segment: SharedString,
    hidden: BTreeSet<String>,
    active_col: Option<String>,
    open_menu: Option<OpenMenu>,
}

/// Interactive stacked bar breakdown chart with linked table and segment legend.
#[derive(IntoElement)]
pub struct BreakdownChart {
    id: ElementId,
    title: SharedString,
    records: Vec<BreakdownRecord>,
    dimensions: Vec<BreakdownDimension>,
    measures: Vec<BreakdownMeasure>,
    default_measure: Option<SharedString>,
    default_slice: Option<SharedString>,
    default_segment: Option<SharedString>,
}

impl BreakdownChart {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: "Workload".into(),
            records: Vec::new(),
            dimensions: Vec::new(),
            measures: Vec::new(),
            default_measure: None,
            default_slice: None,
            default_segment: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn records(mut self, records: impl IntoIterator<Item = BreakdownRecord>) -> Self {
        self.records = records.into_iter().collect();
        self
    }

    pub fn dimensions(mut self, dims: impl IntoIterator<Item = BreakdownDimension>) -> Self {
        self.dimensions = dims.into_iter().collect();
        self
    }

    pub fn measures(mut self, measures: impl IntoIterator<Item = BreakdownMeasure>) -> Self {
        self.measures = measures.into_iter().collect();
        self
    }

    pub fn default_measure(mut self, key: impl Into<SharedString>) -> Self {
        self.default_measure = Some(key.into());
        self
    }

    pub fn default_slice(mut self, key: impl Into<SharedString>) -> Self {
        self.default_slice = Some(key.into());
        self
    }

    pub fn default_segment(mut self, key: impl Into<SharedString>) -> Self {
        self.default_segment = Some(key.into());
        self
    }
}

fn chevron_icon(color: Hsla, rotated: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        let yy = if rotated { 16.0 - y } else { y };
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (yy / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(pt(4.5, 6.25));
                    pb.line_to(pt(8.0, 9.75));
                    pb.line_to(pt(11.5, 6.25));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(pt(3.5, 8.5));
                    pb.line_to(pt(6.5, 11.5));
                    pb.line_to(pt(12.5, 4.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn paint_dashed_hline(
    left: Pixels,
    right: Pixels,
    y: Pixels,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut Window,
) {
    let mut x = left.as_f32();
    let end = right.as_f32();
    while x < end {
        let seg_end = (x + dash).min(end);
        let mut pb = PathBuilder::stroke(px(1.));
        pb.move_to(point(px(x), y));
        pb.line_to(point(px(seg_end), y));
        if let Ok(p) = pb.build() {
            window.paint_path(p, color);
        }
        x += dash + gap;
    }
}

impl RenderOnce for BreakdownChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        if self.measures.is_empty() || self.dimensions.is_empty() {
            return div().id(self.id);
        }

        let init_m = self
            .default_measure
            .clone()
            .unwrap_or_else(|| self.measures[0].key.clone());
        let init_s = self
            .default_slice
            .clone()
            .unwrap_or_else(|| self.dimensions[0].key.clone());
        let init_g = self.default_segment.clone().unwrap_or_else(|| {
            self.dimensions
                .get(1)
                .map(|d| d.key.clone())
                .unwrap_or_else(|| "none".into())
        });

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                ChartState {
                    measure: init_m,
                    slice: init_s,
                    segment: init_g,
                    hidden: BTreeSet::new(),
                    active_col: None,
                    open_menu: None,
                }
            });
        let (cur_m, cur_s, cur_g, hidden, active_col, open_menu) = {
            let st = state.read(cx);
            (
                st.measure.clone(),
                st.slice.clone(),
                st.segment.clone(),
                st.hidden.clone(),
                st.active_col.clone(),
                st.open_menu,
            )
        };

        let measure = self
            .measures
            .iter()
            .find(|m| m.key == cur_m)
            .unwrap_or(&self.measures[0]);
        let slice_dim = self
            .dimensions
            .iter()
            .find(|d| d.key == cur_s)
            .unwrap_or(&self.dimensions[0]);
        let seg_dim = if cur_g.as_ref() == "none" {
            None
        } else {
            self.dimensions
                .iter()
                .find(|d| d.key == cur_g && d.key != slice_dim.key)
        };

        let seg_values: Vec<SharedString> = match seg_dim {
            Some(sd) => sd.values.clone(),
            None => vec!["All".into()],
        };
        let seg_color = |val: &str, idx: usize| -> Hsla {
            if let Some(sd) = seg_dim {
                sd.colors
                    .get(val)
                    .copied()
                    .unwrap_or_else(|| hex(DEFAULT_PALETTE[idx % DEFAULT_PALETTE.len()]))
            } else {
                hex(0x4fb0fe)
            }
        };

        // Aggregate records into rows
        struct RowAgg {
            value: SharedString,
            cells: Vec<f64>,
            total: f64,
        }
        let rows: Vec<RowAgg> = slice_dim
            .values
            .iter()
            .map(|sv| {
                let mut cells = vec![0.0f64; seg_values.len()];
                for rec in &self.records {
                    if rec.dims.get(slice_dim.key.as_ref()).map(String::as_str) != Some(sv.as_ref())
                    {
                        continue;
                    }
                    let seg_k = match seg_dim {
                        Some(sd) => rec
                            .dims
                            .get(sd.key.as_ref())
                            .map(String::as_str)
                            .unwrap_or(""),
                        None => "All",
                    };
                    if let Some(pos) = seg_values.iter().position(|x| x.as_ref() == seg_k) {
                        let add = match &measure.field {
                            Some(f) => rec
                                .nums
                                .get(f.as_ref())
                                .copied()
                                .filter(|v| v.is_finite())
                                .unwrap_or(0.0),
                            None => 1.0,
                        };
                        cells[pos] += add;
                    }
                }
                let total = seg_values
                    .iter()
                    .enumerate()
                    .filter(|(_, sv_name)| !hidden.contains(sv_name.as_ref()))
                    .map(|(i, _)| cells[i])
                    .sum();
                RowAgg {
                    value: sv.clone(),
                    cells,
                    total,
                }
            })
            .collect();

        let grand_total: f64 = rows.iter().map(|r| r.total).sum();
        let max_bar = rows.iter().map(|r| r.total).fold(0.0f64, f64::max);
        let ceil = nice_ceil_5(max_bar);
        let ticks: [f64; 6] = [5, 4, 3, 2, 1, 0].map(|i| (ceil / 5.0) * i as f64);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Tray header
        let head = div()
            .pt(px(11.))
            .px(px(18.))
            .pb(px(10.))
            .flex()
            .items_end()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_end()
                    .gap(px(4.))
                    .font(tnum_font.clone())
                    .line_height(px(20.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(20.))
                            .text_color(look.ink)
                            .child(format_bc_value(grand_total)),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .text_color(look.muted)
                            .child(measure.unit.clone()),
                    ),
            );

        // Helper for the 3 select controls
        let build_select = |which: OpenMenu,
                            label: &'static str,
                            current_key: SharedString,
                            options: Vec<(SharedString, SharedString)>|
         -> AnyElement {
            let is_open = open_menu == Some(which);
            let cur_lbl = options
                .iter()
                .find(|(k, _)| *k == current_key)
                .map(|(_, l)| l.clone())
                .unwrap_or_else(|| current_key.clone());

            let st_btn = state.clone();
            let surf_hov = look.surface_hover;
            let btn = div()
                .id(ElementId::from((self.id.clone(), format!("sel-{label}"))))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{label}: {cur_lbl}")))
                .test_support()
                .w_full()
                .h(px(34.))
                .pl(px(12.))
                .pr(px(10.))
                .rounded(look.select_radius)
                .bg(look.card)
                .shadow(look.btn_shadow.clone())
                .hover(move |s| s.bg(surf_hov))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_btn.update(cx, |s, cx| {
                        s.open_menu = if s.open_menu == Some(which) {
                            None
                        } else {
                            Some(which)
                        };
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(cur_lbl),
                )
                .child(chevron_icon(look.muted, is_open));

            let mut wrap = div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child(label),
                )
                .child(btn);

            if is_open {
                let mut menu = div()
                    .w_full()
                    .p(px(4.))
                    .rounded(look.menu_radius)
                    .bg(look.overlay)
                    .shadow(look.pop_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(2.));

                for (opt_k, opt_l) in options {
                    let selected = opt_k == current_key;
                    let st_opt = state.clone();
                    let opt_hov = look.option_hover;
                    let k_move = opt_k.clone();
                    menu = menu.child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("opt-{label}-{opt_k}"),
                            )))
                            .role(Role::MenuItem)
                            .aria_label(opt_l.clone())
                            .test_support()
                            .w_full()
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(look.chip_radius)
                            .hover(move |s| s.bg(opt_hov))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .when(selected, |d| {
                                d.font_weight(FontWeight::MEDIUM)
                                    .text_color(look.accent_ink)
                            })
                            .when(!selected, |d| d.text_color(look.ink))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_opt.update(cx, |s, cx| {
                                    match which {
                                        OpenMenu::Measure => s.measure = k_move.clone(),
                                        OpenMenu::Slice => {
                                            s.slice = k_move.clone();
                                            if s.segment == k_move {
                                                s.segment = "none".into();
                                                s.hidden.clear();
                                            }
                                        }
                                        OpenMenu::Segment => {
                                            if s.segment != k_move {
                                                s.segment = k_move.clone();
                                                s.hidden.clear();
                                            }
                                        }
                                    }
                                    s.open_menu = None;
                                    cx.notify();
                                });
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(opt_l),
                            )
                            .when(selected, |d| d.child(check_icon(look.accent_ink))),
                    );
                }

                wrap = wrap.child(
                    deferred(div().absolute().top(px(62.)).left_0().right_0().child(menu))
                        .with_priority(3),
                );
            }

            wrap.into_any_element()
        };

        let measure_opts: Vec<_> = self
            .measures
            .iter()
            .map(|m| (m.key.clone(), m.label.clone()))
            .collect();
        let dim_opts: Vec<_> = self
            .dimensions
            .iter()
            .map(|d| (d.key.clone(), d.label.clone()))
            .collect();
        let mut seg_opts = vec![(SharedString::from("none"), SharedString::from("None"))];
        for (k, l) in &dim_opts {
            if *k != slice_dim.key {
                seg_opts.push((k.clone(), l.clone()));
            }
        }

        let controls = div()
            .pt(px(16.))
            .px(px(18.))
            .pb(px(4.))
            .flex()
            .gap(px(10.))
            .child(build_select(
                OpenMenu::Measure,
                "Measure",
                measure.key.clone(),
                measure_opts,
            ))
            .child(build_select(
                OpenMenu::Slice,
                "Slice",
                slice_dim.key.clone(),
                dim_opts,
            ))
            .child(build_select(
                OpenMenu::Segment,
                "Segment",
                seg_dim
                    .map(|d| d.key.clone())
                    .unwrap_or_else(|| "none".into()),
                seg_opts,
            ));

        // Plot: dashed gridlines + right ticks + stacked bars + hover tooltip
        let grid_col = look.grid;
        let zero_col = look.zero;
        let grid_canvas = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                for i in 0..6 {
                    let y = b.origin.y + b.size.height * (i as f32 / 5.0);
                    if i == 5 {
                        let mut pb = PathBuilder::stroke(px(1.));
                        pb.move_to(point(b.left(), y));
                        pb.line_to(point(b.right(), y));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, zero_col);
                        }
                    } else {
                        paint_dashed_hline(b.left(), b.right(), y, 3.0, 3.0, grid_col, window);
                    }
                }
            },
        )
        .absolute()
        .inset_0();

        let mut bars_row = div().absolute().inset_0().flex().gap(px(4.));

        for row in &rows {
            let is_active = active_col.as_deref() == Some(row.value.as_ref());
            let is_dim = active_col.is_some() && !is_active;
            let bar_frac = (row.total.max(0.0) / ceil).clamp(0.0, 1.0) as f32;
            let bar_h = PLOT_HEIGHT * bar_frac;

            let mut stack = div()
                .relative()
                .w(px(10.))
                .h(bar_h)
                .overflow_hidden()
                .flex()
                .flex_col_reverse()
                .gap(px(1.));

            for (si, sv) in seg_values.iter().enumerate() {
                if hidden.contains(sv.as_ref()) || row.cells[si] <= 0.0 {
                    continue;
                }
                stack = stack.child(
                    div()
                        .w_full()
                        .flex_grow(row.cells[si] as f32)
                        .flex_basis(px(0.))
                        .min_h(px(2.))
                        .bg(seg_color(sv.as_ref(), si)),
                );
            }

            let st_h = state.clone();
            let val_h = row.value.to_string();
            bars_row = bars_row.child(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("bar-{}", row.value),
                    )))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!(
                        "{}: {} {}",
                        row.value,
                        format_bc_value(row.total),
                        measure.unit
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
                    .when(is_dim, |d| d.opacity(0.38))
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            if *h {
                                s.active_col = Some(val_h.clone());
                            } else if s.active_col.as_deref() == Some(val_h.as_str()) {
                                s.active_col = None;
                            }
                            cx.notify();
                        });
                    })
                    .when(is_active, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom(bar_h)
                                .w(px(10.))
                                .bg(look.rest),
                        )
                    })
                    .child(stack),
            );
        }

        let mut plot = div()
            .relative()
            .h(PLOT_HEIGHT)
            .mr(px(30.))
            .child(grid_canvas)
            .child(bars_row);

        for (i, tick) in ticks.iter().enumerate() {
            let y_px = PLOT_HEIGHT * (i as f32 / 5.0) - px(8.);
            plot = plot.child(
                div()
                    .absolute()
                    .right(px(-30.))
                    .top(y_px)
                    .w(px(26.))
                    .flex()
                    .justify_end()
                    .font(tnum_font.clone())
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(format_bc_tick(*tick)),
            );
        }

        // Hover tooltip
        if let Some(act_idx) = active_col
            .as_deref()
            .and_then(|v| rows.iter().position(|r| r.value.as_ref() == v))
        {
            let act_row = &rows[act_idx];
            let frac = (act_idx as f32 + 0.5) / rows.len().max(1) as f32;
            let on_left = frac > 0.5;

            let mut tip = div()
                .min_w(px(150.))
                .max_w(px(260.))
                .pt(px(9.))
                .px(px(11.))
                .pb(px(10.))
                .rounded(look.menu_radius)
                .bg(look.overlay)
                .shadow(look.pop_shadow.clone())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(14.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(20.))
                        .text_color(look.ink)
                        .child(act_row.value.clone())
                        .child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format_bc_value(act_row.total)),
                        ),
                );

            if seg_dim.is_some() {
                let mut entries: Vec<(usize, &SharedString, f64)> = seg_values
                    .iter()
                    .enumerate()
                    .filter(|(i, sv)| !hidden.contains(sv.as_ref()) && act_row.cells[*i] > 0.0)
                    .map(|(i, sv)| (i, sv, act_row.cells[i]))
                    .collect();
                entries.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

                let mut ul = div()
                    .mt(px(6.))
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(look.line)
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                for (si, sv, val) in entries {
                    ul = ul.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.text)
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(8.))
                                    .h(px(8.))
                                    .rounded(px(2.))
                                    .bg(seg_color(sv.as_ref(), si)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(sv.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .child(format_bc_value(val)),
                            ),
                    );
                }
                tip = tip.child(ul);
            }

            let anchor = if on_left {
                div()
                    .absolute()
                    .top_0()
                    .right(relative(1.0 - frac))
                    .mr(px(22.))
                    .child(tip)
            } else {
                div()
                    .absolute()
                    .top_0()
                    .left(relative(frac))
                    .ml(px(22.))
                    .child(tip)
            };
            plot = plot.child(deferred(anchor).with_priority(2));
        }

        // X-axis
        let mut xaxis = div().mt(px(8.)).mr(px(30.)).flex().gap(px(4.));
        for row in &rows {
            let is_active = active_col.as_deref() == Some(row.value.as_ref());
            let cell: AnyElement = if is_active {
                div()
                    .h(px(24.))
                    .pl(px(7.))
                    .pr(px(10.))
                    .rounded_full()
                    .bg(look.overlay)
                    .shadow(look.pill_shadow.clone())
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .child(row.value.clone())
                    .into_any_element()
            } else {
                div()
                    .max_w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.))
                    .text_color(look.muted)
                    .child(row.value.clone())
                    .into_any_element()
            };
            xaxis = xaxis.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(cell),
            );
        }

        let chart_sec = div()
            .pt(px(22.))
            .px(px(18.))
            .pb(px(12.))
            .child(plot)
            .child(xaxis);

        // Linked table: measure intrinsic column widths so columns align neatly like CSS table
        let mut cell_font = tnum_font.clone();
        cell_font.weight = FontWeight::NORMAL;
        let mut med_font = tnum_font.clone();
        med_font.weight = FontWeight::MEDIUM;
        let measure_w = |s: &str, f: &gpui_kit::Font, w: &mut Window| -> f32 {
            w.text_system()
                .shape_line(
                    SharedString::from(s.to_owned()),
                    px(13.),
                    &[TextRun {
                        len: s.len(),
                        font: f.clone(),
                        color: look.text,
                        ..Default::default()
                    }],
                    None,
                )
                .width
                .as_f32()
                .ceil()
        };

        let mut col_w0 = measure_w(slice_dim.label.as_ref(), &med_font, window);
        for row in &rows {
            col_w0 = col_w0.max(measure_w(row.value.as_ref(), &med_font, window));
        }
        col_w0 += 28.0;

        let mut col_w1 = measure_w(measure.label.as_ref(), &med_font, window);
        for row in &rows {
            col_w1 = col_w1.max(measure_w(&format_bc_value(row.total), &cell_font, window));
        }
        col_w1 += 28.0;

        let seg_col_ws: Vec<f32> = if seg_dim.is_some() {
            seg_values
                .iter()
                .enumerate()
                .map(|(si, sv)| {
                    let mut w = measure_w(sv.as_ref(), &med_font, window) + 16.0;
                    for row in &rows {
                        w = w.max(measure_w(
                            &format_bc_value(row.cells[si]),
                            &cell_font,
                            window,
                        ));
                    }
                    w + 28.0
                })
                .collect()
        } else {
            Vec::new()
        };
        let total_table_w: f32 = col_w0 + col_w1 + seg_col_ws.iter().sum::<f32>();

        let mut table_head = div()
            .w_full()
            .min_w(px(total_table_w))
            .h(px(38.))
            .bg(look.head_bg)
            .flex()
            .items_center()
            .font(tnum_font.clone())
            .text_size(px(13.))
            .line_height(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.muted)
            .child(
                div()
                    .flex_grow(col_w0)
                    .flex_basis(px(col_w0))
                    .min_w(px(col_w0))
                    .px(px(14.))
                    .whitespace_nowrap()
                    .child(slice_dim.label.clone()),
            )
            .child(
                div()
                    .flex_grow(col_w1)
                    .flex_basis(px(col_w1))
                    .min_w(px(col_w1))
                    .px(px(14.))
                    .flex()
                    .justify_end()
                    .whitespace_nowrap()
                    .child(measure.label.clone()),
            );

        if seg_dim.is_some() {
            for (si, sv) in seg_values.iter().enumerate() {
                let is_hid = hidden.contains(sv.as_ref());
                table_head = table_head.child(
                    div()
                        .flex_grow(seg_col_ws[si])
                        .flex_basis(px(seg_col_ws[si]))
                        .min_w(px(seg_col_ws[si]))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.))
                        .when(is_hid, |d| d.opacity(0.35))
                        .child(
                            div()
                                .flex_none()
                                .w(px(8.))
                                .h(px(8.))
                                .rounded(px(2.))
                                .bg(seg_color(sv.as_ref(), si)),
                        )
                        .child(div().whitespace_nowrap().child(sv.clone())),
                );
            }
        }

        let mut table = div()
            .w_full()
            .min_w(px(total_table_w))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .child(table_head);

        for row in &rows {
            let is_active = active_col.as_deref() == Some(row.value.as_ref());
            let st_r = state.clone();
            let val_r = row.value.to_string();

            let mut tr = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("row-{}", row.value),
                )))
                .w_full()
                .min_w(px(total_table_w))
                .h(px(38.))
                .border_t_1()
                .border_color(look.line)
                .when(is_active, |d| d.bg(look.row_active))
                .flex()
                .items_center()
                .font(tnum_font.clone())
                .text_size(px(13.))
                .line_height(px(18.))
                .on_hover(move |h, _, cx| {
                    st_r.update(cx, |s, cx| {
                        if *h {
                            s.active_col = Some(val_r.clone());
                        } else if s.active_col.as_deref() == Some(val_r.as_str()) {
                            s.active_col = None;
                        }
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .flex_grow(col_w0)
                        .flex_basis(px(col_w0))
                        .min_w(px(col_w0))
                        .px(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .child(row.value.clone()),
                )
                .child(
                    div()
                        .flex_grow(col_w1)
                        .flex_basis(px(col_w1))
                        .min_w(px(col_w1))
                        .px(px(14.))
                        .flex()
                        .justify_end()
                        .text_color(look.text)
                        .whitespace_nowrap()
                        .child(format_bc_value(row.total)),
                );

            if seg_dim.is_some() {
                for (si, sv) in seg_values.iter().enumerate() {
                    let is_hid = hidden.contains(sv.as_ref());
                    tr = tr.child(
                        div()
                            .flex_grow(seg_col_ws[si])
                            .flex_basis(px(seg_col_ws[si]))
                            .min_w(px(seg_col_ws[si]))
                            .px(px(14.))
                            .flex()
                            .justify_end()
                            .text_color(look.text)
                            .when(is_hid, |d| d.opacity(0.35))
                            .whitespace_nowrap()
                            .child(format_bc_value(row.cells[si])),
                    );
                }
            }
            table = table.child(tr);
        }

        let table_wrap = div()
            .id(ElementId::from((self.id.clone(), "table-wrap")))
            .w_full()
            .overflow_x_scroll()
            .child(table);

        let card = div()
            .w_full()
            .bg(look.card)
            .border_1()
            .border_color(look.border)
            .rounded(look.card_radius)
            .shadow(look.card_shadow)
            .overflow_hidden()
            .child(controls)
            .child(chart_sec)
            .child(table_wrap);

        // Footer legend chips + Show all reset
        let mut foot = div()
            .min_h(px(44.))
            .pt(px(6.))
            .px(px(10.))
            .pb(px(7.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.));

        if seg_dim.is_some() {
            let total_segs = seg_values.len();
            let mut legend = div().flex().flex_wrap().gap(px(2.)).min_w_0();
            for (si, sv) in seg_values.iter().enumerate() {
                let is_hid = hidden.contains(sv.as_ref());
                let st_t = state.clone();
                let key_s = sv.to_string();
                let wash = look.wash;

                legend = legend.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("chip-{sv}"))))
                        .role(Role::Button)
                        .aria_label(sv.clone())
                        .test_support()
                        .h(px(28.))
                        .px(px(9.))
                        .rounded(look.chip_radius)
                        .hover(move |s| s.bg(wash))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .text_color(look.text)
                        .when(is_hid, |d| d.opacity(0.45).line_through())
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_t.update(cx, |s, cx| {
                                if s.hidden.contains(&key_s) {
                                    s.hidden.remove(&key_s);
                                } else if s.hidden.len() + 1 < total_segs {
                                    s.hidden.insert(key_s.clone());
                                }
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(px(8.))
                                .h(px(8.))
                                .rounded(px(2.))
                                .bg(seg_color(sv.as_ref(), si)),
                        )
                        .child(div().whitespace_nowrap().child(sv.clone())),
                );
            }
            foot = foot.child(legend);
        } else {
            foot = foot.child(
                div()
                    .pl(px(8.))
                    .text_size(px(12.5))
                    .text_color(look.muted)
                    .child("Pick a segment to split the bars"),
            );
        }

        if !hidden.is_empty() {
            let st_reset = state.clone();
            let awash = look.accent_wash;
            foot = foot.child(
                div()
                    .id(ElementId::from((self.id.clone(), "reset")))
                    .role(Role::Button)
                    .aria_label("Show all")
                    .test_support()
                    .flex_none()
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(look.chip_radius)
                    .hover(move |s| s.bg(awash))
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.accent_ink)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_reset.update(cx, |s, cx| {
                            s.hidden.clear();
                            cx.notify();
                        });
                    })
                    .child("Show all"),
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
            .child(foot)
    }
}

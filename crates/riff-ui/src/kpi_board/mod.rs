//! KPI Board — executive dashboard top row composing three trend [`StatCard`]s,
//! a wide period-comparison overview chart with segment picker, and a product focus card.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, canvas, deferred, div, font, point,
    px,
};

use crate::paint::{tabular_figures, tracked_font_text_el};
use crate::stat_card::StatCard;
use crate::theme::RiffTheme;
use crate::trend_chart::{TrendChart, TrendChartAxis, TrendChartVariant, TrendSeries};

use style::{Look, MEDIUM_BP, NARROW_BP};

/// Whether a stat in [`KpiBoard`] represents currency or a plain integer count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KpiStatKind {
    #[default]
    Count,
    Money,
}

/// One headline KPI card in the top row of [`KpiBoard`].
#[derive(Clone, Debug)]
pub struct KpiStatItem {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: KpiStatKind,
    pub labels: Vec<SharedString>,
    pub values: Vec<Option<f64>>,
    pub previous: f64,
    pub lower_is_better: bool,
}

impl KpiStatItem {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kind: KpiStatKind,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
        values: impl IntoIterator<Item = f64>,
        previous: f64,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            labels: labels.into_iter().map(Into::into).collect(),
            values: values
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
            previous,
            lower_is_better: false,
        }
    }

    pub fn lower_is_better(mut self, lower: bool) -> Self {
        self.lower_is_better = lower;
        self
    }
}

/// One comparison pair (`current` vs `previous` series) in [`KpiOverview`].
#[derive(Clone, Debug)]
pub struct KpiOverviewSeries {
    pub current: Vec<Option<f64>>,
    pub previous: Vec<Option<f64>>,
}

impl KpiOverviewSeries {
    pub fn new(
        current: impl IntoIterator<Item = f64>,
        previous: impl IntoIterator<Item = f64>,
    ) -> Self {
        Self {
            current: current
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
            previous: previous
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
        }
    }
}

/// Wide comparison overview card data in [`KpiBoard`].
#[derive(Clone, Debug)]
pub struct KpiOverview {
    pub title: SharedString,
    pub labels: Vec<SharedString>,
    pub current: Vec<Option<f64>>,
    pub previous: Vec<Option<f64>>,
    pub segments: BTreeMap<String, KpiOverviewSeries>,
}

impl KpiOverview {
    pub fn new(
        title: impl Into<SharedString>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
        current: impl IntoIterator<Item = f64>,
        previous: impl IntoIterator<Item = f64>,
    ) -> Self {
        Self {
            title: title.into(),
            labels: labels.into_iter().map(Into::into).collect(),
            current: current
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
            previous: previous
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
            segments: BTreeMap::new(),
        }
    }

    pub fn segment(mut self, id: impl Into<String>, series: KpiOverviewSeries) -> Self {
        self.segments.insert(id.into(), series);
        self
    }
}

/// Product / plan focus card data in [`KpiBoard`].
#[derive(Clone, Debug)]
pub struct KpiFocus {
    pub title: SharedString,
    pub note: Option<SharedString>,
    pub metric: SharedString,
    pub unit: Option<SharedString>,
    pub unit_one: Option<SharedString>,
    pub labels: Vec<SharedString>,
    pub values: Vec<Option<f64>>,
    pub previous: f64,
}

impl KpiFocus {
    pub fn new(
        title: impl Into<SharedString>,
        metric: impl Into<SharedString>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
        values: impl IntoIterator<Item = f64>,
        previous: f64,
    ) -> Self {
        Self {
            title: title.into(),
            note: None,
            metric: metric.into(),
            unit: None,
            unit_one: None,
            labels: labels.into_iter().map(Into::into).collect(),
            values: values
                .into_iter()
                .map(|v| v.is_finite().then_some(v))
                .collect(),
            previous,
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn unit_one(mut self, unit_one: impl Into<SharedString>) -> Self {
        self.unit_one = Some(unit_one.into());
        self
    }
}

/// Complete data snapshot for one date range in [`KpiBoard`].
#[derive(Clone, Debug)]
pub struct KpiBoardData {
    pub stats: Vec<KpiStatItem>,
    pub overview: KpiOverview,
    pub focus: KpiFocus,
}

/// Option in the range or segment picker.
#[derive(Clone, Debug)]
pub struct KpiOption {
    pub id: SharedString,
    pub label: SharedString,
}

impl KpiOption {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

type MoneyFormatFn = Arc<dyn Fn(f64) -> String + 'static>;
type StringCb = Arc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
type ActionCb = Arc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Button spec for `setup` or `action` on the focus card.
#[derive(Clone)]
pub struct KpiAction {
    pub label: SharedString,
    pub on_click: ActionCb,
}

impl KpiAction {
    pub fn new(
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            on_click: Arc::new(on_click),
        }
    }
}

fn sum_opts(vals: &[Option<f64>]) -> f64 {
    vals.iter().flatten().filter(|v| v.is_finite()).sum()
}

fn pct_change(cur: f64, prev: f64) -> Option<f64> {
    if prev != 0.0 && prev.is_finite() {
        Some(((cur - prev) / prev) * 100.0)
    } else {
        None
    }
}

fn format_commas_i64(n: i64) -> String {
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

pub(crate) fn format_kb_count(v: f64) -> String {
    if !v.is_finite() {
        return "—".to_owned();
    }
    format_commas_i64(v.round() as i64)
}

/// Default currency formatter matching `kpi-board.tsx`'s `c`.
pub fn format_kb_money(v: f64) -> String {
    if !v.is_finite() {
        return "—".to_owned();
    }
    let sign = if v < 0.0 { "−" } else { "" };
    let abs = v.abs();
    if abs < 10_000.0 {
        let cents = (abs * 100.0).round() as u64;
        let whole = (cents / 100) as i64;
        let rem = cents % 100;
        format!("{sign}${}.{rem:02}", format_commas_i64(whole))
    } else {
        format!("{sign}${}", format_commas_i64(abs.round() as i64))
    }
}

pub(crate) fn singularize_unit(unit: &str) -> String {
    let lower = unit.to_ascii_lowercase();
    if unit.len() >= 2
        && lower.ends_with('s')
        && !lower.ends_with("ss")
        && !lower.ends_with("us")
        && !lower.ends_with("is")
    {
        unit[..unit.len() - 1].to_owned()
    } else {
        unit.to_owned()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenPick {
    Range,
    Segment,
}

struct BoardState {
    range: SharedString,
    segment: SharedString,
    focus_day: Option<usize>,
    open_pick: Option<OpenPick>,
    root_width: Cell<Pixels>,
}

/// Executive KPI board combining 3 stat sparkline cards, an overview comparison
/// chart, and a focus product card.
#[derive(IntoElement)]
pub struct KpiBoard {
    id: ElementId,
    data: BTreeMap<String, KpiBoardData>,
    ranges: Vec<KpiOption>,
    range: Option<SharedString>,
    default_range: Option<SharedString>,
    on_range_change: Option<StringCb>,
    segments: Vec<KpiOption>,
    segment: Option<SharedString>,
    default_segment: Option<SharedString>,
    on_segment_change: Option<StringCb>,
    compare_label: SharedString,
    current_label: SharedString,
    previous_label: SharedString,
    format_money: MoneyFormatFn,
    icon: Option<AnyElement>,
    title: Option<SharedString>,
    setup: Option<KpiAction>,
    action: Option<KpiAction>,
}

impl KpiBoard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            data: BTreeMap::new(),
            ranges: Vec::new(),
            range: None,
            default_range: None,
            on_range_change: None,
            segments: Vec::new(),
            segment: None,
            default_segment: None,
            on_segment_change: None,
            compare_label: "vs. last period".into(),
            current_label: "This period".into(),
            previous_label: "Last period".into(),
            format_money: Arc::new(format_kb_money),
            icon: None,
            title: None,
            setup: None,
            action: None,
        }
    }

    pub fn range_data(mut self, id: impl Into<String>, data: KpiBoardData) -> Self {
        self.data.insert(id.into(), data);
        self
    }

    pub fn ranges(mut self, ranges: impl IntoIterator<Item = KpiOption>) -> Self {
        self.ranges = ranges.into_iter().collect();
        self
    }

    pub fn range(mut self, id: impl Into<SharedString>) -> Self {
        self.range = Some(id.into());
        self
    }

    pub fn default_range(mut self, id: impl Into<SharedString>) -> Self {
        self.default_range = Some(id.into());
        self
    }

    pub fn on_range_change(mut self, cb: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_range_change = Some(Arc::new(cb));
        self
    }

    pub fn segments(mut self, segments: impl IntoIterator<Item = KpiOption>) -> Self {
        self.segments = segments.into_iter().collect();
        self
    }

    pub fn segment(mut self, id: impl Into<SharedString>) -> Self {
        self.segment = Some(id.into());
        self
    }

    pub fn default_segment(mut self, id: impl Into<SharedString>) -> Self {
        self.default_segment = Some(id.into());
        self
    }

    pub fn on_segment_change(mut self, cb: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_segment_change = Some(Arc::new(cb));
        self
    }

    pub fn compare_label(mut self, label: impl Into<SharedString>) -> Self {
        self.compare_label = label.into();
        self
    }

    pub fn current_label(mut self, label: impl Into<SharedString>) -> Self {
        self.current_label = label.into();
        self
    }

    pub fn previous_label(mut self, label: impl Into<SharedString>) -> Self {
        self.previous_label = label.into();
        self
    }

    pub fn format_money(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format_money = Arc::new(f);
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn setup(mut self, setup: KpiAction) -> Self {
        self.setup = Some(setup);
        self
    }

    pub fn action(mut self, action: KpiAction) -> Self {
        self.action = Some(action);
        self
    }
}

fn chevron10(color: Hsla, rotated: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(10.))
        .h(px(10.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        let yy = if rotated { 10.0 - y } else { y };
                        point(
                            b.origin.x + b.size.width * (x / 10.0),
                            b.origin.y + b.size.height * (yy / 10.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(pt(2.5, 3.8));
                    pb.line_to(pt(5.0, 6.3));
                    pb.line_to(pt(7.5, 3.8));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check12(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 12.0),
                            b.origin.y + b.size.height * (y / 12.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(pt(2.6, 6.3));
                    pb.line_to(pt(4.8, 8.5));
                    pb.line_to(pt(9.4, 3.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn sliders_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(13.))
        .h(px(13.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 14.0),
                            b.origin.y + b.size.height * (y / 14.0),
                        )
                    };
                    let seg = |x0: f32, y0: f32, x1: f32, y1: f32, w: &mut Window| {
                        let mut pb = PathBuilder::stroke(px(1.2));
                        pb.move_to(pt(x0, y0));
                        pb.line_to(pt(x1, y1));
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, color);
                        }
                    };
                    let ring = |cx: f32, cy: f32, r: f32, w: &mut Window| {
                        let steps = 16;
                        let mut pb = PathBuilder::stroke(px(1.2));
                        for i in 0..=steps {
                            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                            let p = pt(cx + a.cos() * r, cy + a.sin() * r);
                            if i == 0 {
                                pb.move_to(p);
                            } else {
                                pb.line_to(p);
                            }
                        }
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, color);
                        }
                    };
                    seg(2.0, 4.2, 7.2, 4.2, window);
                    seg(10.2, 4.2, 12.0, 4.2, window);
                    seg(2.0, 9.8, 3.8, 9.8, window);
                    seg(6.8, 9.8, 12.0, 9.8, window);
                    ring(8.7, 4.2, 1.5, window);
                    ring(5.3, 9.8, 1.5, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn cube_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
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
                    let mut pb = PathBuilder::stroke(px(1.3));
                    pb.move_to(pt(8.0, 1.9));
                    pb.line_to(pt(13.3, 4.8));
                    pb.line_to(pt(13.3, 11.2));
                    pb.line_to(pt(8.0, 14.1));
                    pb.line_to(pt(2.7, 11.2));
                    pb.line_to(pt(2.7, 4.8));
                    pb.line_to(pt(8.0, 1.9));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    let mut pb2 = PathBuilder::stroke(px(1.3));
                    pb2.move_to(pt(2.9, 4.9));
                    pb2.line_to(pt(8.0, 7.7));
                    pb2.line_to(pt(13.1, 4.9));
                    if let Ok(p) = pb2.build() {
                        window.paint_path(p, color);
                    }
                    let mut pb3 = PathBuilder::stroke(px(1.3));
                    pb3.move_to(pt(8.0, 7.7));
                    pb3.line_to(pt(8.0, 14.0));
                    if let Ok(p) = pb3.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn change_tri(color: Hsla, up: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(8.))
        .h(px(8.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        let yy = if up { y } else { 8.0 - y };
                        point(
                            b.origin.x + b.size.width * (x / 8.0),
                            b.origin.y + b.size.height * (yy / 8.0),
                        )
                    };
                    let mut pb = PathBuilder::fill();
                    pb.move_to(pt(4.0, 1.2));
                    pb.line_to(pt(7.2, 6.4));
                    pb.line_to(pt(0.8, 6.4));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl RenderOnce for KpiBoard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let init_range = self
            .default_range
            .clone()
            .or_else(|| self.ranges.first().map(|r| r.id.clone()))
            .unwrap_or_default();
        let init_seg = self
            .default_segment
            .clone()
            .or_else(|| self.segments.first().map(|s| s.id.clone()))
            .unwrap_or_default();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                BoardState {
                    range: init_range,
                    segment: init_seg,
                    focus_day: None,
                    open_pick: None,
                    root_width: Cell::new(px(0.)),
                }
            });
        let (st_range, st_seg, focus_day, open_pick, root_w) = {
            let s = state.read(cx);
            (
                s.range.clone(),
                s.segment.clone(),
                s.focus_day,
                s.open_pick,
                s.root_width.get(),
            )
        };
        let active_range = self.range.clone().unwrap_or(st_range);
        let active_seg = self.segment.clone().unwrap_or(st_seg);

        let narrow = root_w > px(0.) && root_w <= NARROW_BP;
        let medium = root_w > px(0.) && root_w <= MEDIUM_BP;

        let Some(snap) = self
            .data
            .get(active_range.as_ref())
            .or_else(|| self.data.values().next())
        else {
            return div().id(self.id);
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Reusable picker builder (Date range / Segment)
        let build_picker = |which: OpenPick,
                            aria_name: &'static str,
                            current: SharedString,
                            options: Vec<KpiOption>,
                            on_cb: Option<StringCb>|
         -> AnyElement {
            let is_open = open_pick == Some(which);
            let cur_lbl = options
                .iter()
                .find(|o| o.id == current)
                .map(|o| o.label.clone())
                .unwrap_or_else(|| current.clone());
            let st_btn = state.clone();
            let b_strong = look.border_strong;
            let well_bg = look.well;

            let btn = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("pick-{aria_name}"),
                )))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{aria_name}: {cur_lbl}")))
                .test_support()
                .h(px(30.))
                .pl(px(11.))
                .pr(px(9.))
                .border_1()
                .border_color(if is_open {
                    look.border_strong
                } else {
                    look.line
                })
                .rounded(look.pick_radius)
                .bg(if is_open { look.well } else { look.card })
                .shadow(look.pick_shadow.clone())
                .hover(move |s| s.border_color(b_strong))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.5))
                .text_color(look.ink)
                .whitespace_nowrap()
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_btn.update(cx, |s, cx| {
                        s.open_pick = if s.open_pick == Some(which) {
                            None
                        } else {
                            Some(which)
                        };
                        cx.notify();
                    });
                })
                .child(cur_lbl)
                .child(chevron10(look.muted, is_open));

            let mut wrap = div().relative().flex_none().child(btn);
            if is_open {
                let mut menu = div()
                    .min_w(px(148.))
                    .p(px(4.))
                    .border_1()
                    .border_color(look.line)
                    .rounded(look.menu_radius)
                    .bg(look.overlay)
                    .shadow(look.menu_shadow.clone())
                    .flex()
                    .flex_col();

                for opt in options {
                    let sel = opt.id == current;
                    let st_opt = state.clone();
                    let oid = opt.id.clone();
                    let cb = on_cb.clone();
                    menu = menu.child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("pick-opt-{aria_name}-{}", opt.id),
                            )))
                            .role(Role::MenuItem)
                            .aria_label(opt.label.clone())
                            .test_support()
                            .h(px(30.))
                            .pl(px(9.))
                            .pr(px(8.))
                            .rounded(look.option_radius)
                            .hover(move |s| s.bg(well_bg))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(14.))
                            .text_size(px(12.5))
                            .when(sel, |d| {
                                d.font_weight(FontWeight::MEDIUM).text_color(look.ink)
                            })
                            .when(!sel, |d| d.text_color(look.text))
                            .whitespace_nowrap()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_opt.update(cx, |s, cx| {
                                    match which {
                                        OpenPick::Range => {
                                            s.range = oid.clone();
                                            s.focus_day = None;
                                        }
                                        OpenPick::Segment => s.segment = oid.clone(),
                                    }
                                    s.open_pick = None;
                                    cx.notify();
                                });
                                if let Some(f) = &cb {
                                    f(&oid, window, cx);
                                }
                            })
                            .child(opt.label)
                            .when(sel, |d| d.child(check12(look.accent))),
                    );
                }

                wrap = wrap.child(
                    deferred(div().absolute().top(px(36.)).right_0().child(menu)).with_priority(3),
                );
            }
            wrap.into_any_element()
        };

        // Top bar (title + range picker)
        let mut bar = div()
            .w_full()
            .min_h(px(30.))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(12.));
        if let Some(title) = &self.title {
            let mut h_font = font(theme.font_family.clone());
            h_font.weight = FontWeight::SEMIBOLD;
            let h_el = tracked_font_text_el(
                title.clone(),
                h_font,
                px(17.),
                px(24.),
                px(17. * -0.01),
                look.ink,
                window,
            );
            bar = bar.child(div().flex_1().min_w_0().overflow_hidden().child(h_el));
        }
        if !self.ranges.is_empty() {
            bar = bar.child(build_picker(
                OpenPick::Range,
                "Date range",
                active_range.clone(),
                self.ranges.clone(),
                self.on_range_change.clone(),
            ));
        }

        // Row 1: 3 stat cards
        let mut stat_cards: Vec<AnyElement> = Vec::with_capacity(snap.stats.len());
        for stat in &snap.stats {
            let total = sum_opts(&stat.values);
            let chg = pct_change(total, stat.previous);
            let fmt_money = self.format_money.clone();
            let fmt_money2 = self.format_money.clone();
            let kind = stat.kind;

            let spark = TrendChart::new(ElementId::from((
                self.id.clone(),
                format!("st-tr-{}", stat.id),
            )))
            .variant(TrendChartVariant::Sparkline)
            .axis(TrendChartAxis::XOnly)
            .height(px(56.))
            .labels(stat.labels.clone())
            .series([
                TrendSeries::from_options(stat.label.clone(), stat.values.clone())
                    .color(look.accent),
            ])
            .format(move |n| match kind {
                KpiStatKind::Count => format_kb_count(n),
                KpiStatKind::Money => fmt_money(n),
            })
            .label(SharedString::from(format!("{}, by day", stat.label)));

            let mut card = StatCard::new(
                ElementId::from((self.id.clone(), format!("st-{}", stat.id))),
                stat.label.clone(),
                total,
            )
            .format(move |n| match kind {
                KpiStatKind::Count => format_kb_count(n),
                KpiStatKind::Money => fmt_money2(n),
            })
            .change_label(self.compare_label.clone())
            .lower_is_better(stat.lower_is_better)
            .chart(spark);
            if let Some(c) = chg {
                card = card.change(c);
            }
            stat_cards.push(card.into_any_element());
        }

        // Overview card
        let ov_series = snap
            .overview
            .segments
            .get(active_seg.as_ref())
            .map(|s| (&s.current, &s.previous))
            .unwrap_or((&snap.overview.current, &snap.overview.previous));
        let ov_cur_total = sum_opts(ov_series.0);
        let ov_prev_total = sum_opts(ov_series.1);
        let ov_chg = pct_change(ov_cur_total, ov_prev_total);
        let fmt_ov1 = self.format_money.clone();
        let fmt_ov2 = self.format_money.clone();

        let ov_chart = TrendChart::new(ElementId::from((self.id.clone(), "ov-tr")))
            .variant(TrendChartVariant::Area)
            .axis(TrendChartAxis::XOnly)
            .height(px(190.))
            .labels(snap.overview.labels.clone())
            .series([
                TrendSeries::from_options(self.current_label.clone(), ov_series.0.clone())
                    .color(look.accent),
                TrendSeries::from_options(self.previous_label.clone(), ov_series.1.clone())
                    .color(look.soft)
                    .previous(true),
            ])
            .format(move |n| fmt_ov1(n))
            .label(SharedString::from(format!(
                "{}, {} against {}",
                snap.overview.title, self.current_label, self.previous_label
            )));

        let mut ov_card = StatCard::new(
            ElementId::from((self.id.clone(), "overview")),
            snap.overview.title.clone(),
            ov_cur_total,
        )
        .format(move |n| fmt_ov2(n))
        .change_label(self.compare_label.clone())
        .chart(ov_chart);
        if let Some(c) = ov_chg {
            ov_card = ov_card.change(c);
        }
        if !self.segments.is_empty() && !active_seg.is_empty() {
            ov_card = ov_card.action(build_picker(
                OpenPick::Segment,
                "Segment",
                active_seg.clone(),
                self.segments.clone(),
                self.on_segment_change.clone(),
            ));
        }

        // Focus card
        let focus_total = sum_opts(&snap.focus.values);
        let focus_chg = pct_change(focus_total, snap.focus.previous);
        let valid_day = focus_day.filter(|&d| d < snap.focus.values.len());
        let shown_val = valid_day
            .and_then(|d| snap.focus.values[d])
            .unwrap_or(focus_total);
        let unit_word = snap.focus.unit.as_deref().map(|u| {
            if shown_val.round() as i64 == 1 {
                snap.focus
                    .unit_one
                    .as_deref()
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| singularize_unit(u))
            } else {
                u.to_owned()
            }
        });
        let fig_text = match unit_word {
            Some(u) if !u.is_empty() => format!("{} {u}", format_kb_count(shown_val)),
            _ => format_kb_count(shown_val),
        };

        let mut focus_top = div()
            .min_h(px(69.))
            .pb(px(14.))
            .mb(px(16.))
            .border_b_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .min_w_0()
                    .child(
                        div()
                            .flex_none()
                            .w(px(36.))
                            .h(px(36.))
                            .rounded(px(9.))
                            .border_1()
                            .border_color(look.line)
                            .shadow(look.pick_shadow.clone())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.icon.unwrap_or_else(|| cube_icon(look.text))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .font(tnum_font.clone())
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(20.))
                                    .text_color(look.ink)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(snap.focus.title.clone()),
                            )
                            .when_some(snap.focus.note.clone(), |d, n| {
                                d.child(
                                    div()
                                        .text_size(px(13.5))
                                        .line_height(px(20.))
                                        .text_color(look.muted)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(n),
                                )
                            }),
                    ),
            );

        if let Some(setup) = self.setup {
            let b_str = look.border_strong;
            let w_bg = look.well;
            let cb = setup.on_click;
            focus_top = focus_top.child(
                div()
                    .id(ElementId::from((self.id.clone(), "focus-setup")))
                    .role(Role::Button)
                    .aria_label(setup.label.clone())
                    .test_support()
                    .flex_none()
                    .h(px(30.))
                    .pl(px(9.))
                    .pr(px(11.))
                    .border_1()
                    .border_color(look.line)
                    .rounded(look.pick_radius)
                    .bg(look.card)
                    .shadow(look.pick_shadow.clone())
                    .hover(move |s| s.border_color(b_str).bg(w_bg))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| cb(window, cx))
                    .child(sliders_icon(look.muted))
                    .child(setup.label),
            );
        }

        let mut fig_font = tnum_font.clone();
        fig_font.weight = FontWeight::SEMIBOLD;
        let fig_el = tracked_font_text_el(
            fig_text,
            fig_font,
            px(19.),
            px(26.),
            px(19. * -0.02),
            look.ink,
            window,
        );

        let mut focus_fig = div()
            .mt(px(4.))
            .flex()
            .flex_wrap()
            .items_end()
            .gap_x(px(10.))
            .gap_y(px(2.))
            .child(fig_el);

        if let Some(day_i) = valid_day {
            if let Some(dl) = snap.focus.labels.get(day_i) {
                focus_fig = focus_fig.child(
                    div()
                        .pb(px(2.))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(look.muted)
                        .child(dl.clone()),
                );
            }
        } else if let Some(chg) = focus_chg {
            let up = chg >= 0.0;
            let c_col = if up { look.good } else { look.bad };
            focus_fig = focus_fig.child(
                div()
                    .pb(px(2.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .font(tnum_font.clone())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c_col)
                            .child(change_tri(c_col, up))
                            .child(format!("{}%", chg.abs().round() as i64)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(self.compare_label.clone()),
                    ),
            );
        }

        let st_focus = state.clone();
        let focus_spark = TrendChart::new(ElementId::from((self.id.clone(), "focus-tr")))
            .variant(TrendChartVariant::Sparkline)
            .axis(TrendChartAxis::None)
            .tooltip(false)
            .height(px(64.))
            .fill_height(true)
            .labels(snap.focus.labels.clone())
            .series([TrendSeries::from_options(
                snap.focus.metric.clone(),
                snap.focus.values.clone(),
            )
            .color(look.accent)])
            .format(format_kb_count)
            .index(valid_day)
            .on_index_change(move |idx, _, cx| {
                st_focus.update(cx, |s, cx| {
                    s.focus_day = idx;
                    cx.notify();
                });
            })
            .label(SharedString::from(format!("{}, by day", snap.focus.metric)));

        let focus_legend = div()
            .mt(px(12.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(2.))
            .font(tnum_font.clone())
            .text_size(px(12.5))
            .line_height(px(20.))
            .text_color(look.muted)
            .whitespace_nowrap()
            .child(self.previous_label.clone())
            .child(
                div()
                    .mr(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.soft)
                    .child(format_kb_count(snap.focus.previous)),
            )
            .child(self.current_label.clone())
            .child(
                div()
                    .mr(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.ink)
                    .child(format_kb_count(focus_total)),
            );

        let mut focus_card = div()
            .w_full()
            .h_full()
            .p(px(16.))
            .border_1()
            .border_color(look.line)
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow)
            .flex()
            .flex_col()
            .child(focus_top)
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(20.))
                    .text_color(look.muted)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(snap.focus.metric.clone()),
            )
            .child(focus_fig)
            .child(
                div()
                    .flex_1()
                    .min_h(px(64.))
                    .mt(px(16.))
                    .flex()
                    .items_stretch()
                    .child(focus_spark),
            )
            .child(focus_legend);

        if let Some(act) = self.action {
            let w_bg = look.well;
            let cb = act.on_click;
            focus_card = focus_card.child(
                div()
                    .id(ElementId::from((self.id.clone(), "focus-action")))
                    .role(Role::Button)
                    .aria_label(act.label.clone())
                    .test_support()
                    .mt(px(16.))
                    .h(px(34.))
                    .px(px(12.))
                    .border_1()
                    .border_color(look.line)
                    .rounded(look.pick_radius)
                    .bg(look.card)
                    .shadow(look.action_shadow)
                    .hover(move |s| s.bg(w_bg))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| cb(window, cx))
                    .child(act.label),
            );
        }

        // Responsive layout assembly
        let stats_row: AnyElement = if narrow {
            let mut col = div().w_full().flex().flex_col().gap(px(8.));
            for sc in stat_cards {
                col = col.child(sc);
            }
            col.into_any_element()
        } else {
            let mut row = div().w_full().flex().items_stretch().gap(px(8.));
            for sc in stat_cards {
                row = row.child(div().flex_1().min_w_0().child(sc));
            }
            row.into_any_element()
        };

        let bottom_row: AnyElement = if medium {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(ov_card)
                .child(focus_card)
                .into_any_element()
        } else {
            // Exact 6-col CSS grid `span 4` + `span 2` with `gap: 8px`:
            // span4 = 8 + 2/3*(W - 16), span2 = 1/3*(W - 16)
            div()
                .w_full()
                .flex()
                .items_stretch()
                .gap(px(8.))
                .child(
                    div()
                        .flex_grow(2.0)
                        .flex_basis(px(8.))
                        .min_w_0()
                        .child(ov_card),
                )
                .child(
                    div()
                        .flex_grow(1.0)
                        .flex_basis(px(0.))
                        .min_w_0()
                        .child(focus_card),
                )
                .into_any_element()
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
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(look.text)
            .child(width_probe)
            .child(bar)
            .child(stats_row)
            .child(bottom_row)
    }
}

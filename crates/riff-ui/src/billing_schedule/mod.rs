//! riff-uiux `BillingSchedule`: interactive billing-phase builder with editable
//! phase name, Monday-first start-date calendar, duration selector, product /
//! discount / minimum lines with inline editors and dropdowns, and live totals.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, Edges, ElementId, Entity, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, TestSupportExt as _, TextRun, Window, canvas, deferred, div, font, point,
    prelude::FluentBuilder as _, px,
};

use crate::civil::CivilDate;
use crate::paint::{format_grouped, tabular_figures, tracked_font_text_el};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_BP};

/// Billing phase duration preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BillingDuration {
    #[default]
    Milestone,
    OneMonth,
    ThreeMonths,
    SixMonths,
    TwelveMonths,
}

impl BillingDuration {
    pub const ALL: [Self; 5] = [
        Self::Milestone,
        Self::OneMonth,
        Self::ThreeMonths,
        Self::SixMonths,
        Self::TwelveMonths,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Milestone => "milestone",
            Self::OneMonth => "1m",
            Self::ThreeMonths => "3m",
            Self::SixMonths => "6m",
            Self::TwelveMonths => "12m",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Milestone => "Milestone",
            Self::OneMonth => "1 month",
            Self::ThreeMonths => "3 months",
            Self::SixMonths => "6 months",
            Self::TwelveMonths => "12 months",
        }
    }

    pub fn months(self) -> u32 {
        match self {
            Self::Milestone => 0,
            Self::OneMonth => 1,
            Self::ThreeMonths => 3,
            Self::SixMonths => 6,
            Self::TwelveMonths => 12,
        }
    }
}

/// Recurrence cadence for a product line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BillingRepeat {
    #[default]
    Once,
    Monthly,
    Quarterly,
    Yearly,
}

impl BillingRepeat {
    pub const ALL: [Self; 4] = [Self::Once, Self::Monthly, Self::Quarterly, Self::Yearly];

    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::Monthly => "Monthly",
            Self::Quarterly => "Quarterly",
            Self::Yearly => "Yearly",
        }
    }

    pub fn unit_suffix(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Monthly => "month",
            Self::Quarterly => "quarter",
            Self::Yearly => "year",
        }
    }

    pub fn per_year(self) -> f64 {
        match self {
            Self::Once => 0.0,
            Self::Monthly => 12.0,
            Self::Quarterly => 4.0,
            Self::Yearly => 1.0,
        }
    }
}

/// Billing timing for a product line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BillingTiming {
    #[default]
    Advance,
    Arrears,
}

impl BillingTiming {
    pub fn label(self) -> &'static str {
        match self {
            Self::Advance => "Billed in advance",
            Self::Arrears => "Billed in arrears",
        }
    }
}

/// Catalog entry offered under "Add product".
#[derive(Clone, Debug, PartialEq)]
pub struct CatalogItem {
    pub name: SharedString,
    pub repeat: BillingRepeat,
    pub price: f64,
}

impl CatalogItem {
    pub fn new(name: impl Into<SharedString>, repeat: BillingRepeat, price: f64) -> Self {
        Self {
            name: name.into(),
            repeat,
            price,
        }
    }
}

/// Kind of row in a [`BillingSchedule`].
#[derive(Clone, Debug, PartialEq)]
pub enum ScheduleLineKind {
    Product {
        repeat: BillingRepeat,
        price: f64,
        timing: BillingTiming,
    },
    Discount {
        percent: f64,
    },
    Minimum {
        amount: f64,
    },
}

/// One line item in a [`BillingSchedule`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduleLine {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: ScheduleLineKind,
}

impl ScheduleLine {
    pub fn product(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        repeat: BillingRepeat,
        price: f64,
        timing: BillingTiming,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: ScheduleLineKind::Product {
                repeat,
                price,
                timing,
            },
        }
    }

    pub fn discount(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        percent: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: ScheduleLineKind::Discount { percent },
        }
    }

    pub fn minimum(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        amount: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: ScheduleLineKind::Minimum { amount },
        }
    }

    fn is_product(&self) -> bool {
        matches!(self.kind, ScheduleLineKind::Product { .. })
    }
}

/// Snapshot reported to `on_change` whenever any billing field updates.
#[derive(Clone, Debug, PartialEq)]
pub struct BillingScheduleSnapshot {
    pub phase: String,
    pub start: String,
    pub duration: BillingDuration,
    pub lines: Vec<ScheduleLine>,
}

type ChangeCb = Arc<dyn Fn(&BillingScheduleSnapshot, &mut Window, &mut App)>;

static LINE_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_line_id() -> SharedString {
    SharedString::from(format!("l{}", LINE_SEQ.fetch_add(1, Ordering::Relaxed)))
}

fn default_catalog() -> Vec<CatalogItem> {
    vec![
        CatalogItem::new("Set-up fee", BillingRepeat::Once, 4999.0),
        CatalogItem::new("Platform licence", BillingRepeat::Monthly, 1200.0),
        CatalogItem::new("Premium support", BillingRepeat::Monthly, 350.0),
        CatalogItem::new("Extra seats (10)", BillingRepeat::Monthly, 240.0),
        CatalogItem::new("Onboarding workshop", BillingRepeat::Once, 1500.0),
    ]
}

fn default_lines() -> Vec<ScheduleLine> {
    vec![ScheduleLine::product(
        "seed-1",
        "Set-up fee",
        BillingRepeat::Once,
        4999.0,
        BillingTiming::Advance,
    )]
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

pub(crate) fn format_money_bs(v: f64, currency: &str) -> String {
    let n = finite(v);
    if n != 0.0 && n.abs() < 0.005 {
        return format!("{}<{currency}0.01", if n < 0.0 { "-" } else { "" });
    }
    let neg = if n < 0.0 { "-" } else { "" };
    let cents = (n.abs() * 100.0).round() as u64;
    let whole = cents / 100;
    let frac = cents % 100;
    format!("{neg}{currency}{}.{frac:02}", format_grouped(whole))
}

pub(crate) fn format_num_bs(v: f64, min_dec: usize) -> String {
    let n = finite(v).abs();
    let cents = (n * 100.0).round() as u64;
    let whole = cents / 100;
    let frac = cents % 100;
    if min_dec >= 2 {
        format!("{}.{frac:02}", format_grouped(whole))
    } else if frac == 0 {
        format_grouped(whole)
    } else if frac.is_multiple_of(10) {
        format!("{}.{}", format_grouped(whole), frac / 10)
    } else {
        format!("{}.{frac:02}", format_grouped(whole))
    }
}

pub(crate) fn format_gb_date(d: CivilDate) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{} {} {}", d.day, MONTHS[(d.month - 1) as usize], d.year)
}

pub(crate) fn format_month_year(d: CivilDate) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    format!("{} {}", MONTHS[(d.month - 1) as usize], d.year)
}

pub(crate) fn compute_end_label(start_iso: &str, duration: BillingDuration) -> String {
    let months = duration.months();
    if months == 0 {
        return "Milestone".to_owned();
    }
    let Some(d) = CivilDate::parse_iso(start_iso) else {
        return "–".to_owned();
    };
    let end = d.add_months(months as i32).add_days(-1);
    format_gb_date(end)
}

pub(crate) fn compute_totals(
    lines: &[ScheduleLine],
    duration: BillingDuration,
) -> (f64, f64, bool) {
    let discount_pct = lines
        .iter()
        .find_map(|l| match l.kind {
            ScheduleLineKind::Discount { percent } => Some(finite(percent).clamp(0.0, 100.0)),
            _ => None,
        })
        .unwrap_or(0.0);
    let factor = 1.0 - discount_pct / 100.0;

    let min_amount = lines.iter().find_map(|l| match l.kind {
        ScheduleLineKind::Minimum { amount } => Some(finite(amount).max(0.0)),
        _ => None,
    });

    let months = duration.months().max(1) as f64;
    let mut first_inv = 0.0;
    let mut phase_sub = 0.0;
    for l in lines {
        if let ScheduleLineKind::Product {
            repeat,
            price,
            timing,
        } = l.kind
        {
            let p = finite(price);
            if timing == BillingTiming::Advance {
                first_inv += p;
            }
            let py = repeat.per_year();
            if py > 0.0 {
                let mult = ((py * months) / 12.0).round().max(1.0);
                phase_sub += p * mult;
            } else {
                phase_sub += p;
            }
        }
    }
    first_inv *= factor;
    phase_sub *= factor;

    let (phase_total, min_applies) = match min_amount {
        Some(m) if m > phase_sub => (m, true),
        _ => (phase_sub, false),
    };
    (first_inv, phase_total, min_applies)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum OpenMenu {
    Date,
    Duration,
    Product,
    Repeat(SharedString),
    Timing(SharedString),
}

struct ScheduleState {
    phase: String,
    start: String,
    duration: BillingDuration,
    lines: Vec<ScheduleLine>,
    open_menu: Option<OpenMenu>,
    cal_month: CivilDate,
    editing_line: Option<SharedString>,
    hovered_row: Option<SharedString>,
    root_width: Cell<Pixels>,
    phase_input: Entity<InputState>,
    num_input: Entity<InputState>,
    _subs: Vec<Subscription>,
}

/// Interactive billing phase builder with start date calendar, duration picker,
/// product/discount/minimum lines, and live invoice/phase totals.
#[derive(IntoElement)]
pub struct BillingSchedule {
    id: ElementId,
    title: SharedString,
    phase: SharedString,
    currency: SharedString,
    catalog: Vec<CatalogItem>,
    default_lines: Vec<ScheduleLine>,
    default_start: SharedString,
    default_duration: BillingDuration,
    on_change: Option<ChangeCb>,
}

impl BillingSchedule {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: "Create a billing schedule".into(),
            phase: "Build-out phase".into(),
            currency: "$".into(),
            catalog: default_catalog(),
            default_lines: default_lines(),
            default_start: "2026-01-01".into(),
            default_duration: BillingDuration::Milestone,
            on_change: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn phase(mut self, phase: impl Into<SharedString>) -> Self {
        self.phase = phase.into();
        self
    }

    pub fn currency(mut self, currency: impl Into<SharedString>) -> Self {
        self.currency = currency.into();
        self
    }

    pub fn catalog(mut self, catalog: impl IntoIterator<Item = CatalogItem>) -> Self {
        self.catalog = catalog.into_iter().collect();
        self
    }

    pub fn default_lines(mut self, lines: impl IntoIterator<Item = ScheduleLine>) -> Self {
        self.default_lines = lines.into_iter().collect();
        self
    }

    pub fn default_start(mut self, iso_date: impl Into<SharedString>) -> Self {
        self.default_start = iso_date.into();
        self
    }

    pub fn default_duration(mut self, duration: BillingDuration) -> Self {
        self.default_duration = duration;
        self
    }

    pub fn on_change(
        mut self,
        cb: impl Fn(&BillingScheduleSnapshot, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Arc::new(cb));
        self
    }
}

fn arrow_right_icon(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(15.))
        .h(px(15.))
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
                    let mut p1 = PathBuilder::stroke(px(1.4));
                    p1.move_to(pt(5.0, 12.0));
                    p1.line_to(pt(19.0, 12.0));
                    if let Ok(p) = p1.build() {
                        window.paint_path(p, color);
                    }
                    let mut p2 = PathBuilder::stroke(px(1.4));
                    p2.move_to(pt(14.0, 7.0));
                    p2.line_to(pt(19.0, 12.0));
                    p2.line_to(pt(14.0, 17.0));
                    if let Ok(p) = p2.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn calendar_icon(color: Hsla) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let seg = |x0: f32, y0: f32, x1: f32, y1: f32, w: &mut Window| {
                        let mut pb = PathBuilder::stroke(px(1.4));
                        pb.move_to(pt(x0, y0));
                        pb.line_to(pt(x1, y1));
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, color);
                        }
                    };
                    seg(7.0, 4.0, 7.0, 7.0, window);
                    seg(17.0, 4.0, 17.0, 7.0, window);
                    seg(4.5, 9.5, 19.5, 9.5, window);
                    let mut box_p = PathBuilder::stroke(px(1.4));
                    box_p.move_to(pt(4.5, 6.0));
                    box_p.line_to(pt(19.5, 6.0));
                    box_p.line_to(pt(19.5, 20.0));
                    box_p.line_to(pt(4.5, 20.0));
                    box_p.line_to(pt(4.5, 6.0));
                    if let Ok(p) = box_p.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn chevron_icon(size: Pixels, color: Hsla, rotated: bool) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        let yy = if rotated { 24.0 - y } else { y };
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (yy / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.4));
                    pb.move_to(pt(7.0, 10.0));
                    pb.line_to(pt(12.0, 15.0));
                    pb.line_to(pt(17.0, 10.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn nav_chevron(left: bool, color: Hsla) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(1.5));
                    if left {
                        pb.move_to(pt(14.5, 6.0));
                        pb.line_to(pt(8.5, 12.0));
                        pb.line_to(pt(14.5, 18.0));
                    } else {
                        pb.move_to(pt(9.5, 6.0));
                        pb.line_to(pt(15.5, 12.0));
                        pb.line_to(pt(9.5, 18.0));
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

fn repeat_icon(color: Hsla) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut p1 = PathBuilder::stroke(px(1.4));
                    p1.move_to(pt(4.0, 11.0));
                    p1.line_to(pt(4.0, 8.5));
                    p1.line_to(pt(6.5, 6.0));
                    p1.line_to(pt(19.5, 6.0));
                    if let Ok(p) = p1.build() {
                        window.paint_path(p, color);
                    }
                    let mut a1 = PathBuilder::stroke(px(1.4));
                    a1.move_to(pt(17.0, 3.5));
                    a1.line_to(pt(19.5, 6.0));
                    a1.line_to(pt(17.0, 8.5));
                    if let Ok(p) = a1.build() {
                        window.paint_path(p, color);
                    }
                    let mut p2 = PathBuilder::stroke(px(1.4));
                    p2.move_to(pt(20.0, 13.0));
                    p2.line_to(pt(20.0, 15.5));
                    p2.line_to(pt(17.5, 18.0));
                    p2.line_to(pt(4.5, 18.0));
                    if let Ok(p) = p2.build() {
                        window.paint_path(p, color);
                    }
                    let mut a2 = PathBuilder::stroke(px(1.4));
                    a2.move_to(pt(7.0, 20.5));
                    a2.line_to(pt(4.5, 18.0));
                    a2.line_to(pt(7.0, 15.5));
                    if let Ok(p) = a2.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn plus_icon(color: Hsla) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut v = PathBuilder::stroke(px(1.5));
                    v.move_to(pt(12.0, 5.5));
                    v.line_to(pt(12.0, 18.5));
                    if let Ok(p) = v.build() {
                        window.paint_path(p, color);
                    }
                    let mut h = PathBuilder::stroke(px(1.5));
                    h.move_to(pt(5.5, 12.0));
                    h.line_to(pt(18.5, 12.0));
                    if let Ok(p) = h.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn discount_icon(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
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
                    let mut ring = PathBuilder::stroke(px(1.3));
                    let steps = 20;
                    for i in 0..=steps {
                        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                        let r = if i % 2 == 0 { 8.6 } else { 7.6 };
                        let p = pt(12.0 + a.cos() * r, 12.0 + a.sin() * r);
                        if i == 0 {
                            ring.move_to(p);
                        } else {
                            ring.line_to(p);
                        }
                    }
                    if let Ok(p) = ring.build() {
                        window.paint_path(p, color);
                    }
                    let mut sl = PathBuilder::stroke(px(1.4));
                    sl.move_to(pt(9.0, 15.0));
                    sl.line_to(pt(15.0, 9.0));
                    if let Ok(p) = sl.build() {
                        window.paint_path(p, color);
                    }
                    for (cx, cy) in [(9.5f32, 9.5f32), (14.5, 14.5)] {
                        let mut dot = PathBuilder::fill();
                        for i in 0..=10 {
                            let a = (i as f32 / 10.0) * std::f32::consts::TAU;
                            let p = pt(cx + a.cos() * 1.1, cy + a.sin() * 1.1);
                            if i == 0 {
                                dot.move_to(p);
                            } else {
                                dot.line_to(p);
                            }
                        }
                        if let Ok(p) = dot.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn minimum_icon(size: Pixels, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(size)
        .h(size)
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
                    for (x0, x1, y) in [
                        (5.0f32, 19.0f32, 19.5f32),
                        (7.0, 17.0, 15.5),
                        (9.0, 15.0, 11.5),
                        (10.0, 14.0, 7.5),
                    ] {
                        let mut pb = PathBuilder::stroke(px(1.4));
                        pb.move_to(pt(x0, y));
                        pb.line_to(pt(x1, y));
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn x_icon(color: Hsla) -> AnyElement {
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
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let mut p1 = PathBuilder::stroke(px(1.5));
                    p1.move_to(pt(7.0, 7.0));
                    p1.line_to(pt(17.0, 17.0));
                    if let Ok(p) = p1.build() {
                        window.paint_path(p, color);
                    }
                    let mut p2 = PathBuilder::stroke(px(1.5));
                    p2.move_to(pt(17.0, 7.0));
                    p2.line_to(pt(7.0, 17.0));
                    if let Ok(p) = p2.build() {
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
        .w(px(15.))
        .h(px(15.))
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
                    let mut pb = PathBuilder::stroke(px(1.6));
                    pb.move_to(pt(6.0, 12.5));
                    pb.line_to(pt(10.0, 16.5));
                    pb.line_to(pt(18.0, 7.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn notify_change(
    state: &Entity<ScheduleState>,
    cb: &Option<ChangeCb>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(f) = cb {
        let snap = {
            let s = state.read(cx);
            BillingScheduleSnapshot {
                phase: s.phase.clone(),
                start: s.start.clone(),
                duration: s.duration,
                lines: s.lines.clone(),
            }
        };
        f(&snap, window, cx);
    }
}

impl RenderOnce for BillingSchedule {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let init_phase = self.phase.to_string();
        let init_start = self.default_start.to_string();
        let init_dur = self.default_duration;
        let init_lines = self.default_lines.clone();
        let init_cal = CivilDate::parse_iso(&init_start)
            .unwrap_or_else(|| CivilDate::new(2026, 1, 1).expect("valid"))
            .start_of_month();
        let look_init = look.clone();
        let on_change_cb = self.on_change.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let phase_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx);
                    st.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Phase name".into()))
                            .with_value_exposed(true),
                    );
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.primary.opacity(0.18),
                        ..Default::default()
                    });
                    st.set_value(init_phase.clone(), window, cx);
                    st
                });
                let num_input = cx.new(|cx| {
                    let mut st = InputState::new(window, cx);
                    st.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.primary.opacity(0.18),
                        ..Default::default()
                    });
                    st
                });
                let sub_phase =
                    cx.subscribe(&phase_input, |this: &mut ScheduleState, inp, ev, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let val = inp.read(cx).value().to_string();
                            if this.phase != val {
                                this.phase = val;
                                cx.notify();
                            }
                        }
                    });
                let sub_num = cx.subscribe(&num_input, |this: &mut ScheduleState, inp, ev, cx| {
                    if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur)
                        && let Some(edit_id) = this.editing_line.take()
                    {
                        let raw: String = inp
                            .read(cx)
                            .value()
                            .chars()
                            .filter(|c| c.is_ascii_digit() || *c == '.')
                            .collect();
                        let parsed = raw.parse::<f64>().unwrap_or(0.0).max(0.0);
                        for line in &mut this.lines {
                            if line.id == edit_id {
                                match &mut line.kind {
                                    ScheduleLineKind::Product { price, .. } => *price = parsed,
                                    ScheduleLineKind::Discount { percent } => {
                                        *percent = parsed.min(100.0);
                                    }
                                    ScheduleLineKind::Minimum { amount } => *amount = parsed,
                                }
                            }
                        }
                        cx.notify();
                    }
                });
                ScheduleState {
                    phase: init_phase,
                    start: init_start,
                    duration: init_dur,
                    lines: init_lines,
                    open_menu: None,
                    cal_month: init_cal,
                    editing_line: None,
                    hovered_row: None,
                    root_width: Cell::new(px(0.)),
                    phase_input,
                    num_input,
                    _subs: vec![sub_phase, sub_num],
                }
            },
        );

        let (
            phase,
            start,
            duration,
            lines,
            open_menu,
            cal_month,
            editing_line,
            hovered_row,
            root_w,
            phase_input,
            num_input,
        ) = {
            let s = state.read(cx);
            (
                s.phase.clone(),
                s.start.clone(),
                s.duration,
                s.lines.clone(),
                s.open_menu.clone(),
                s.cal_month,
                s.editing_line.clone(),
                s.hovered_row.clone(),
                s.root_width.get(),
                s.phase_input.clone(),
                s.num_input.clone(),
            )
        };

        phase_input.update(cx, |inp, _| {
            inp.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.muted,
                caret: look.ink,
                selection: look.primary.opacity(0.18),
                ..Default::default()
            });
            inp.set_editor_paddings(Edges::all(px(0.)));
        });
        num_input.update(cx, |inp, _| {
            inp.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.muted,
                caret: look.ink,
                selection: look.primary.opacity(0.18),
                ..Default::default()
            });
            inp.set_editor_paddings(Edges::all(px(0.)));
        });

        let narrow = root_w > px(0.) && root_w <= NARROW_BP;
        let currency = self.currency;
        let has_discount = lines
            .iter()
            .any(|l| matches!(l.kind, ScheduleLineKind::Discount { .. }));
        let has_minimum = lines
            .iter()
            .any(|l| matches!(l.kind, ScheduleLineKind::Minimum { .. }));
        let (first_inv, phase_total, min_applies) = compute_totals(&lines, duration);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Tray title
        let mut title_font = font(theme.font_family.clone());
        title_font.weight = FontWeight::MEDIUM;
        let title_el = tracked_font_text_el(
            self.title,
            title_font,
            px(15.),
            px(21.),
            px(15. * -0.01),
            look.ink,
            window,
        );

        // Summary row: editable phase + start date -> end date
        let mut phase_font = font(theme.font_family.clone());
        phase_font.weight = FontWeight::MEDIUM;
        let phase_w = window
            .text_system()
            .shape_line(
                SharedString::from(if phase.is_empty() {
                    "Phase".to_owned()
                } else {
                    phase.clone()
                }),
                px(14.),
                &[TextRun {
                    len: if phase.is_empty() { 5 } else { phase.len() },
                    font: phase_font,
                    color: look.ink,
                    ..Default::default()
                }],
                None,
            )
            .width
            .as_f32()
            .ceil()
            .clamp(48.0, 260.0);

        let start_date_parsed = CivilDate::parse_iso(&start);
        let start_display = start_date_parsed
            .map(format_gb_date)
            .unwrap_or_else(|| "–".to_owned());
        let end_display = compute_end_label(&start, duration);
        let hov_bg = look.hover;

        let summary = div()
            .pt(px(2.))
            .px(px(2.))
            .pb(px(12.))
            .flex()
            .items_center()
            .when(narrow, |d| d.flex_wrap())
            .gap(px(8.))
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.text)
            .child(
                div()
                    .w(px(phase_w + 10.))
                    .h(px(24.))
                    .ml(px(-4.))
                    .px(px(4.))
                    .rounded((theme.radius_sm - px(1.)).max(px(0.)))
                    .hover(move |s| s.bg(hov_bg))
                    .flex()
                    .items_center()
                    .font_family(theme.font_family.clone())
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(Input::new(&phase_input)),
            )
            .child(div().font(tnum_font.clone()).child(start_display.clone()))
            .child(arrow_right_icon(look.muted))
            .child(div().font(tnum_font.clone()).child(end_display));

        // Start date trigger + calendar popover
        let date_open = open_menu == Some(OpenMenu::Date);
        let st_dbtn = state.clone();
        let date_btn = div()
            .id(ElementId::from((self.id.clone(), "date-btn")))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Start date {start_display}")))
            .test_support()
            .w_full()
            .h(px(40.))
            .px(px(12.))
            .rounded(look.ctrl_radius)
            .bg(look.card)
            .shadow(look.ctrl_shadow.clone())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .font(tnum_font.clone())
            .text_size(px(14.))
            .text_color(look.ink)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_dbtn.update(cx, |s, cx| {
                    if s.open_menu == Some(OpenMenu::Date) {
                        s.open_menu = None;
                    } else {
                        if let Some(d) = CivilDate::parse_iso(&s.start) {
                            s.cal_month = d.start_of_month();
                        }
                        s.open_menu = Some(OpenMenu::Date);
                    }
                    cx.notify();
                });
            })
            .child(start_display)
            .child(calendar_icon(look.text));

        let mut date_wrap = div().relative().w_full().child(date_btn);
        if date_open {
            let first = cal_month.start_of_month();
            // Monday-first grid offset: Sun(0)->6, Mon(1)->0, ..., Sat(6)->5
            let offset = (first.weekday() + 6) % 7;
            let grid_start = first.add_days(-(offset as i32));
            let st_prev = state.clone();
            let st_next = state.clone();
            let st_out = state.clone();
            let h_bg = look.hover;

            let mut grid = div().flex().flex_col();
            let mut dow_row = div().w_full().flex();
            for dow in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                dow_row = dow_row.child(
                    div()
                        .flex_1()
                        .h(px(26.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .text_color(look.muted)
                        .child(dow),
                );
            }
            grid = grid.child(dow_row);

            for week in 0..6 {
                let mut w_row = div().w_full().flex();
                for col in 0..7 {
                    let day = grid_start.add_days(week * 7 + col);
                    let picked = start_date_parsed == Some(day);
                    let outside = day.month != cal_month.month;
                    let st_pick = state.clone();
                    let cb_pick = on_change_cb.clone();
                    let iso = day.to_iso();
                    let h_bg2 = look.hover;

                    w_row = w_row.child(
                        div()
                            .id(ElementId::from((self.id.clone(), format!("day-{iso}"))))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format_gb_date(day)))
                            .test_support()
                            .flex_1()
                            .h(px(32.))
                            .rounded(look.sm_radius)
                            .when(picked, |d| d.bg(look.primary).text_color(look.on_primary))
                            .when(!picked, |d| {
                                d.text_color(if outside { look.muted } else { look.ink })
                                    .when(outside, |d| d.opacity(0.6))
                                    .hover(move |s| s.bg(h_bg2))
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_pick.update(cx, |s, cx| {
                                    s.start = iso.clone();
                                    s.open_menu = None;
                                    cx.notify();
                                });
                                notify_change(&st_pick, &cb_pick, window, cx);
                            })
                            .child(day.day.to_string()),
                    );
                }
                grid = grid.child(w_row);
            }

            let cal_pop = div()
                .w(px(252.))
                .p(px(8.))
                .rounded(look.menu_radius)
                .bg(look.overlay)
                .shadow(look.menu_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(move |_, _, cx| {
                    st_out.update(cx, |s, cx| {
                        if s.open_menu == Some(OpenMenu::Date) {
                            s.open_menu = None;
                            cx.notify();
                        }
                    });
                })
                .child(
                    div()
                        .pl(px(6.))
                        .pb(px(4.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(format_month_year(cal_month)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .id(ElementId::from((self.id.clone(), "cal-prev")))
                                        .role(Role::Button)
                                        .aria_label("Previous month")
                                        .test_support()
                                        .w(px(28.))
                                        .h(px(28.))
                                        .rounded(look.sm_radius)
                                        .hover(move |s| s.bg(h_bg))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor(CursorStyle::PointingHand)
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, _, cx| {
                                            st_prev.update(cx, |s, cx| {
                                                s.cal_month = s.cal_month.add_months(-1);
                                                cx.notify();
                                            });
                                        })
                                        .child(nav_chevron(true, look.muted)),
                                )
                                .child(
                                    div()
                                        .id(ElementId::from((self.id.clone(), "cal-next")))
                                        .role(Role::Button)
                                        .aria_label("Next month")
                                        .test_support()
                                        .w(px(28.))
                                        .h(px(28.))
                                        .rounded(look.sm_radius)
                                        .hover(move |s| s.bg(h_bg))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor(CursorStyle::PointingHand)
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(move |_, _, cx| {
                                            st_next.update(cx, |s, cx| {
                                                s.cal_month = s.cal_month.add_months(1);
                                                cx.notify();
                                            });
                                        })
                                        .child(nav_chevron(false, look.muted)),
                                ),
                        ),
                )
                .child(grid);

            date_wrap = date_wrap.child(
                deferred(div().absolute().top(px(46.)).left_0().child(cal_pop)).with_priority(3),
            );
        }

        // Duration dropdown
        let dur_open = open_menu == Some(OpenMenu::Duration);
        let st_dur = state.clone();
        let dur_btn = div()
            .id(ElementId::from((self.id.clone(), "dur-btn")))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Duration {}", duration.label())))
            .test_support()
            .w_full()
            .h(px(40.))
            .px(px(12.))
            .rounded(look.ctrl_radius)
            .bg(look.card)
            .shadow(look.ctrl_shadow.clone())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .text_size(px(14.))
            .text_color(look.ink)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_dur.update(cx, |s, cx| {
                    s.open_menu = if s.open_menu == Some(OpenMenu::Duration) {
                        None
                    } else {
                        Some(OpenMenu::Duration)
                    };
                    cx.notify();
                });
            })
            .child(duration.label())
            .child(chevron_icon(px(16.), look.muted, dur_open));

        let mut dur_wrap = div().relative().w_full().child(dur_btn);
        if dur_open {
            let st_out = state.clone();
            let mut menu = div()
                .min_w(px(220.))
                .w_full()
                .p(px(5.))
                .rounded(look.menu_radius)
                .bg(look.overlay)
                .shadow(look.menu_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(move |_, _, cx| {
                    st_out.update(cx, |s, cx| {
                        if s.open_menu == Some(OpenMenu::Duration) {
                            s.open_menu = None;
                            cx.notify();
                        }
                    });
                });
            for opt in BillingDuration::ALL {
                let sel = opt == duration;
                let st_p = state.clone();
                let cb_p = on_change_cb.clone();
                let h_bg = look.hover;
                menu = menu.child(
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("dur-{}", opt.id()),
                        )))
                        .role(Role::MenuItem)
                        .aria_label(opt.label())
                        .test_support()
                        .py(px(8.))
                        .px(px(10.))
                        .rounded(theme.radius_sm + px(1.))
                        .hover(move |s| s.bg(h_bg))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .text_size(px(13.5))
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_p.update(cx, |s, cx| {
                                s.duration = opt;
                                s.open_menu = None;
                                cx.notify();
                            });
                            notify_change(&st_p, &cb_p, window, cx);
                        })
                        .child(opt.label())
                        .when(sel, |d| d.child(check_icon(look.ink))),
                );
            }
            dur_wrap = dur_wrap.child(
                deferred(div().absolute().top(px(46.)).left_0().right_0().child(menu))
                    .with_priority(3),
            );
        }

        let field_box = |lbl: &'static str, ctrl: AnyElement| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(7.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.text)
                        .child(lbl),
                )
                .child(ctrl)
        };

        let fields = div()
            .w_full()
            .p(px(10.))
            .rounded(look.inset_radius)
            .bg(look.inset)
            .flex()
            .when(narrow, |d| d.flex_col())
            .gap(px(10.))
            .child(field_box("Start date", date_wrap.into_any_element()))
            .child(field_box("Duration", dur_wrap.into_any_element()));

        // Table
        let mut table = div().mt(px(6.)).w_full().flex().flex_col();
        if !narrow {
            table = table.child(
                div()
                    .w_full()
                    .min_h(px(40.))
                    .pt(px(6.))
                    .pr(px(4.))
                    .pb(px(6.))
                    .pl(px(6.))
                    .border_b_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child(
                        div()
                            .flex_grow(1.15)
                            .flex_basis(px(0.))
                            .min_w_0()
                            .child("Name"),
                    )
                    .child(
                        div()
                            .flex_grow(0.85)
                            .flex_basis(px(0.))
                            .min_w_0()
                            .child("Repeats"),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(216.))
                            .pr(px(30.))
                            .flex()
                            .justify_end()
                            .child("Price"),
                    ),
            );
        }

        if lines.is_empty() {
            table = table.child(
                div()
                    .py(px(16.))
                    .px(px(6.))
                    .text_size(px(13.))
                    .text_color(look.muted)
                    .child("No products yet – add one below."),
            );
        } else {
            for line in &lines {
                let lid = line.id.clone();
                let is_hov = hovered_row.as_ref() == Some(&lid);
                let is_editing = editing_line.as_ref() == Some(&lid);

                // Name col
                let mut name_cell = div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w_0()
                    .when(!narrow, |d| d.flex_grow(1.15).flex_basis(px(0.)));
                match line.kind {
                    ScheduleLineKind::Discount { .. } => {
                        name_cell = name_cell.child(
                            div()
                                .flex_none()
                                .w(px(22.))
                                .h(px(22.))
                                .rounded(look.sm_radius)
                                .bg(look.inset)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(discount_icon(px(13.), look.text)),
                        );
                    }
                    ScheduleLineKind::Minimum { .. } => {
                        name_cell = name_cell.child(
                            div()
                                .flex_none()
                                .w(px(22.))
                                .h(px(22.))
                                .rounded(look.sm_radius)
                                .bg(look.inset)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(minimum_icon(px(13.), look.text)),
                        );
                    }
                    ScheduleLineKind::Product { .. } => {}
                }
                name_cell = name_cell.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(look.ink)
                        .child(line.name.clone()),
                );

                // Repeats col
                let repeats_cell: Option<AnyElement> = if narrow {
                    None
                } else {
                    Some(match line.kind {
                        ScheduleLineKind::Product { repeat, .. } => {
                            let rep_open = open_menu == Some(OpenMenu::Repeat(lid.clone()));
                            let st_rb = state.clone();
                            let lid_rb = lid.clone();
                            let h_bg = look.hover;
                            let ink_c = look.ink;

                            let rbtn = div()
                                .id(ElementId::from((self.id.clone(), format!("rep-{lid}"))))
                                .role(Role::Button)
                                .aria_label(SharedString::from(format!(
                                    "{} repeats: {}",
                                    line.name,
                                    repeat.label()
                                )))
                                .test_support()
                                .h(px(24.))
                                .ml(px(-6.))
                                .pl(px(6.))
                                .pr(px(4.))
                                .rounded((theme.radius_sm - px(1.)).max(px(0.)))
                                .when(rep_open, |d| d.bg(look.hover).text_color(look.ink))
                                .hover(move |s| s.bg(h_bg).text_color(ink_c))
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .text_size(px(14.))
                                .text_color(look.text)
                                .whitespace_nowrap()
                                .cursor(CursorStyle::PointingHand)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    st_rb.update(cx, |s, cx| {
                                        let key = OpenMenu::Repeat(lid_rb.clone());
                                        s.open_menu = if s.open_menu.as_ref() == Some(&key) {
                                            None
                                        } else {
                                            Some(key)
                                        };
                                        cx.notify();
                                    });
                                })
                                .child(repeat_icon(look.muted))
                                .child(repeat.label())
                                .child(chevron_icon(px(12.), look.muted, rep_open));

                            let mut rw = div()
                                .relative()
                                .flex_grow(0.85)
                                .flex_basis(px(0.))
                                .min_w_0()
                                .flex()
                                .items_center()
                                .child(rbtn);

                            if rep_open {
                                let st_out = state.clone();
                                let mut rmenu = div()
                                    .min_w(px(180.))
                                    .p(px(5.))
                                    .rounded(look.menu_radius)
                                    .bg(look.overlay)
                                    .shadow(look.menu_shadow.clone())
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .on_mouse_down_out(move |_, _, cx| {
                                        st_out.update(cx, |s, cx| {
                                            s.open_menu = None;
                                            cx.notify();
                                        });
                                    });
                                for opt in BillingRepeat::ALL {
                                    let sel = opt == repeat;
                                    let st_opt = state.clone();
                                    let cb_opt = on_change_cb.clone();
                                    let lid_opt = lid.clone();
                                    let h_bg2 = look.hover;
                                    rmenu = rmenu.child(
                                        div()
                                            .id(ElementId::from((
                                                self.id.clone(),
                                                format!("rep-{lid}-{}", opt.label()),
                                            )))
                                            .role(Role::MenuItem)
                                            .aria_label(opt.label())
                                            .test_support()
                                            .py(px(8.))
                                            .px(px(10.))
                                            .rounded(theme.radius_sm + px(1.))
                                            .hover(move |s| s.bg(h_bg2))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(10.))
                                            .text_size(px(13.5))
                                            .text_color(look.ink)
                                            .cursor(CursorStyle::PointingHand)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click(move |_, window, cx| {
                                                st_opt.update(cx, |s, cx| {
                                                    for l in &mut s.lines {
                                                        if l.id == lid_opt
                                                            && let ScheduleLineKind::Product {
                                                                repeat,
                                                                ..
                                                            } = &mut l.kind
                                                        {
                                                            *repeat = opt;
                                                        }
                                                    }
                                                    s.open_menu = None;
                                                    cx.notify();
                                                });
                                                notify_change(&st_opt, &cb_opt, window, cx);
                                            })
                                            .child(opt.label())
                                            .when(sel, |d| d.child(check_icon(look.ink))),
                                    );
                                }
                                rw = rw.child(
                                    deferred(div().absolute().top(px(30.)).left_0().child(rmenu))
                                        .with_priority(3),
                                );
                            }
                            rw.into_any_element()
                        }
                        ScheduleLineKind::Discount { .. } => div()
                            .flex_grow(0.85)
                            .flex_basis(px(0.))
                            .min_w_0()
                            .text_size(px(13.))
                            .text_color(look.muted)
                            .child("Whole phase")
                            .into_any_element(),
                        ScheduleLineKind::Minimum { .. } => div()
                            .flex_grow(0.85)
                            .flex_basis(px(0.))
                            .min_w_0()
                            .text_size(px(13.))
                            .text_color(look.muted)
                            .child("Per phase")
                            .into_any_element(),
                    })
                };

                // Price / value cell
                let (val_num, prefix, suffix, unit_lbl, timing_opt) = match line.kind {
                    ScheduleLineKind::Product {
                        repeat,
                        price,
                        timing,
                    } => (
                        price,
                        Some(currency.as_ref()),
                        None,
                        format!("/ {}", repeat.unit_suffix()),
                        Some(timing),
                    ),
                    ScheduleLineKind::Discount { percent } => {
                        (percent, None, Some("%"), "off".to_owned(), None)
                    }
                    ScheduleLineKind::Minimum { amount } => (
                        amount,
                        Some(currency.as_ref()),
                        None,
                        "minimum".to_owned(),
                        None,
                    ),
                };

                let formatted_num = format_num_bs(val_num, if suffix.is_some() { 0 } else { 2 });
                let st_ed = state.clone();
                let lid_ed = lid.clone();
                let num_inp_ed = num_input.clone();
                let h_bg_num = look.hover;

                let num_widget: AnyElement = if is_editing {
                    div()
                        .w(px(76.))
                        .px(px(4.))
                        .py(px(2.))
                        .rounded((theme.radius_sm - px(1.)).max(px(0.)))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.card_line)
                        .font(tnum_font.clone())
                        .text_size(px(14.))
                        .text_color(look.ink)
                        .child(Input::new(&num_input))
                        .into_any_element()
                } else {
                    div()
                        .id(ElementId::from((self.id.clone(), format!("num-{lid}"))))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("{} price", line.name)))
                        .test_support()
                        .py(px(1.))
                        .px(px(2.))
                        .rounded((theme.radius_sm - px(1.)).max(px(0.)))
                        .hover(move |s| s.bg(h_bg_num))
                        .font(tnum_font.clone())
                        .text_size(px(14.))
                        .line_height(px(18.))
                        .text_color(look.ink)
                        .cursor(CursorStyle::IBeam)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            st_ed.update(cx, |s, cx| {
                                s.editing_line = Some(lid_ed.clone());
                                cx.notify();
                            });
                            num_inp_ed.update(cx, |inp, cx| {
                                inp.set_value(format!("{val_num}"), window, cx);
                                inp.focus(window, cx);
                            });
                        })
                        .child(format!(
                            "{}{formatted_num}{}",
                            prefix.unwrap_or(""),
                            suffix.unwrap_or("")
                        ))
                        .into_any_element()
                };

                let st_rem = state.clone();
                let cb_rem = on_change_cb.clone();
                let lid_rem = lid.clone();
                let h_bg_rem = look.hover;
                let ink_rem = look.ink;
                let remove_btn = div()
                    .id(ElementId::from((self.id.clone(), format!("rem-{lid}"))))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("Remove {}", line.name)))
                    .test_support()
                    .flex_none()
                    .w(px(24.))
                    .h(px(24.))
                    .ml(px(4.))
                    .rounded(look.sm_radius)
                    .when(!is_hov && !narrow, |d| d.opacity(0.0))
                    .hover(move |s| s.bg(h_bg_rem).text_color(ink_rem))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        st_rem.update(cx, |s, cx| {
                            s.lines.retain(|l| l.id != lid_rem);
                            cx.notify();
                        });
                        notify_change(&st_rem, &cb_rem, window, cx);
                    })
                    .child(x_icon(look.muted));

                let mut price_col = div()
                    .when(!narrow, |d| d.flex_none().w(px(216.)).items_end())
                    .when(narrow, |d| d.w_full().items_start())
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .whitespace_nowrap()
                            .child(num_widget)
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(look.muted)
                                    .child(unit_lbl),
                            )
                            .child(remove_btn),
                    );

                if let Some(timing) = timing_opt {
                    let tim_open = open_menu == Some(OpenMenu::Timing(lid.clone()));
                    let st_tb = state.clone();
                    let lid_tb = lid.clone();
                    let h_bg_t = look.hover;
                    let ink_t = look.ink;

                    let tbtn = div()
                        .id(ElementId::from((self.id.clone(), format!("tim-{lid}"))))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!(
                            "{} billed: {}",
                            line.name,
                            timing.label()
                        )))
                        .test_support()
                        .h(px(20.))
                        .pl(px(4.))
                        .pr(px(2.))
                        .rounded((theme.radius_sm - px(1.)).max(px(0.)))
                        .when(tim_open, |d| d.bg(look.hover).text_color(look.ink))
                        .hover(move |s| s.bg(h_bg_t).text_color(ink_t))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_tb.update(cx, |s, cx| {
                                let key = OpenMenu::Timing(lid_tb.clone());
                                s.open_menu = if s.open_menu.as_ref() == Some(&key) {
                                    None
                                } else {
                                    Some(key)
                                };
                                cx.notify();
                            });
                        })
                        .child(timing.label())
                        .child(chevron_icon(px(12.), look.muted, tim_open));

                    let mut tw = div()
                        .relative()
                        .when(!narrow, |d| d.mr(px(28.)))
                        .when(narrow, |d| d.ml(px(-4.)))
                        .child(tbtn);

                    if tim_open {
                        let st_out = state.clone();
                        let mut tmenu = div()
                            .min_w(px(180.))
                            .p(px(5.))
                            .rounded(look.menu_radius)
                            .bg(look.overlay)
                            .shadow(look.menu_shadow.clone())
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .on_mouse_down_out(move |_, _, cx| {
                                st_out.update(cx, |s, cx| {
                                    s.open_menu = None;
                                    cx.notify();
                                });
                            });
                        for opt in [BillingTiming::Advance, BillingTiming::Arrears] {
                            let sel = opt == timing;
                            let st_o = state.clone();
                            let cb_o = on_change_cb.clone();
                            let lid_o = lid.clone();
                            let h_bg2 = look.hover;
                            tmenu = tmenu.child(
                                div()
                                    .id(ElementId::from((
                                        self.id.clone(),
                                        format!("tim-{lid}-{}", opt.label()),
                                    )))
                                    .role(Role::MenuItem)
                                    .aria_label(opt.label())
                                    .test_support()
                                    .py(px(8.))
                                    .px(px(10.))
                                    .rounded(theme.radius_sm + px(1.))
                                    .hover(move |s| s.bg(h_bg2))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.))
                                    .text_size(px(13.5))
                                    .text_color(look.ink)
                                    .cursor(CursorStyle::PointingHand)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        st_o.update(cx, |s, cx| {
                                            for l in &mut s.lines {
                                                if l.id == lid_o
                                                    && let ScheduleLineKind::Product {
                                                        timing, ..
                                                    } = &mut l.kind
                                                {
                                                    *timing = opt;
                                                }
                                            }
                                            s.open_menu = None;
                                            cx.notify();
                                        });
                                        notify_change(&st_o, &cb_o, window, cx);
                                    })
                                    .child(opt.label())
                                    .when(sel, |d| d.child(check_icon(look.ink))),
                            );
                        }
                        tw = tw.child(
                            deferred(div().absolute().top(px(26.)).right_0().child(tmenu))
                                .with_priority(3),
                        );
                    }
                    price_col = price_col.child(tw);
                }

                let st_hov = state.clone();
                let lid_hov = lid.clone();
                let row = div()
                    .id(ElementId::from((self.id.clone(), format!("row-{lid}"))))
                    .w_full()
                    .min_h(px(52.))
                    .pt(px(6.))
                    .pr(px(4.))
                    .pb(px(6.))
                    .pl(px(6.))
                    .border_b_1()
                    .border_color(look.line)
                    .flex()
                    .when(narrow, |d| d.flex_col().gap(px(2.)))
                    .when(!narrow, |d| d.items_center().gap(px(14.)))
                    .text_size(px(14.))
                    .on_hover(move |h, _, cx| {
                        st_hov.update(cx, |s, cx| {
                            if *h {
                                s.hovered_row = Some(lid_hov.clone());
                            } else if s.hovered_row.as_ref() == Some(&lid_hov) {
                                s.hovered_row = None;
                            }
                            cx.notify();
                        });
                    })
                    .child(name_cell)
                    .when_some(repeats_cell, |d, rc| d.child(rc))
                    .child(price_col);

                table = table.child(row);
            }
        }

        // Actions bar: Add product + Add discount + Add minimum
        let prod_open = open_menu == Some(OpenMenu::Product);
        let st_pb = state.clone();
        let h_bg_btn = look.hover;
        let add_prod_btn = div()
            .id(ElementId::from((self.id.clone(), "add-product")))
            .role(Role::Button)
            .aria_label("Add product")
            .test_support()
            .h(px(40.))
            .px(px(14.))
            .rounded(look.ctrl_radius)
            .bg(look.card)
            .shadow(look.ctrl_shadow.clone())
            .hover(move |s| s.bg(h_bg_btn))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.5))
            .text_color(look.ink)
            .whitespace_nowrap()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_pb.update(cx, |s, cx| {
                    s.open_menu = if s.open_menu == Some(OpenMenu::Product) {
                        None
                    } else {
                        Some(OpenMenu::Product)
                    };
                    cx.notify();
                });
            })
            .child(plus_icon(look.text))
            .child("Add product");

        let mut add_prod_wrap = div().relative().child(add_prod_btn);
        if prod_open {
            let st_out = state.clone();
            let mut pmenu = div()
                .min_w(px(220.))
                .p(px(5.))
                .rounded(look.menu_radius)
                .bg(look.overlay)
                .shadow(look.menu_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(move |_, _, cx| {
                    st_out.update(cx, |s, cx| {
                        if s.open_menu == Some(OpenMenu::Product) {
                            s.open_menu = None;
                            cx.notify();
                        }
                    });
                });
            if self.catalog.is_empty() {
                pmenu = pmenu.child(
                    div()
                        .py(px(6.))
                        .px(px(8.))
                        .text_size(px(13.))
                        .text_color(look.muted)
                        .child("No products to add"),
                );
            } else {
                for (idx, item) in self.catalog.iter().enumerate() {
                    let st_add = state.clone();
                    let cb_add = on_change_cb.clone();
                    let it_c = item.clone();
                    let h_bg2 = look.hover;
                    let sub = format!(
                        "{} · {}",
                        format_money_bs(item.price, currency.as_ref()),
                        item.repeat.label().to_lowercase()
                    );
                    pmenu = pmenu.child(
                        div()
                            .id(ElementId::from((self.id.clone(), format!("cat-{idx}"))))
                            .role(Role::MenuItem)
                            .aria_label(item.name.clone())
                            .test_support()
                            .py(px(8.))
                            .px(px(10.))
                            .rounded(theme.radius_sm + px(1.))
                            .hover(move |s| s.bg(h_bg2))
                            .flex()
                            .flex_col()
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_add.update(cx, |s, cx| {
                                    let mut prods: Vec<ScheduleLine> = s
                                        .lines
                                        .iter()
                                        .filter(|l| l.is_product())
                                        .cloned()
                                        .collect();
                                    let rest: Vec<ScheduleLine> = s
                                        .lines
                                        .iter()
                                        .filter(|l| !l.is_product())
                                        .cloned()
                                        .collect();
                                    prods.push(ScheduleLine::product(
                                        next_line_id(),
                                        it_c.name.clone(),
                                        it_c.repeat,
                                        it_c.price,
                                        BillingTiming::Advance,
                                    ));
                                    prods.extend(rest);
                                    s.lines = prods;
                                    s.open_menu = None;
                                    cx.notify();
                                });
                                notify_change(&st_add, &cb_add, window, cx);
                            })
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .text_color(look.ink)
                                    .child(item.name.clone()),
                            )
                            .child(
                                div()
                                    .mt(px(1.))
                                    .text_size(px(12.))
                                    .text_color(look.muted)
                                    .child(sub),
                            ),
                    );
                }
            }
            add_prod_wrap = add_prod_wrap.child(
                deferred(div().absolute().bottom(px(46.)).left_0().child(pmenu)).with_priority(3),
            );
        }

        let st_disc = state.clone();
        let cb_disc = on_change_cb.clone();
        let mut add_disc_btn = div()
            .id(ElementId::from((self.id.clone(), "add-discount")))
            .role(Role::Button)
            .aria_label("Add discount")
            .test_support()
            .h(px(40.))
            .px(px(14.))
            .rounded(look.ctrl_radius)
            .bg(look.card)
            .shadow(look.ctrl_shadow.clone())
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.5))
            .text_color(look.ink)
            .whitespace_nowrap()
            .child(discount_icon(px(16.), look.text))
            .child("Add discount");
        if has_discount {
            add_disc_btn = add_disc_btn.opacity(0.45);
        } else {
            add_disc_btn = add_disc_btn
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(h_bg_btn))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    st_disc.update(cx, |s, cx| {
                        s.lines
                            .push(ScheduleLine::discount(next_line_id(), "Discount", 10.0));
                        cx.notify();
                    });
                    notify_change(&st_disc, &cb_disc, window, cx);
                });
        }

        let st_min = state.clone();
        let cb_min = on_change_cb.clone();
        let mut add_min_btn = div()
            .id(ElementId::from((self.id.clone(), "add-minimum")))
            .role(Role::Button)
            .aria_label("Add minimum")
            .test_support()
            .h(px(40.))
            .px(px(14.))
            .rounded(look.ctrl_radius)
            .bg(look.card)
            .shadow(look.ctrl_shadow)
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(13.5))
            .text_color(look.ink)
            .whitespace_nowrap()
            .child(minimum_icon(px(16.), look.text))
            .child("Add minimum");
        if has_minimum {
            add_min_btn = add_min_btn.opacity(0.45);
        } else {
            add_min_btn = add_min_btn
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(h_bg_btn))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    st_min.update(cx, |s, cx| {
                        s.lines.push(ScheduleLine::minimum(
                            next_line_id(),
                            "Minimum commitment",
                            10_000.0,
                        ));
                        cx.notify();
                    });
                    notify_change(&st_min, &cb_min, window, cx);
                });
        }

        let mut actions = div()
            .mt(px(12.))
            .p(px(10.))
            .rounded(look.inset_radius)
            .bg(look.inset)
            .flex()
            .items_center()
            .when(narrow, |d| d.flex_wrap())
            .gap(px(8.))
            .child(add_prod_wrap);
        if !narrow {
            actions = actions.child(div().flex_1());
        }
        actions = actions.child(add_disc_btn).child(add_min_btn);

        let card = div()
            .w_full()
            .p(px(12.))
            .border_1()
            .border_color(look.card_line)
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow)
            .flex()
            .flex_col()
            .child(summary)
            .child(fields)
            .child(table)
            .child(actions);

        // Totals footer
        let phase_lbl = if duration.months() > 0 {
            format!("Phase total ({})", duration.label())
        } else {
            "Phase total".to_owned()
        };
        let totals = div()
            .w_full()
            .pt(px(12.))
            .px(px(10.))
            .pb(px(6.))
            .flex()
            .flex_wrap()
            .justify_between()
            .gap(px(12.))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.muted)
            .child(
                div().flex().items_center().child("First invoice").child(
                    div()
                        .ml(px(4.))
                        .font(tnum_font.clone())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .whitespace_nowrap()
                        .child(format_money_bs(first_inv, currency.as_ref())),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(phase_lbl)
                    .child(
                        div()
                            .ml(px(4.))
                            .font(tnum_font)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .whitespace_nowrap()
                            .child(format_money_bs(phase_total, currency.as_ref())),
                    )
                    .when(min_applies, |d| {
                        d.child(
                            div()
                                .ml(px(6.))
                                .text_size(px(12.))
                                .text_color(look.grad_text)
                                .child("minimum applies"),
                        )
                    }),
            );

        let st_root = state.clone();
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - b.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| s.root_width.set(b.size.width));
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
            .max_w(MAX_WIDTH)
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(div().pt(px(10.)).px(px(10.)).pb(px(12.)).child(title_el))
            .child(card)
            .child(totals)
    }
}

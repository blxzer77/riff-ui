//! riff-uiux `InvoiceCreditNote`: dual-sheet Invoice & Credit Note workspace
//! with segmented view switching, stacked paper chrome, conic-gradient brand
//! mark, grouped line items, selectable/editable credit adjustments, and
//! issuing workflow.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit, ParentElement as _,
    PathBuilder, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Subscription,
    TestSupportExt as _, Window, canvas, div, img, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{format_grouped, tabular_figures, tracked_text_el};
use crate::theme::RiffTheme;
use style::{LOGO_SIZE, Look, MAX_WIDTH, NARROW_BP, rasterize_conic_logo};

/// Seller or buyer address block for [`InvoiceCreditNote`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvoiceParty {
    pub name: SharedString,
    pub lines: Vec<SharedString>,
}

impl InvoiceParty {
    pub fn new(
        name: impl Into<SharedString>,
        lines: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            name: name.into(),
            lines: lines.into_iter().map(Into::into).collect(),
        }
    }

    pub fn default_seller() -> Self {
        Self::new(
            "Lumen Labs, Inc.",
            ["48 Harbour Street", "Bristol", "BS1 4RN", "United Kingdom"],
        )
    }

    pub fn default_buyer() -> Self {
        Self::new(
            "Northwind Logistics GmbH",
            ["Speicherstraße 12", "Hamburg", "20457", "Germany"],
        )
    }
}

/// One billed line item in [`InvoiceCreditNote`].
#[derive(Clone, Debug, PartialEq)]
pub struct InvoiceLine {
    pub id: SharedString,
    pub name: SharedString,
    pub qty: f64,
    pub rate: f64,
    pub tax: f64,
    pub group: Option<SharedString>,
}

impl InvoiceLine {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        qty: f64,
        rate: f64,
        tax: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            qty,
            rate,
            tax,
            group: None,
        }
    }

    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
}

/// Built-in default invoice lines matching riff-uiux.
pub fn default_invoice_lines() -> Vec<InvoiceLine> {
    vec![
        InvoiceLine::new("plan", "Growth plan", 1.0, 1250.0, 0.2),
        InvoiceLine::new("seats", "Extra seats", 12.0, 40.0, 0.2),
        InvoiceLine::new("api", "API calls (per 1k)", 18420.0, 0.42, 0.2).group("Metered usage"),
    ]
}

/// Active sheet tab in [`InvoiceCreditNote`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InvoiceView {
    #[default]
    Invoice,
    Credit,
}

/// One credited line reported to `on_issue`.
#[derive(Clone, Debug, PartialEq)]
pub struct IssuedCreditLine {
    pub id: SharedString,
    pub name: SharedString,
    pub amount: f64,
    pub tax: f64,
}

pub type IssueHandler = Rc<dyn Fn(&[IssuedCreditLine], f64, &mut Window, &mut App) + 'static>;

/// Deterministic state overrides for stories and tests.
#[doc(hidden)]
#[derive(Clone, Debug, Default)]
pub struct InvoiceCreditPin {
    pub view: Option<InvoiceView>,
    pub issued: Option<bool>,
}

/// Rounds to 2 decimal places, normalizing `-0.0` to `0.0`.
pub(crate) fn round2(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let r = (x * 100.0).round() / 100.0;
    if r == 0.0 { 0.0 } else { r }
}

/// Computes `round2(qty * rate)`, or `0.0` when either value is non-finite.
pub(crate) fn line_total(line: &InvoiceLine) -> f64 {
    if !line.qty.is_finite() || !line.rate.is_finite() {
        return 0.0;
    }
    round2(line.qty * line.rate)
}

/// Computes `(subtotal, tax, total)` for a slice of invoice lines.
pub(crate) fn compute_invoice_totals(lines: &[InvoiceLine]) -> (f64, f64, f64) {
    let mut sub = 0.0;
    let mut tax = 0.0;
    for l in lines {
        let amt = line_total(l);
        sub += amt;
        if l.tax.is_finite() {
            tax += amt * l.tax;
        }
    }
    let sub = round2(sub);
    let tax = round2(tax);
    (sub, tax, round2(sub + tax))
}

/// Clamps a user-entered credit amount into `[min(0, original), max(0, original)]`.
pub(crate) fn clamp_credit_amount(raw: f64, original: f64) -> f64 {
    if !raw.is_finite() || !original.is_finite() {
        return 0.0;
    }
    let lo = 0.0_f64.min(original);
    let hi = 0.0_f64.max(original);
    round2(raw.clamp(lo, hi))
}

/// Resolves `(symbol, iso_code)` from a currency symbol or 3-letter ISO code.
pub(crate) fn currency_parts(currency: &str) -> (&str, &str) {
    match currency {
        "$" | "USD" => ("$", "USD"),
        "EUR" => ("€", "EUR"),
        "GBP" => ("£", "GBP"),
        "JPY" => ("¥", "JPY"),
        s if s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase()) => (s, s),
        s => (s, ""),
    }
}

/// Formats a finite floating-point number with thousands separators and
/// `min_dec..=max_dec` fractional digits; returns `"—"` for non-finite values.
pub(crate) fn format_grouped_f64(value: f64, min_dec: usize, max_dec: usize) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    let neg = value < 0.0 && value.abs() >= 0.5 * 10.0_f64.powi(-(max_dec as i32));
    let abs = if neg { value.abs() } else { value.max(0.0) };
    let raw = format!("{abs:.prec$}", prec = max_dec);
    let (int_part, frac_opt) = match raw.split_once('.') {
        Some((i, f)) => {
            let mut end = f.len();
            while end > min_dec && f.as_bytes()[end - 1] == b'0' {
                end -= 1;
            }
            if end == 0 {
                (i, None)
            } else {
                (i, Some(&f[..end]))
            }
        }
        None => (raw.as_str(), None),
    };
    let grouped = match int_part.parse::<u64>() {
        Ok(n) => format_grouped(n),
        Err(_) => int_part.to_owned(),
    };
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.push_str(&grouped);
    if let Some(f) = frac_opt {
        out.push('.');
        out.push_str(f);
    }
    out
}

fn format_currency_prec(value: f64, currency: &str, min_dec: usize, max_dec: usize) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    let (sym, _) = currency_parts(currency);
    let neg = value < 0.0 && value.abs() >= 0.5 * 10.0_f64.powi(-(max_dec as i32));
    let abs = if neg { value.abs() } else { value.max(0.0) };
    let num = format_grouped_f64(abs, min_dec, max_dec);
    let sep = if sym.len() == 3 && sym.bytes().all(|b| b.is_ascii_uppercase()) {
        " "
    } else {
        ""
    };
    if neg {
        format!("-{sym}{sep}{num}")
    } else {
        format!("{sym}{sep}{num}")
    }
}

pub(crate) fn format_money(value: f64, currency: &str) -> String {
    format_currency_prec(value, currency, 2, 2)
}

pub(crate) fn format_rate(value: f64, currency: &str) -> String {
    format_currency_prec(value, currency, 2, 4)
}

pub(crate) fn format_qty(value: f64) -> String {
    format_grouped_f64(value, 0, 2)
}

pub(crate) fn format_tax(tax: f64) -> String {
    if !tax.is_finite() {
        return "—".to_owned();
    }
    format!("{}%", format_grouped_f64(tax * 100.0, 0, 2))
}

pub(crate) fn format_applied_total(value: f64, currency: &str) -> String {
    let base = format_money(value, currency);
    let (_, code) = currency_parts(currency);
    if code.is_empty() || base == "—" {
        base
    } else {
        format!("{base} {code}")
    }
}

fn parse_amount_text(text: &str) -> Option<f64> {
    let cleaned: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn download_icon(color: Hsla) -> AnyElement {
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
                    let stroke_w = px(1.8 * (b.size.width.as_f32() / 24.0).max(0.6));
                    let mut stem = PathBuilder::stroke(stroke_w);
                    stem.move_to(pt(12.0, 4.0));
                    stem.line_to(pt(12.0, 15.0));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, color);
                    }
                    let mut head = PathBuilder::stroke(stroke_w);
                    head.move_to(pt(7.5, 10.5));
                    head.line_to(pt(12.0, 15.0));
                    head.line_to(pt(16.5, 10.5));
                    if let Ok(p) = head.build() {
                        window.paint_path(p, color);
                    }
                    let mut tray = PathBuilder::stroke(stroke_w);
                    tray.move_to(pt(5.0, 19.5));
                    tray.line_to(pt(19.0, 19.5));
                    if let Ok(p) = tray.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn credit_arrow_icon(color: Hsla) -> AnyElement {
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
                    let stroke_w = px(1.8 * (b.size.width.as_f32() / 24.0).max(0.6));
                    let mut arrow = PathBuilder::stroke(stroke_w);
                    arrow.move_to(pt(9.0, 14.0));
                    arrow.line_to(pt(4.5, 9.5));
                    arrow.line_to(pt(9.0, 5.0));
                    if let Ok(p) = arrow.build() {
                        window.paint_path(p, color);
                    }
                    let radii = point(b.size.width * (5.0 / 24.0), b.size.height * (5.0 / 24.0));
                    let mut curve = PathBuilder::stroke(stroke_w);
                    curve.move_to(pt(4.5, 9.5));
                    curve.line_to(pt(14.5, 9.5));
                    curve.arc_to(radii, px(0.), false, true, pt(14.5, 19.5));
                    curve.line_to(pt(12.0, 19.5));
                    if let Ok(p) = curve.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn check_mark_icon(color: Hsla) -> AnyElement {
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
                    let mut pb = PathBuilder::stroke(px(2.0));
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

struct InvoiceState {
    view: InvoiceView,
    issued: bool,
    checked: Vec<bool>,
    credits: Vec<f64>,
    amount_inputs: Vec<Entity<InputState>>,
    suppress_change: Rc<Cell<bool>>,
    root_width: Cell<Pixels>,
    logo_cache: Option<(u32, Arc<RenderImage>)>,
    last_dark: bool,
    _subs: Vec<Subscription>,
}

/// Interactive Invoice & Credit Note component matching riff-uiux.
#[derive(IntoElement)]
pub struct InvoiceCreditNote {
    id: ElementId,
    seller: InvoiceParty,
    buyer: InvoiceParty,
    invoice_no: SharedString,
    credit_no: SharedString,
    invoice_date: SharedString,
    due_date: SharedString,
    period: SharedString,
    lines: Vec<InvoiceLine>,
    currency: SharedString,
    default_view: InvoiceView,
    width: Option<Pixels>,
    on_issue: Option<IssueHandler>,
    pin: Option<InvoiceCreditPin>,
}

impl InvoiceCreditNote {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            seller: InvoiceParty::default_seller(),
            buyer: InvoiceParty::default_buyer(),
            invoice_no: "INV-2041".into(),
            credit_no: "CN-0117".into(),
            invoice_date: "1 Oct 2026".into(),
            due_date: "31 Oct 2026".into(),
            period: "1 Sep – 30 Sep 2026".into(),
            lines: default_invoice_lines(),
            currency: "$".into(),
            default_view: InvoiceView::Invoice,
            width: None,
            on_issue: None,
            pin: None,
        }
    }

    pub fn seller(mut self, seller: InvoiceParty) -> Self {
        self.seller = seller;
        self
    }

    pub fn buyer(mut self, buyer: InvoiceParty) -> Self {
        self.buyer = buyer;
        self
    }

    pub fn invoice_no(mut self, invoice_no: impl Into<SharedString>) -> Self {
        self.invoice_no = invoice_no.into();
        self
    }

    pub fn credit_no(mut self, credit_no: impl Into<SharedString>) -> Self {
        self.credit_no = credit_no.into();
        self
    }

    pub fn invoice_date(mut self, invoice_date: impl Into<SharedString>) -> Self {
        self.invoice_date = invoice_date.into();
        self
    }

    pub fn due_date(mut self, due_date: impl Into<SharedString>) -> Self {
        self.due_date = due_date.into();
        self
    }

    pub fn period(mut self, period: impl Into<SharedString>) -> Self {
        self.period = period.into();
        self
    }

    pub fn lines(mut self, lines: impl IntoIterator<Item = InvoiceLine>) -> Self {
        self.lines = lines.into_iter().collect();
        self
    }

    pub fn currency(mut self, currency: impl Into<SharedString>) -> Self {
        self.currency = currency.into();
        self
    }

    pub fn default_view(mut self, view: InvoiceView) -> Self {
        self.default_view = view;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_issue(
        mut self,
        handler: impl Fn(&[IssuedCreditLine], f64, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_issue = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: InvoiceCreditPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

struct SheetCtx<'a> {
    id: &'a ElementId,
    theme: &'a RiffTheme,
    look: &'a Look,
    narrow: bool,
    logo: Arc<RenderImage>,
    seller: &'a InvoiceParty,
    buyer: &'a InvoiceParty,
    invoice_no: &'a SharedString,
    credit_no: &'a SharedString,
    invoice_date: &'a SharedString,
    due_date: &'a SharedString,
    period: &'a SharedString,
    currency: &'a SharedString,
    lines: &'a [InvoiceLine],
}

fn has_party(party: &InvoiceParty) -> bool {
    !party.name.is_empty() || !party.lines.is_empty()
}

fn render_parties(ctx: &SheetCtx<'_>) -> Option<AnyElement> {
    let show_seller = has_party(ctx.seller);
    let show_buyer = has_party(ctx.buyer);
    if !show_seller && !show_buyer {
        return None;
    }

    let party_col = |label: &'static str, party: &InvoiceParty| {
        let mut col = div().flex_1().min_w_0().flex().flex_col().child(
            div()
                .mb(px(8.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(20.))
                .text_color(ctx.look.ink)
                .child(label),
        );
        if !party.name.is_empty() {
            col = col.child(
                div()
                    .text_size(px(14.))
                    .line_height(px(22.4))
                    .text_color(ctx.look.text)
                    .child(party.name.clone()),
            );
        }
        for line in &party.lines {
            col = col.child(
                div()
                    .text_size(px(14.))
                    .line_height(px(22.4))
                    .text_color(ctx.look.text)
                    .child(line.clone()),
            );
        }
        col
    };

    let mut row = div()
        .w_full()
        .mb(px(36.))
        .flex()
        .when(ctx.narrow, |d| d.flex_col())
        .gap(px(24.));
    if show_seller {
        row = row.child(party_col("From", ctx.seller));
    }
    if show_buyer {
        row = row.child(party_col("To", ctx.buyer));
    }
    Some(row.into_any_element())
}

fn render_term_row(
    label: &'static str,
    value: AnyElement,
    look: &Look,
    narrow: bool,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_baseline()
        .text_size(px(14.))
        .line_height(px(20.))
        .child(
            div()
                .flex_none()
                .w(if narrow { px(120.) } else { px(140.) })
                .text_color(look.muted)
                .child(label),
        )
        .child(div().flex_1().min_w_0().text_color(look.text).child(value))
        .into_any_element()
}

fn render_terms(rows: Vec<(&'static str, AnyElement)>, look: &Look, narrow: bool) -> AnyElement {
    let mut dl = div().w_full().flex().flex_col().gap(px(7.));
    for (label, value) in rows {
        dl = dl.child(render_term_row(label, value, look, narrow));
    }
    div()
        .w_full()
        .mb(px(36.))
        .flex()
        .flex_col()
        .child(
            div()
                .mb(px(8.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(20.))
                .text_color(look.ink)
                .child("Terms"),
        )
        .child(dl)
        .into_any_element()
}

fn render_brand(ctx: &SheetCtx<'_>) -> AnyElement {
    div()
        .flex_none()
        .pt(px(8.))
        .flex()
        .items_center()
        .gap(px(9.))
        .text_size(px(15.))
        .line_height(px(22.))
        .text_color(ctx.look.text)
        .child(
            img(ctx.logo.clone())
                .flex_none()
                .w(px(LOGO_SIZE))
                .h(px(LOGO_SIZE))
                .object_fit(ObjectFit::Contain),
        )
        .when(!ctx.seller.name.is_empty(), |d| {
            d.child(ctx.seller.name.clone())
        })
        .into_any_element()
}

fn render_invoice_sheet(ctx: &SheetCtx<'_>, window: &mut Window) -> AnyElement {
    let (subtotal, tax_total, inv_total) = compute_invoice_totals(ctx.lines);

    let big_size = if ctx.narrow { 30.0 } else { 40.0 };
    let title = div()
        .font_features(tabular_figures())
        .child(tracked_text_el(
            format_money(inv_total, ctx.currency),
            ctx.theme.font_family.clone(),
            px(big_size),
            px(big_size * 1.1),
            FontWeight::MEDIUM,
            px(big_size * -0.035),
            ctx.look.ink,
            window,
        ));

    let mut due_row = div()
        .mt(px(10.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(28.))
        .gap_y(px(6.))
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(ctx.look.text);
    if !ctx.due_date.is_empty() {
        due_row = due_row.child(format!("Due {}", ctx.due_date));
    }
    due_row = due_row.child(
        div()
            .text_color(ctx.look.accent)
            .cursor(CursorStyle::PointingHand)
            .child("Pay online"),
    );

    let head_left = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(title)
        .child(due_row);

    let head = if ctx.narrow {
        div()
            .w_full()
            .mb(px(28.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .child(render_brand(ctx))
            .child(head_left)
    } else {
        div()
            .w_full()
            .mb(px(40.))
            .flex()
            .justify_between()
            .items_start()
            .gap(px(16.))
            .child(head_left)
            .child(render_brand(ctx))
    };

    let mut term_rows = Vec::new();
    if !ctx.invoice_no.is_empty() {
        term_rows.push((
            "Invoice no",
            div()
                .font_features(tabular_figures())
                .text_color(ctx.look.accent)
                .child(ctx.invoice_no.clone())
                .into_any_element(),
        ));
    }
    if !ctx.invoice_date.is_empty() {
        term_rows.push((
            "Invoice date",
            div().child(ctx.invoice_date.clone()).into_any_element(),
        ));
    }
    if !ctx.due_date.is_empty() {
        term_rows.push((
            "Due date",
            div().child(ctx.due_date.clone()).into_any_element(),
        ));
    }
    if !ctx.period.is_empty() {
        term_rows.push((
            "Billing period",
            div().child(ctx.period.clone()).into_any_element(),
        ));
    }
    let terms = render_terms(term_rows, ctx.look, ctx.narrow);

    // Table header: Name (left), Qty (left), Rate (right), Tax (right), Price (right)
    let mut table = div().w_full().flex().flex_col().text_size(px(14.)).child(
        div()
            .w_full()
            .pb(px(12.))
            .border_b_1()
            .border_color(ctx.look.line)
            .flex()
            .items_center()
            .gap(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ctx.look.ink)
            .child(div().flex_1().min_w_0().child("Name"))
            .child(div().flex_none().w(px(76.)).child("Qty"))
            .when(!ctx.narrow, |d| {
                d.child(
                    div()
                        .flex_none()
                        .w(px(104.))
                        .flex()
                        .justify_end()
                        .child("Rate"),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(64.))
                        .flex()
                        .justify_end()
                        .child("Tax"),
                )
            })
            .child(
                div()
                    .flex_none()
                    .w(px(108.))
                    .flex()
                    .justify_end()
                    .child("Price"),
            ),
    );

    if ctx.lines.is_empty() {
        table = table.child(
            div()
                .w_full()
                .py(px(14.))
                .border_b_1()
                .border_color(ctx.look.line)
                .text_color(ctx.look.muted)
                .child("No lines on this invoice"),
        );
    }

    let mut current_group: Option<&str> = None;
    for line in ctx.lines {
        if let Some(grp) = &line.group
            && current_group != Some(grp.as_ref())
        {
            current_group = Some(grp.as_ref());
            table = table.child(
                div()
                    .w_full()
                    .py(px(14.))
                    .border_b_1()
                    .border_color(ctx.look.line)
                    .text_color(ctx.look.ink)
                    .child(grp.clone()),
            );
        } else if line.group.is_none() {
            current_group = None;
        }

        let amt = line_total(line);
        table = table.child(
            div()
                .w_full()
                .py(px(14.))
                .border_b_1()
                .border_color(ctx.look.line)
                .flex()
                .items_center()
                .gap(px(12.))
                .text_color(ctx.look.text)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(line.group.is_some(), |d| d.pl(px(24.)))
                        .child(line.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(76.))
                        .font_features(tabular_figures())
                        .child(format_qty(line.qty)),
                )
                .when(!ctx.narrow, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .w(px(104.))
                            .flex()
                            .justify_end()
                            .font_features(tabular_figures())
                            .child(format_rate(line.rate, ctx.currency)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(64.))
                            .flex()
                            .justify_end()
                            .font_features(tabular_figures())
                            .child(format_tax(line.tax)),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(108.))
                        .flex()
                        .justify_end()
                        .font_features(tabular_figures())
                        .child(format_money(amt, ctx.currency)),
                ),
        );
    }

    let totals = div()
        .w(px(300.))
        .max_w_full()
        .ml_auto()
        .mt(px(22.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .text_size(px(14.))
        .line_height(px(20.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_color(ctx.look.muted).child("Subtotal"))
                .child(
                    div()
                        .font_features(tabular_figures())
                        .text_color(ctx.look.text)
                        .child(format_money(subtotal, ctx.currency)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_color(ctx.look.muted).child("Tax"))
                .child(
                    div()
                        .font_features(tabular_figures())
                        .text_color(ctx.look.text)
                        .child(format_money(tax_total, ctx.currency)),
                ),
        )
        .child(
            div()
                .mt(px(4.))
                .pt(px(14.))
                .border_t_1()
                .border_color(ctx.look.text)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ctx.look.text)
                        .child("Total"),
                )
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_features(tabular_figures())
                        .text_color(ctx.look.ink)
                        .child(format_money(inv_total, ctx.currency)),
                ),
        );

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(head)
        .when_some(render_parties(ctx), |d, parties| d.child(parties))
        .child(terms)
        .child(table)
        .child(totals)
        .into_any_element()
}

struct CreditData {
    issued: bool,
    checked: Vec<bool>,
    credits: Vec<f64>,
    amount_inputs: Vec<Entity<InputState>>,
    state: Entity<InvoiceState>,
    on_issue: Option<IssueHandler>,
}

fn render_credit_sheet(ctx: &SheetCtx<'_>, data: &CreditData, window: &mut Window) -> AnyElement {
    let mut credit_sub = 0.0;
    let mut credit_tax = 0.0;
    for (idx, line) in ctx.lines.iter().enumerate() {
        if data.checked.get(idx).copied().unwrap_or(true) {
            let amt = data
                .credits
                .get(idx)
                .copied()
                .unwrap_or_else(|| line_total(line));
            credit_sub += amt;
            if line.tax.is_finite() {
                credit_tax += amt * line.tax;
            }
        }
    }
    let credit_sub = round2(credit_sub);
    let credit_tax = round2(credit_tax);
    let credit_total = round2(credit_sub + credit_tax);
    let (sym, _) = currency_parts(ctx.currency);

    let big_size = if ctx.narrow { 30.0 } else { 40.0 };
    let title = tracked_text_el(
        "Credit note",
        ctx.theme.font_family.clone(),
        px(big_size),
        px(big_size * 1.1),
        FontWeight::MEDIUM,
        px(big_size * -0.035),
        ctx.look.ink,
        window,
    );

    let credited_text = if ctx.invoice_date.is_empty() {
        format!("{} credited", format_money(credit_total, ctx.currency))
    } else {
        format!(
            "{} credited on {}",
            format_money(credit_total, ctx.currency),
            ctx.invoice_date
        )
    };

    let due_line = div()
        .mt(px(10.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(28.))
        .gap_y(px(6.))
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(ctx.look.text)
        .child(div().font_features(tabular_figures()).child(credited_text))
        .when(data.issued, |d| {
            d.child(
                div()
                    .ml(px(-16.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(ctx.look.badge_radius)
                    .bg(ctx.look.ok_bg)
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(16.))
                    .text_color(ctx.look.ok)
                    .child("Issued"),
            )
        });

    let head_left = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(title)
        .child(due_line);

    let head = if ctx.narrow {
        div()
            .w_full()
            .mb(px(28.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .child(render_brand(ctx))
            .child(head_left)
    } else {
        div()
            .w_full()
            .mb(px(40.))
            .flex()
            .justify_between()
            .items_start()
            .gap(px(16.))
            .child(head_left)
            .child(render_brand(ctx))
    };

    let st_ref = data.state.clone();
    let related_ref = div()
        .id(ElementId::from((ctx.id.clone(), "related-invoice")))
        .role(Role::Button)
        .aria_label(SharedString::from(format!(
            "Related invoice {}",
            ctx.invoice_no
        )))
        .test_support()
        .font_features(tabular_figures())
        .text_color(ctx.look.accent)
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            st_ref.update(cx, |s, cx| {
                s.view = InvoiceView::Invoice;
                cx.notify();
            });
        })
        .child(ctx.invoice_no.clone())
        .into_any_element();

    let mut term_rows = Vec::new();
    if !ctx.credit_no.is_empty() {
        term_rows.push((
            "Credit note no",
            div()
                .font_features(tabular_figures())
                .text_color(ctx.look.accent)
                .child(ctx.credit_no.clone())
                .into_any_element(),
        ));
    }
    if !ctx.invoice_no.is_empty() {
        term_rows.push(("Related invoice", related_ref));
    }
    if !ctx.period.is_empty() {
        term_rows.push((
            "Billing period",
            div().child(ctx.period.clone()).into_any_element(),
        ));
    }
    if !ctx.invoice_date.is_empty() {
        term_rows.push((
            "Date of issue",
            div().child(ctx.invoice_date.clone()).into_any_element(),
        ));
    }
    let terms = render_terms(term_rows, ctx.look, ctx.narrow);

    // Credit items card inside inset tray
    let mut card = div()
        .w_full()
        .px(px(14.))
        .py(px(4.))
        .rounded(ctx.look.credit_card_radius)
        .bg(ctx.look.paper)
        .border_1()
        .border_color(ctx.look.card_line)
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .min_h(px(46.))
                .border_b_1()
                .border_color(ctx.look.line)
                .flex()
                .items_center()
                .gap(px(14.))
                .text_size(px(13.5))
                .text_color(ctx.look.muted)
                .child(div().flex_none().w(px(22.)))
                .child(div().flex_1().min_w_0().child("Name"))
                .when(!ctx.narrow, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .w(px(92.))
                            .flex()
                            .justify_end()
                            .child("Total"),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .w(px(176.))
                        .flex()
                        .justify_end()
                        .child("Credit amount"),
                ),
        );

    if ctx.lines.is_empty() {
        card = card.child(
            div()
                .py(px(18.))
                .text_size(px(14.))
                .text_color(ctx.look.muted)
                .child("No lines to credit"),
        );
    }

    let line_count = ctx.lines.len();
    for (idx, line) in ctx.lines.iter().enumerate() {
        let is_checked = data.checked.get(idx).copied().unwrap_or(true);
        let orig = line_total(line);
        let credit_val = data.credits.get(idx).copied().unwrap_or(orig);
        let is_last = idx + 1 == line_count;

        let st_cb = data.state.clone();
        let issued_flag = data.issued;
        let checkbox = div()
            .id(ElementId::from((ctx.id.clone(), format!("chk-{idx}"))))
            .role(Role::CheckBox)
            .aria_label(SharedString::from(format!("Credit {}", line.name)))
            .aria_toggled(is_checked.into())
            .test_support()
            .flex_none()
            .w(px(20.))
            .h(px(20.))
            .rounded(ctx.look.check_radius)
            .when(is_checked, |d| d.bg(ctx.look.accent))
            .when(!is_checked, |d| {
                d.bg(ctx.look.inset)
                    .border_1()
                    .border_color(ctx.look.card_line)
            })
            .flex()
            .items_center()
            .justify_center()
            .when(!data.issued, |d| {
                d.cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        if issued_flag {
                            return;
                        }
                        st_cb.update(cx, |s, cx| {
                            if let Some(slot) = s.checked.get_mut(idx) {
                                *slot = !*slot;
                                cx.notify();
                            }
                        });
                    })
            })
            .when(is_checked, |d| {
                d.child(check_mark_icon(gpui_kit::rgb(0xffffff).into()))
            });

        let amount_box: AnyElement = if let Some(inp) = data.amount_inputs.get(idx)
            && is_checked
            && !data.issued
        {
            let inp_esc = inp.clone();
            let st_esc = data.state.clone();
            div()
                .flex_none()
                .min_w(px(150.))
                .w(px(176.))
                .max_w(px(220.))
                .h(px(44.))
                .px(px(14.))
                .rounded(ctx.look.amount_radius)
                .bg(ctx.look.paper)
                .shadow(ctx.look.amount_shadow.clone())
                .flex()
                .items_center()
                .gap(px(8.))
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    if ev.keystroke.key.as_str() == "escape" {
                        let cur = st_esc.read(cx).credits.get(idx).copied().unwrap_or(orig);
                        let suppress = st_esc.read(cx).suppress_change.clone();
                        suppress.set(true);
                        inp_esc.update(cx, |s, cx| {
                            s.set_value(format_grouped_f64(cur, 2, 2), window, cx);
                        });
                        suppress.set(false);
                    }
                })
                .child(
                    div()
                        .flex_none()
                        .text_size(px(14.5))
                        .text_color(ctx.look.muted)
                        .child(sym.to_owned()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_features(tabular_figures())
                        .text_size(px(14.5))
                        .text_color(ctx.look.ink)
                        .child(Input::new(inp)),
                )
                .into_any_element()
        } else {
            div()
                .flex_none()
                .min_w(px(150.))
                .w(px(176.))
                .max_w(px(220.))
                .h(px(44.))
                .px(px(14.))
                .rounded(ctx.look.amount_radius)
                .bg(ctx.look.paper)
                .shadow(ctx.look.amount_shadow.clone())
                .when(!is_checked || data.issued, |d| d.opacity(0.5))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(14.5))
                        .text_color(ctx.look.muted)
                        .child(sym.to_owned()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .justify_end()
                        .font_features(tabular_figures())
                        .text_size(px(14.5))
                        .text_color(ctx.look.ink)
                        .child(format_grouped_f64(credit_val, 2, 2)),
                )
                .into_any_element()
        };

        card = card.child(
            div()
                .w_full()
                .min_h(px(60.))
                .py(px(8.))
                .when(!is_last, |d| d.border_b_1().border_color(ctx.look.line))
                .flex()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .flex_none()
                        .w(px(22.))
                        .flex()
                        .items_center()
                        .child(checkbox),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.5))
                        .text_color(ctx.look.ink)
                        .when(!is_checked, |d| d.opacity(0.45))
                        .child(line.name.clone()),
                )
                .when(!ctx.narrow, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .w(px(92.))
                            .flex()
                            .justify_end()
                            .font_features(tabular_figures())
                            .text_size(px(14.5))
                            .text_color(ctx.look.ink)
                            .when(!is_checked, |e| e.opacity(0.45))
                            .child(format_money(orig, ctx.currency)),
                    )
                })
                .child(amount_box),
        );
    }

    let credit_tray = div()
        .w_full()
        .px(px(6.))
        .pb(px(6.))
        .rounded(ctx.look.credit_tray_radius)
        .bg(ctx.look.inset)
        .shadow(ctx.look.credit_tray_shadow.clone())
        .flex()
        .flex_col()
        .child(
            div()
                .pt(px(14.))
                .px(px(12.))
                .pb(px(12.))
                .text_size(px(15.))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(20.))
                .text_color(ctx.look.text)
                .child("Lines to credit"),
        )
        .child(card);

    let credit_neg_display = if credit_total > 0.0 {
        -credit_total
    } else {
        credit_total.abs()
    };

    let totals = div()
        .w(px(300.))
        .max_w_full()
        .ml_auto()
        .mt(px(22.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .text_size(px(14.))
        .line_height(px(20.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_color(ctx.look.muted).child("Subtotal"))
                .child(
                    div()
                        .font_features(tabular_figures())
                        .text_color(ctx.look.text)
                        .child(format_money(credit_sub, ctx.currency)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_color(ctx.look.muted).child("Tax"))
                .child(
                    div()
                        .font_features(tabular_figures())
                        .text_color(ctx.look.text)
                        .child(format_money(credit_tax, ctx.currency)),
                ),
        )
        .child(
            div()
                .mt(px(4.))
                .pt(px(14.))
                .border_t_1()
                .border_color(ctx.look.text)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ctx.look.text)
                        .child("Adjustment total"),
                )
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_features(tabular_figures())
                        .text_color(ctx.look.ink)
                        .child(format_money(credit_neg_display, ctx.currency)),
                ),
        )
        .child(
            div()
                .mt(px(-4.))
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_color(ctx.look.muted).child("Applied to invoice"))
                .child(
                    div()
                        .font_features(tabular_figures())
                        .text_color(ctx.look.text)
                        .child(format_applied_total(credit_neg_display, ctx.currency)),
                ),
        );

    let action_btn: AnyElement = if data.issued {
        let st_edit = data.state.clone();
        let hover_bg = ctx.look.hover;
        div()
            .id(ElementId::from((ctx.id.clone(), "edit-credit")))
            .role(Role::Button)
            .aria_label("Edit credit note")
            .test_support()
            .h(px(34.))
            .px(px(12.))
            .rounded(ctx.look.btn_radius)
            .bg(ctx.look.paper)
            .shadow(ctx.look.btn_shadow.clone())
            .hover(move |s| s.bg(hover_bg))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ctx.look.ink)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_edit.update(cx, |s, cx| {
                    s.issued = false;
                    cx.notify();
                });
            })
            .child("Edit credit note")
            .into_any_element()
    } else {
        let can_issue = credit_total > 0.0;
        let st_issue = data.state.clone();
        let cb_issue = data.on_issue.clone();
        let lines_snap: Vec<InvoiceLine> = ctx.lines.to_vec();
        div()
            .id(ElementId::from((ctx.id.clone(), "issue-credit")))
            .role(Role::Button)
            .aria_label("Issue credit note")
            .test_support()
            .h(px(38.))
            .px(px(16.))
            .rounded(ctx.look.primary_radius)
            .bg(linear_gradient(
                180.,
                linear_color_stop(ctx.look.primary_top, 0.),
                linear_color_stop(ctx.look.primary_bottom, 1.),
            ))
            .border_1()
            .border_color(ctx.look.primary_ring)
            .when(!can_issue, |d| d.opacity(0.4))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ctx.look.primary_fg)
            .when(can_issue, |d| {
                d.cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let (issued_lines, total) = {
                            let s = st_issue.read(cx);
                            let mut out = Vec::new();
                            let mut sub = 0.0;
                            let mut tax = 0.0;
                            for (i, l) in lines_snap.iter().enumerate() {
                                if s.checked.get(i).copied().unwrap_or(true) {
                                    let amt =
                                        s.credits.get(i).copied().unwrap_or_else(|| line_total(l));
                                    sub += amt;
                                    if l.tax.is_finite() {
                                        tax += amt * l.tax;
                                    }
                                    out.push(IssuedCreditLine {
                                        id: l.id.clone(),
                                        name: l.name.clone(),
                                        amount: amt,
                                        tax: l.tax,
                                    });
                                }
                            }
                            (out, round2(round2(sub) + round2(tax)))
                        };
                        if total <= 0.0 {
                            return;
                        }
                        st_issue.update(cx, |s, cx| {
                            s.issued = true;
                            cx.notify();
                        });
                        if let Some(cb) = &cb_issue {
                            cb(&issued_lines, total, window, cx);
                        }
                    })
            })
            .child("Issue credit note")
            .into_any_element()
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(head)
        .child(terms)
        .child(credit_tray)
        .child(totals)
        .child(
            div()
                .w_full()
                .mt(px(24.))
                .flex()
                .justify_end()
                .child(action_btn),
        )
        .into_any_element()
}

impl RenderOnce for InvoiceCreditNote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let dark = theme.mode.is_dark();
        let look = Look::resolve(&theme);
        let sf = window.scale_factor();

        let init_view = self.default_view;
        let init_lines = self.lines.clone();
        let look_init = look.clone();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let suppress_change = Rc::new(Cell::new(false));
                let mut checked = Vec::with_capacity(init_lines.len());
                let mut credits = Vec::with_capacity(init_lines.len());
                let mut amount_inputs = Vec::with_capacity(init_lines.len());
                let mut subs = Vec::with_capacity(init_lines.len());

                for (idx, line) in init_lines.iter().enumerate() {
                    let orig = line_total(line);
                    checked.push(true);
                    credits.push(orig);

                    let label = SharedString::from(format!("Credit amount for {}", line.name));
                    let inp = cx.new(|cx| {
                        let mut st = InputState::new(window, cx);
                        st.set_accessibility(
                            InputAccessibility::new(Some(Role::TextInput))
                                .with_label(Some(label))
                                .with_value_exposed(true),
                        );
                        st.set_editor_style(InputEditorStyle {
                            foreground: look_init.ink,
                            muted_foreground: look_init.muted,
                            caret: look_init.ink,
                            selection: look_init.accent.opacity(0.22),
                            ..Default::default()
                        });
                        st.set_value(format_grouped_f64(orig, 2, 2), window, cx);
                        st
                    });

                    let suppress = suppress_change.clone();
                    let sub = cx.subscribe_in(
                        &inp,
                        window,
                        move |this: &mut InvoiceState, inp, ev: &InputEvent, window, cx| {
                            if suppress.get() {
                                return;
                            }
                            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                                let raw_text = inp.read(cx).value();
                                let cur = this.credits.get(idx).copied().unwrap_or(orig);
                                let next = match parse_amount_text(raw_text.as_ref()) {
                                    Some(v) => clamp_credit_amount(v, orig),
                                    None => cur,
                                };
                                if let Some(slot) = this.credits.get_mut(idx) {
                                    *slot = next;
                                }
                                suppress.set(true);
                                inp.update(cx, |s, cx| {
                                    s.set_value(format_grouped_f64(next, 2, 2), window, cx);
                                });
                                suppress.set(false);
                                cx.notify();
                            }
                        },
                    );
                    amount_inputs.push(inp);
                    subs.push(sub);
                }

                InvoiceState {
                    view: init_view,
                    issued: false,
                    checked,
                    credits,
                    amount_inputs,
                    suppress_change,
                    root_width: Cell::new(px(0.)),
                    logo_cache: None,
                    last_dark: dark,
                    _subs: subs,
                }
            },
        );

        let sf_bits = sf.to_bits();
        let (logo_img, stale_logo) = state.update(cx, |s, cx| {
            if s.last_dark != dark {
                s.last_dark = dark;
                let style = InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.muted,
                    caret: look.ink,
                    selection: look.accent.opacity(0.22),
                    ..Default::default()
                };
                for inp in &s.amount_inputs {
                    inp.update(cx, |st, _| st.set_editor_style(style.clone()));
                }
            }
            if let Some((cached_bits, ref cached_img)) = s.logo_cache
                && cached_bits == sf_bits
            {
                return (cached_img.clone(), None);
            }
            let built = rasterize_conic_logo(sf);
            let old = s
                .logo_cache
                .replace((sf_bits, built.clone()))
                .map(|(_, im)| im);
            (built, old)
        });
        if let Some(old) = stale_logo {
            let _ = window.drop_image(old);
        }

        let (view, issued, checked, credits, amount_inputs, root_w) = {
            let s = state.read(cx);
            (
                self.pin.as_ref().and_then(|p| p.view).unwrap_or(s.view),
                self.pin.as_ref().and_then(|p| p.issued).unwrap_or(s.issued),
                s.checked.clone(),
                s.credits.clone(),
                s.amount_inputs.clone(),
                s.root_width.get(),
            )
        };

        let effective_w = if root_w > px(1.) {
            root_w
        } else {
            self.width.unwrap_or(MAX_WIDTH)
        };
        let narrow = effective_w <= NARROW_BP;

        // Top segmented control (equal 1fr 1fr columns matching CSS grid)
        let seg_tab = |tab_view: InvoiceView, label: &'static str, suffix: &'static str| {
            let active = view == tab_view;
            let st_tab = state.clone();
            div()
                .id(ElementId::from((self.id.clone(), suffix)))
                .role(Role::Tab)
                .aria_label(label)
                .test_support()
                .flex_1()
                .min_w(if narrow { px(88.) } else { px(102.) })
                .h(px(30.))
                .px(if narrow { px(11.) } else { px(16.) })
                .rounded(look.thumb_radius)
                .when(active, |d| {
                    d.bg(look.thumb_bg).shadow(look.thumb_shadow.clone())
                })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { look.ink } else { look.muted })
                .whitespace_nowrap()
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_tab.update(cx, |s, cx| {
                        if s.view != tab_view {
                            s.view = tab_view;
                            cx.notify();
                        }
                    });
                })
                .child(label)
        };

        let seg = div()
            .id(ElementId::from((self.id.clone(), "seg")))
            .role(Role::TabList)
            .aria_label("Document")
            .p(px(3.))
            .rounded(look.seg_radius)
            .bg(look.seg_bg)
            .flex()
            .items_center()
            .child(seg_tab(InvoiceView::Invoice, "Invoice", "tab-invoice"))
            .child(seg_tab(InvoiceView::Credit, "Credit note", "tab-credit"));

        let hover_bg = look.hover;
        let pdf_btn = div()
            .id(ElementId::from((self.id.clone(), "download-pdf")))
            .role(Role::Button)
            .aria_label("PDF")
            .test_support()
            .h(px(34.))
            .px(if narrow { px(10.) } else { px(12.) })
            .rounded(look.btn_radius)
            .bg(look.paper)
            .shadow(look.btn_shadow.clone())
            .hover(move |s| s.bg(hover_bg))
            .flex()
            .items_center()
            .gap(px(7.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.ink)
            .whitespace_nowrap()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(download_icon(look.text))
            .child("PDF");

        let mut actions = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .when(!narrow, |d| d.child(pdf_btn));

        if view == InvoiceView::Invoice {
            let st_cr = state.clone();
            actions = actions.child(
                div()
                    .id(ElementId::from((self.id.clone(), "credit-invoice")))
                    .role(Role::Button)
                    .aria_label("Credit invoice")
                    .test_support()
                    .h(px(34.))
                    .px(if narrow { px(10.) } else { px(12.) })
                    .rounded(look.btn_radius)
                    .bg(look.paper)
                    .shadow(look.btn_shadow.clone())
                    .hover(move |s| s.bg(hover_bg))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .whitespace_nowrap()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_cr.update(cx, |s, cx| {
                            s.view = InvoiceView::Credit;
                            cx.notify();
                        });
                    })
                    .child(credit_arrow_icon(look.text))
                    .child("Credit invoice"),
            );
        }

        let bar = div()
            .w_full()
            .pt(px(6.))
            .pr(px(4.))
            .pb(px(12.))
            .pl(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(10.))
            .gap_y(px(8.))
            .child(seg)
            .child(actions);

        let sheet_ctx = SheetCtx {
            id: &self.id,
            theme: &theme,
            look: &look,
            narrow,
            logo: logo_img,
            seller: &self.seller,
            buyer: &self.buyer,
            invoice_no: &self.invoice_no,
            credit_no: &self.credit_no,
            invoice_date: &self.invoice_date,
            due_date: &self.due_date,
            period: &self.period,
            currency: &self.currency,
            lines: &self.lines,
        };

        let sheet_body = match view {
            InvoiceView::Invoice => render_invoice_sheet(&sheet_ctx, window),
            InvoiceView::Credit => {
                let credit_data = CreditData {
                    issued,
                    checked,
                    credits,
                    amount_inputs,
                    state: state.clone(),
                    on_issue: self.on_issue,
                };
                render_credit_sheet(&sheet_ctx, &credit_data, window)
            }
        };

        // Back sheet peeking 14px above the front sheet at 96% centered width
        let back_sheet = div()
            .absolute()
            .top_0()
            .left(relative(0.02))
            .right(relative(0.02))
            .h(px(44.))
            .rounded(look.sheet_radius)
            .bg(look.paper)
            .border_1()
            .border_color(look.card_line);

        let front_sheet = div()
            .relative()
            .w_full()
            .when(narrow, |d| d.pt(px(28.)).px(px(20.)).pb(px(24.)))
            .when(!narrow, |d| d.pt(px(44.)).px(px(48.)).pb(px(36.)))
            .rounded(look.sheet_radius)
            .bg(look.paper)
            .border_1()
            .border_color(look.card_line)
            .shadow(look.sheet_shadow)
            .child(sheet_body);

        let stack = div()
            .relative()
            .w_full()
            .pt(px(14.))
            .child(back_sheet)
            .child(front_sheet);

        let st_measure = state.clone();
        let measure_canvas = canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                let w = bounds.size.width;
                let s = st_measure.read(cx);
                if (s.root_width.get() - w).abs() > px(1.) {
                    s.root_width.set(w);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full();

        div()
            .id(self.id)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .when_some(self.width, |d, w| d.w(w))
            .p(px(6.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(measure_canvas)
            .child(bar)
            .child(stack)
    }
}

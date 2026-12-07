//! Invoice & Credit Note: story cells and interactive demo.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use riff_ui::invoice_credit::{InvoiceCreditNote, InvoiceLine, InvoiceParty};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "seller",
    "buyer",
    "invoiceNo",
    "creditNo",
    "invoiceDate",
    "dueDate",
    "period",
    "lines",
    "currency",
];

fn parse_party(obj: &Props) -> Result<InvoiceParty, String> {
    let name = obj
        .str("name")
        .ok_or_else(|| "party missing name".to_string())?;
    let lines = obj.strings("lines").unwrap_or_default();
    Ok(InvoiceParty::new(
        name.to_owned(),
        lines.into_iter().map(str::to_owned),
    ))
}

fn parse_line(obj: &Props) -> Result<InvoiceLine, String> {
    let id = obj.str("id").ok_or_else(|| "line missing id".to_string())?;
    let name = obj
        .str("name")
        .ok_or_else(|| "line missing name".to_string())?;
    let qty = obj
        .f32("qty")
        .map(f64::from)
        .ok_or_else(|| "line missing qty".to_string())?;
    let rate = obj
        .f32("rate")
        .map(f64::from)
        .ok_or_else(|| "line missing rate".to_string())?;
    let tax = obj.f32("tax").map(f64::from).unwrap_or(0.0);
    let mut line = InvoiceLine::new(id.to_owned(), name.to_owned(), qty, rate, tax);
    if let Some(group) = obj.str("group") {
        line = line.group(group.to_owned());
    }
    Ok(line)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(760.0);
    let mut note =
        InvoiceCreditNote::new(SharedString::from(format!("story-{id}"))).width(px(width));

    if let Some(seller) = props.object("seller") {
        note = note.seller(parse_party(&seller)?);
    }
    if let Some(buyer) = props.object("buyer") {
        note = note.buyer(parse_party(&buyer)?);
    }
    if let Some(v) = props.str("invoiceNo") {
        note = note.invoice_no(v.to_owned());
    }
    if let Some(v) = props.str("creditNo") {
        note = note.credit_no(v.to_owned());
    }
    if let Some(v) = props.str("invoiceDate") {
        note = note.invoice_date(v.to_owned());
    }
    if let Some(v) = props.str("dueDate") {
        note = note.due_date(v.to_owned());
    }
    if let Some(v) = props.str("period") {
        note = note.period(v.to_owned());
    }
    if let Some(v) = props.str("currency") {
        note = note.currency(v.to_owned());
    }
    if let Some(raw_lines) = props.objects("lines") {
        let parsed: Vec<InvoiceLine> =
            raw_lines.iter().map(parse_line).collect::<Result<_, _>>()?;
        note = note.lines(parsed);
    }

    Ok(div().w(px(width)).child(note).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    last_issued: Option<String>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let entity = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(760.))
            .child(InvoiceCreditNote::new("iv-demo").width(px(760.)).on_issue(
                move |lines, total, _, cx| {
                    let summary = format!(
                        "Issued credit note for {} line(s) totaling ${total:.2}",
                        lines.len()
                    );
                    entity.update(cx, |this, cx| {
                        this.last_issued = Some(summary);
                        cx.notify();
                    });
                },
            ))
            .when_some(self.last_issued.clone(), |d, msg| {
                d.child(div().text_size(px(13.)).text_color(theme.muted).child(msg))
            })
    }
}

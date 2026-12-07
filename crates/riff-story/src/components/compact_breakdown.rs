use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px, rgb,
};
use riff_ui::compact_breakdown::{
    BreakdownItem, BreakdownPeriod, CompactBreakdown, format_whole_number,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn fmt_usd(n: f64) -> String {
    format!("${}", format_whole_number(n))
}

fn revenue_items(period: &str) -> (Vec<BreakdownItem>, f64) {
    match period {
        "30d" => (
            vec![
                BreakdownItem::new("Organic search", 18400.0),
                BreakdownItem::new("Direct", 16900.0),
                BreakdownItem::new("Social", 9800.0),
                BreakdownItem::new("Referrals", 7300.0),
                BreakdownItem::new("Email", 5200.0),
            ],
            8.1,
        ),
        "90d" => (
            vec![
                BreakdownItem::new("Organic search", 51200.0),
                BreakdownItem::new("Social", 38600.0),
                BreakdownItem::new("Direct", 36100.0),
                BreakdownItem::new("Email", 21400.0),
                BreakdownItem::new("Referrals", 16900.0),
            ],
            -3.2,
        ),
        _ => (
            vec![
                BreakdownItem::new("Direct", 4820.0),
                BreakdownItem::new("Organic search", 3910.0),
                BreakdownItem::new("Referrals", 2240.0),
                BreakdownItem::new("Social", 1680.0),
                BreakdownItem::new("Email", 940.0),
            ],
            12.4,
        ),
    }
}

fn ticket_items() -> Vec<BreakdownItem> {
    vec![
        BreakdownItem::new("Urgent", 12.0)
            .id("urgent")
            .color(rgb(0xe5484d).into()),
        BreakdownItem::new("High", 34.0)
            .id("high")
            .color(rgb(0xf59e0b).into()),
        BreakdownItem::new("Normal", 96.0)
            .id("normal")
            .color(rgb(0xa8a8ae).into()),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if key != "variant" {
            return Err(format!("unknown compact-breakdown prop: {key}"));
        }
    }
    let card = match props.str("variant").unwrap_or("revenue") {
        "tickets" => CompactBreakdown::new(id.to_owned(), ticket_items())
            .title("Tickets by priority")
            .delta(-3.2)
            .total_label("Open tickets")
            .width(px(340.)),
        "revenue" => {
            let (items, delta) = revenue_items("7d");
            CompactBreakdown::new(id.to_owned(), items)
                .title("Revenue by channel")
                .periods([
                    BreakdownPeriod::new("7d", "7d"),
                    BreakdownPeriod::new("30d", "30d"),
                    BreakdownPeriod::new("90d", "90d"),
                ])
                .period("7d")
                .delta(delta)
                .format(fmt_usd)
                .total_label("Total revenue")
                .width(px(340.))
        }
        other => return Err(format!("unknown compact-breakdown variant: {other}")),
    };
    Ok(div().w(px(340.)).child(card).into_any_element())
}

struct DemoView {
    period: SharedString,
}

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (items, delta) = revenue_items(&self.period);
        let this = cx.entity().clone();
        div().child(
            CompactBreakdown::new("cb-demo", items)
                .title("Revenue by channel")
                .periods([
                    BreakdownPeriod::new("7d", "7d"),
                    BreakdownPeriod::new("30d", "30d"),
                    BreakdownPeriod::new("90d", "90d"),
                ])
                .period(self.period.clone())
                .on_period_change(move |id, _, cx| {
                    let id = id.clone();
                    this.update(cx, |v, cx| {
                        v.period = id;
                        cx.notify();
                    });
                })
                .delta(delta)
                .format(fmt_usd)
                .total_label("Total revenue"),
        )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DemoView {
        period: "7d".into(),
    })
    .into()
}

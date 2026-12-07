use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, FontWeight, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, px,
};
use riff_ui::button::{Button, ButtonVariant};
use riff_ui::number_ticker::{NumberFormat, NumberTicker};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "value" | "kind" | "decimals") {
            return Err(format!("unknown number-ticker prop: {key}"));
        }
    }

    let value = props.f32("value").map(f64::from).unwrap_or(f64::NAN);
    let kind = props.str("kind").unwrap_or("decimal");
    let decimals = props.i64("decimals").map(|d| d as usize);

    let mut fmt = match kind {
        "decimal" => NumberFormat::decimal(),
        "currency" => NumberFormat::currency("$"),
        "percent" => NumberFormat::percent(),
        other => return Err(format!("unknown kind value: {other}")),
    };
    if let Some(d) = decimals {
        fmt = fmt.decimals(d);
    }

    let mut ticker = NumberTicker::new(id.to_owned(), value)
        .format(fmt)
        .text_size(px(28.))
        .font_weight(FontWeight::SEMIBOLD)
        .reduce_motion(true);
    if let Some(at) = pin.freeze {
        ticker = ticker.freeze(at);
    }
    Ok(ticker.into_any_element())
}

struct TickerDemoView {
    amount: f64,
}

impl Render for TickerDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this1 = cx.entity().clone();
        let this2 = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                NumberTicker::new("nt-demo", self.amount)
                    .format(NumberFormat::currency("$").decimals(2))
                    .text_size(px(36.)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("nt-inc")
                            .variant(ButtonVariant::Secondary)
                            .label("+ $1,340.25")
                            .on_click(move |_, _, cx| {
                                this1.update(cx, |v, cx| {
                                    v.amount += 1340.25;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("nt-dec")
                            .variant(ButtonVariant::Secondary)
                            .label("- $890.10")
                            .on_click(move |_, _, cx| {
                                this2.update(cx, |v, cx| {
                                    v.amount = (v.amount - 890.10).max(0.0);
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| TickerDemoView { amount: 48240.0 }).into()
}

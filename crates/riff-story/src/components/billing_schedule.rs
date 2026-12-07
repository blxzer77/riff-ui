//! Billing Schedule: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::billing_schedule::{BillingRepeat, BillingSchedule, BillingTiming, ScheduleLine};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("default") {
        "full" => Ok(div()
            .w(px(560.))
            .child(
                BillingSchedule::new(cid)
                    .title("Create a billing schedule")
                    .phase("Roll-out phase")
                    .default_start("2026-01-01")
                    .default_lines([
                        ScheduleLine::product(
                            "p1",
                            "Set-up fee",
                            BillingRepeat::Once,
                            4999.0,
                            BillingTiming::Advance,
                        ),
                        ScheduleLine::product(
                            "p2",
                            "Platform licence",
                            BillingRepeat::Monthly,
                            1200.0,
                            BillingTiming::Arrears,
                        ),
                        ScheduleLine::discount("d1", "Discount", 10.0),
                        ScheduleLine::minimum("m1", "Minimum commitment", 10_000.0),
                    ]),
            )
            .into_any_element()),
        "default" => Ok(div()
            .w(px(560.))
            .child(BillingSchedule::new(cid))
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(560.)).child(BillingSchedule::new("bs-demo"))
    }
}

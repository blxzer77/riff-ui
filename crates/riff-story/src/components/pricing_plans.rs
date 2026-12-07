//! Pricing Plans: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::pricing_plans::{BillingCycle, PricingPlans};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("default") {
        "default" => Ok(div()
            .w(px(1040.))
            .child(PricingPlans::new(cid).width(px(1040.)))
            .into_any_element()),
        "monthly-eur" => Ok(div()
            .w(px(1040.))
            .child(
                PricingPlans::new(cid)
                    .default_billing(BillingCycle::Monthly)
                    .currency("EUR")
                    .width(px(1040.)),
            )
            .into_any_element()),
        "empty" => Ok(div()
            .w(px(640.))
            .child(PricingPlans::new(cid).plans([]).width(px(640.)))
            .into_any_element()),
        "narrow" => Ok(div()
            .w(px(420.))
            .child(PricingPlans::new(cid).width(px(420.)))
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(1040.)).child(PricingPlans::new("pp-demo"))
    }
}

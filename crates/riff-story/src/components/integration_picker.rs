//! Integration Picker: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::integration_picker::{IntegrationPicker, IntegrationPickerPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let ip_pin = IntegrationPickerPin { freeze: pin.freeze };

    match props.str("variant").unwrap_or("default") {
        "default" => Ok(div()
            .w(px(640.))
            .child(IntegrationPicker::new(cid).pin(ip_pin))
            .into_any_element()),
        "available" => Ok(div()
            .w(px(640.))
            .child(
                IntegrationPicker::new(cid)
                    .default_selected("figma")
                    .pin(ip_pin),
            )
            .into_any_element()),
        "with-back" => Ok(div()
            .w(px(640.))
            .child(
                IntegrationPicker::new(cid)
                    .default_selected("vercel")
                    .on_back(|_, _| {})
                    .pin(ip_pin),
            )
            .into_any_element()),
        "narrow" => Ok(div()
            .w(px(440.))
            .child(IntegrationPicker::new(cid).width(px(440.)).pin(ip_pin))
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(640.))
            .child(IntegrationPicker::new("ip-demo").on_back(|_, _| {}))
    }
}

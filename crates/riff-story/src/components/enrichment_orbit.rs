//! EnrichmentOrbit: story cells matching `stories/enrichment-orbit.json` plus a
//! live orbiting demo.

use gpui_kit::*;
use riff_ui::enrichment_orbit::{EnrichmentOrbit, EnrichmentOrbitPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "label"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(360.0);
    let mut eo = EnrichmentOrbit::new(SharedString::from(format!("story-eo-{id}")));
    if let Some(label) = props.str("label") {
        eo = eo.label(label.to_owned());
    }
    if let Some(freeze) = pin.freeze {
        eo = eo.pin(EnrichmentOrbitPin {
            freeze: Some(freeze),
        });
    }

    Ok(div().w(px(width)).child(eo).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(24.))
            .child(
                div()
                    .w(px(440.))
                    .child(EnrichmentOrbit::new("eo-demo-main")),
            )
            .child(
                div()
                    .w(px(260.))
                    .child(EnrichmentOrbit::new("eo-demo-compact")),
            )
    }
}

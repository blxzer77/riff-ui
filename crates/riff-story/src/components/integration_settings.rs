//! Integration Settings: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::integration_settings::{IntegrationSettings, IntegrationValues};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn store_logo() -> AnyElement {
    svg()
        .path("icons/globe.svg")
        .size(px(22.))
        .text_color(rgb(0x7ab55c))
        .into_any_element()
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("default") {
        "paused" => Ok(div()
            .w(px(520.))
            .child(
                IntegrationSettings::new(cid, "Shopify store")
                    .count(128)
                    .meta("Connected on March 4, 2026 at 09:12")
                    .default_values(
                        IntegrationValues::default()
                            .enabled(false)
                            .site_url("lumen-studio.com")
                            .time_zone("(GMT +01:00) Berlin"),
                    ),
            )
            .into_any_element()),
        "with-key" => Ok(div()
            .w(px(520.))
            .child(
                IntegrationSettings::new(cid, "Shopify store")
                    .logo(store_logo())
                    .count(128)
                    .meta("Connected on March 4, 2026 at 09:12")
                    .site_hint("Your store's primary domain from Settings › Domains")
                    .default_values(
                        IntegrationValues::default()
                            .enabled(true)
                            .site_url("lumen-studio.com")
                            .time_zone("(GMT +01:00) Berlin")
                            .api_key(Some("rk_demo_4a8b9c2d1e5f6a7b8c9d0e1f2a3b4c5d")),
                    ),
            )
            .into_any_element()),
        "default" => Ok(div()
            .w(px(520.))
            .child(
                IntegrationSettings::new(cid, "Shopify store")
                    .logo(store_logo())
                    .count(128)
                    .meta("Connected on March 4, 2026 at 09:12")
                    .site_hint("Your store's primary domain from Settings › Domains")
                    .default_values(
                        IntegrationValues::default()
                            .enabled(true)
                            .site_url("lumen-studio.com")
                            .time_zone("(GMT +01:00) Berlin"),
                    ),
            )
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(560.)).child(
            IntegrationSettings::new("is-demo", "Shopify store")
                .logo(store_logo())
                .count(128)
                .meta("Connected on March 4, 2026 at 09:12")
                .site_hint("Your store's primary domain from Settings › Domains")
                .default_values(
                    IntegrationValues::default()
                        .site_url("lumen-studio.com")
                        .time_zone("(GMT +01:00) Berlin"),
                ),
        )
    }
}

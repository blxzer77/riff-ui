//! Integration Flow: story cells matching `stories/integration-flow.json` plus
//! live rotating scenes in the Demo tab.

use gpui_kit::*;
use riff_ui::integration_flow::{
    IntegrationFlow, IntegrationFlowIcon, IntegrationFlowItem, IntegrationFlowPin,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "label", "items"];
const ITEM_PROPS: &[&str] = &["name", "icon", "title", "mono"];

fn parse_items(items_raw: Vec<Props>) -> Result<Vec<IntegrationFlowItem>, String> {
    let mut out = Vec::with_capacity(items_raw.len());
    for item_props in items_raw {
        if let Some(unknown) = item_props.keys().find(|k| !ITEM_PROPS.contains(k)) {
            return Err(format!("unknown item prop {unknown:?}"));
        }
        let name = item_props
            .str("name")
            .ok_or_else(|| "item missing required string prop \"name\"".to_owned())?;
        let icon_id = item_props
            .str("icon")
            .ok_or_else(|| "item missing required string prop \"icon\"".to_owned())?;
        let icon = IntegrationFlowIcon::from_id(icon_id)
            .ok_or_else(|| format!("unknown integration-flow icon {icon_id:?}"))?;

        let mut item =
            IntegrationFlowItem::new(name.to_owned(), icon).mono(item_props.bool("mono"));
        if let Some(title) = item_props.str("title") {
            item = item.title(title.to_owned());
        }
        out.push(item);
    }
    Ok(out)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(720.0);
    let mut flow = IntegrationFlow::new(SharedString::from(format!("story-if-{id}"))).w(px(width));

    if props.keys().any(|k| k == "items") {
        let raw = props
            .objects("items")
            .ok_or_else(|| "prop \"items\" must be an array of objects".to_owned())?;
        flow = flow.items(parse_items(raw)?);
    }
    if let Some(label) = props.str("label") {
        flow = flow.label(label.to_owned());
    }
    if let Some(freeze) = pin.freeze {
        flow = flow.pin(IntegrationFlowPin {
            freeze: Some(freeze),
        });
    }

    Ok(div().w(px(width)).child(flow).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let custom_items = vec![
            IntegrationFlowItem::new("GitHub", IntegrationFlowIcon::GitHub).mono(true),
            IntegrationFlowItem::new("Notion", IntegrationFlowIcon::Notion).mono(true),
            IntegrationFlowItem::new("HubSpot", IntegrationFlowIcon::HubSpot),
            IntegrationFlowItem::new("Stripe", IntegrationFlowIcon::Stripe),
            IntegrationFlowItem::new("Linear", IntegrationFlowIcon::Linear).title("Webhook"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(28.))
            .child(
                div()
                    .w(px(720.))
                    .child(IntegrationFlow::new("if-demo-default").w(px(720.))),
            )
            .child(
                div().w(px(720.)).child(
                    IntegrationFlow::new("if-demo-custom")
                        .items(custom_items)
                        .w(px(720.)),
                ),
            )
            .child(
                div()
                    .w(px(440.))
                    .child(IntegrationFlow::new("if-demo-compact").w(px(440.))),
            )
    }
}

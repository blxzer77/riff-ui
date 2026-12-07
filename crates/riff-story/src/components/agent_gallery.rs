//! Agent Gallery: story cell + interactive demo.

use gpui_kit::*;
use riff_ui::agent_gallery::AgentGallery;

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
            .w(px(1080.))
            .child(AgentGallery::new(cid))
            .into_any_element()),
        other => Err(format!("unknown variant {other:?}")),
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(1100.)).child(AgentGallery::new("ag-demo"))
    }
}

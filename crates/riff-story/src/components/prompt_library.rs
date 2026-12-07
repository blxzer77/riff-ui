//! Prompt Library: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::prompt_library::{PromptLibrary, PromptTemplate, PromptVariable, default_templates};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["variant"];

fn filled_templates() -> Vec<PromptTemplate> {
    let mut tpls = default_templates();
    if let Some(first) = tpls.first_mut() {
        first.variables.insert(
            "audience".into(),
            PromptVariable::new()
                .description("Who reads the summary")
                .default_value("product leads"),
        );
        first.variables.insert(
            "topic".into(),
            PromptVariable::new()
                .description("What the open questions are about")
                .default_value("Q3 pricing"),
        );
    }
    tpls
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    match props.str("variant").unwrap_or("default") {
        "default" => Ok(div()
            .w(px(640.))
            .child(PromptLibrary::new(cid, default_templates()))
            .into_any_element()),
        "filled" => Ok(div()
            .w(px(640.))
            .child(PromptLibrary::new(cid, filled_templates()))
            .into_any_element()),
        "narrow" => Ok(div()
            .w(px(440.))
            .child(PromptLibrary::new(cid, default_templates()).width(px(440.)))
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
            .child(PromptLibrary::new("pli-demo", default_templates()))
    }
}

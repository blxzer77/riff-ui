//! Outreach Branches: story cells + live animated demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::outreach_branches::{OutreachBranches, OutreachBranchesPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["label", "freezeMs"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let mut ob = OutreachBranches::new(cid).width(px(360.));
    if let Some(label) = props.str("label") {
        ob = ob.label(label.to_owned());
    }
    let freeze = match props.i64("freezeMs") {
        Some(ms) if ms >= 0 => Some(Duration::from_millis(ms as u64)),
        Some(ms) => return Err(format!("freezeMs must be non-negative, got {ms}")),
        None => pin.freeze,
    };
    if let Some(at) = freeze {
        ob = ob.pin(OutreachBranchesPin {
            freeze: Some(at),
            ..Default::default()
        });
    }
    Ok(div().w(px(360.)).child(ob).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(420.))
            .child(OutreachBranches::new("ob-demo").width(px(420.)))
    }
}

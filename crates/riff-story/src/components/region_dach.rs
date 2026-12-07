//! DACH Region: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::region_dach::{MapRegion, RegionDach, RegionDachPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["region", "showSwitcher"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let region = match props.str("region") {
        Some(s) => MapRegion::from_id(s).ok_or_else(|| format!("unknown region {s:?}"))?,
        None => MapRegion::Dach,
    };
    let show_switcher = props.bool_or("showSwitcher", true);
    let mut rd = RegionDach::new(cid)
        .default_region(region)
        .show_switcher(show_switcher);
    if let Some(freeze) = pin.freeze {
        rd = rd.pin(RegionDachPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }
    Ok(div().w(px(540.)).child(rd).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(540.)).child(RegionDach::new("rd-demo"))
    }
}

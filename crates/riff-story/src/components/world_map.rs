//! World Map: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::world_map::{Continent, WorldMapContinental, WorldMapPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["continent", "showSwitcher"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let continent = match props.str("continent") {
        Some(s) => Continent::from_id(s).ok_or_else(|| format!("unknown continent {s:?}"))?,
        None => Continent::Europe,
    };
    let show_switcher = props.bool_or("showSwitcher", true);
    let mut wm = WorldMapContinental::new(cid)
        .default_continent(continent)
        .show_switcher(show_switcher);
    if let Some(freeze) = pin.freeze {
        wm = wm.pin(WorldMapPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }
    Ok(div().w(px(540.)).child(wm).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo).into());

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(680.)).child(WorldMapContinental::new("wm-demo"))
    }
}

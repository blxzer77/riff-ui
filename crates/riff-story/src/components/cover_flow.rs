//! Cover Flow: story cells matching `stories/cover-flow.json` plus a live
//! interactive 3D cover flow demo.

use gpui_kit::*;
use riff_ui::cover_flow::{CoverFlow, CoverFlowPin, default_items};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "itemWidth",
    "itemHeight",
    "defaultIndex",
    "angle",
    "reflection",
    "caption",
    "controls",
    "ticks",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = match props.f32("width") {
        Some(w) if w > 0.0 => w,
        Some(w) => return Err(format!("invalid width {w}")),
        None => 680.0,
    };

    let items = default_items();
    let mut cf =
        CoverFlow::new(SharedString::from(format!("story-cf-{id}")), items).width(px(width));

    if let Some(iw) = props.f32("itemWidth") {
        if iw <= 0.0 {
            return Err(format!("invalid itemWidth {iw}"));
        }
        cf = cf.item_width(iw);
    }
    if let Some(ih) = props.f32("itemHeight") {
        if ih <= 0.0 {
            return Err(format!("invalid itemHeight {ih}"));
        }
        cf = cf.item_height(ih);
    }
    if let Some(idx) = props.i64("defaultIndex") {
        if !(0..7).contains(&idx) {
            return Err(format!("defaultIndex {idx} out of range 0..7"));
        }
        cf = cf.default_index(idx as usize);
    }
    if let Some(angle) = props.f32("angle") {
        if !(0.0..=80.0).contains(&angle) {
            return Err(format!("angle {angle} out of range 0..=80"));
        }
        cf = cf.angle(angle);
    }
    cf = cf
        .reflection(props.bool_or("reflection", true))
        .caption(props.bool_or("caption", true))
        .controls(props.bool_or("controls", true))
        .ticks(props.bool_or("ticks", true));

    if let Some(freeze) = pin.freeze {
        cf = cf.pin(CoverFlowPin {
            freeze: Some(freeze),
            active_index: None,
        });
    }

    Ok(div().w(px(width)).child(cf).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    selected: Option<SharedString>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let muted = theme.muted;
        let entity = cx.entity().clone();
        let status = self.selected.clone().unwrap_or_else(|| {
            "Drag, flick, scroll horizontally, use arrow keys, or click the center cover".into()
        });

        div()
            .w(px(760.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .child(
                CoverFlow::new("cf-demo", default_items())
                    .width(px(760.))
                    .on_select(move |item, idx, _, cx| {
                        let msg =
                            SharedString::from(format!("Selected #{}: {}", idx + 1, item.title));
                        entity.update(cx, |this, cx| {
                            this.selected = Some(msg);
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_size(px(12.5)).text_color(muted).child(status))
    }
}

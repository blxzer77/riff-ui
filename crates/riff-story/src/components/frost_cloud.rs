//! FrostCloud: story cells matching `stories/frost-cloud.json` plus a live
//! interactive demo with color/background toggles, pointer tracking, and wink.

use gpui_kit::*;
use riff_ui::button::Button;
use riff_ui::frost_cloud::{FrostCloud, FrostCloudColor, FrostCloudPin};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["color", "background", "followPointer", "size", "label"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let color = match props.str("color").unwrap_or("blue") {
        "blue" => FrostCloudColor::Blue,
        "orange" => FrostCloudColor::Orange,
        other => return Err(format!("unknown color {other:?}")),
    };
    let background = props.bool_or("background", true);
    let follow_pointer = props.bool_or("followPointer", false);
    let size = props.f32("size").unwrap_or(240.0);

    let mut fc = FrostCloud::new(SharedString::from(format!("story-fc-{id}")))
        .color(color)
        .background(background)
        .follow_pointer(follow_pointer);
    if let Some(label) = props.str("label") {
        fc = fc.label(label.to_owned());
    }
    if let Some(freeze) = pin.freeze {
        fc = fc.pin(FrostCloudPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }

    Ok(div().w(px(size)).h(px(size)).child(fc).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::new()).into());

struct Demo {
    color: FrostCloudColor,
    background: bool,
}

impl Demo {
    fn new() -> Self {
        Self {
            color: FrostCloudColor::Blue,
            background: true,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = self.color;
        let background = self.background;
        let w_col = cx.entity().downgrade();
        let w_bg = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("fc-demo-color")
                            .secondary()
                            .small()
                            .label(match color {
                                FrostCloudColor::Blue => "Switch to Orange",
                                FrostCloudColor::Orange => "Switch to Blue",
                            })
                            .on_click(move |_, _, cx| {
                                let _ = w_col.update(cx, |this, cx| {
                                    this.color = match this.color {
                                        FrostCloudColor::Blue => FrostCloudColor::Orange,
                                        FrostCloudColor::Orange => FrostCloudColor::Blue,
                                    };
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("fc-demo-bg")
                            .secondary()
                            .small()
                            .label(if background { "Hide sky" } else { "Show sky" })
                            .on_click(move |_, _, cx| {
                                let _ = w_bg.update(cx, |this, cx| {
                                    this.background = !this.background;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div().w(px(320.)).rounded(px(16.)).overflow_hidden().child(
                    FrostCloud::new("fc-demo-cloud")
                        .color(color)
                        .background(background)
                        .follow_pointer(true),
                ),
            )
    }
}

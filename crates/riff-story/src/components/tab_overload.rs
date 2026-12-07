//! Tab Overload: story cells + interactive demo.

use gpui_kit::*;
use riff_ui::tab_overload::{TabOverload, TabOverloadPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "label"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let width = props.f32("width").unwrap_or(360.0);
    let mut el = TabOverload::new(cid).width(px(width));
    if let Some(label) = props.str("label") {
        el = el.label(label.to_owned());
    }
    if let Some(freeze) = pin.freeze {
        el = el.pin(TabOverloadPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }
    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo { active: 3 }).into());

struct Demo {
    active: u8,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let entity = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(480.))
            .child(
                TabOverload::new("to-demo")
                    .width(px(480.))
                    .on_active_change(move |n, _, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.active = n;
                            cx.notify();
                        });
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "Active window: {} (hover windows 1–3)",
                self.active
            )))
    }
}

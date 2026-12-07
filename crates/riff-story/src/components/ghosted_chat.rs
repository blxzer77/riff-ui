//! Ghosted Chat: story cells + interactive hover demo.

use gpui_kit::*;
use riff_ui::ghosted_chat::{GhostedChat, GhostedChatPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &["width", "label"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let cid = SharedString::from(format!("story-{id}"));
    let width = props.f32("width").unwrap_or(360.0);
    let hovered = match pin.state {
        Some(PinnedState::Hover | PinnedState::Active) => Some(true),
        _ => None,
    };

    let mut el = GhostedChat::new(cid).width(px(width));
    if let Some(label) = props.str("label") {
        el = el.label(label.to_owned());
    }
    if hovered.is_some() || pin.freeze.is_some() {
        el = el.pin(GhostedChatPin {
            hovered,
            freeze: pin.freeze,
        });
    }
    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo { hovered: false }).into());

struct Demo {
    hovered: bool,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let entity = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(420.))
            .child(
                GhostedChat::new("gc-demo")
                    .width(px(420.))
                    .on_hover_change(move |h, _, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.hovered = h;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted)
                    .child(if self.hovered {
                        "Hovered: thumbs-down reply revealed"
                    } else {
                        "Hover the chat to reveal the reply"
                    }),
            )
    }
}

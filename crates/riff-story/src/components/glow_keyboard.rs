//! Glow Keyboard: story cells matching `stories/glow-keyboard.json` plus a
//! fully interactive live demo with clickable keys, physical typing, and submit feedback.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use riff_ui::glow_keyboard::{GlowKeyboard, GlowKeyboardPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "placeholder",
    "prompts",
    "label",
    "value",
    "activeKeys",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(720.0);
    let mut kb = GlowKeyboard::new(SharedString::from(format!("story-gk-{id}"))).w(px(width));

    if let Some(placeholder) = props.str("placeholder") {
        kb = kb.placeholder(placeholder.to_owned());
    }
    if let Some(label) = props.str("label") {
        kb = kb.label(label.to_owned());
    }
    if props.keys().any(|k| k == "prompts") {
        let prompts = props
            .strings("prompts")
            .ok_or_else(|| "prop \"prompts\" must be an array of strings".to_owned())?;
        kb = kb.prompts(prompts.into_iter().map(str::to_owned));
    }

    let value = props.str("value").map(|s| SharedString::from(s.to_owned()));
    let active_keys: Vec<SharedString> = if props.keys().any(|k| k == "activeKeys") {
        props
            .strings("activeKeys")
            .ok_or_else(|| "prop \"activeKeys\" must be an array of strings".to_owned())?
            .into_iter()
            .map(|s| SharedString::from(s.to_owned()))
            .collect()
    } else {
        Vec::new()
    };

    if pin.freeze.is_some() || value.is_some() || !active_keys.is_empty() {
        kb = kb.pin(GlowKeyboardPin {
            freeze: pin.freeze,
            value,
            active_keys,
        });
    }

    Ok(div().w(px(width)).child(kb).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| Demo {
        last_submitted: None,
    })
    .into()
});

struct Demo {
    last_submitted: Option<SharedString>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let entity = cx.entity().clone();
        let submitted_line = self.last_submitted.as_ref().map(|text| {
            div()
                .text_size(px(13.))
                .text_color(theme.muted)
                .child(format!("Last submitted: “{text}”"))
        });

        div()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                div().w(px(760.)).rounded(px(14.)).overflow_hidden().child(
                    GlowKeyboard::new("gk-demo-main")
                        .w(px(760.))
                        .on_submit(move |text, _, cx| {
                            let owned = SharedString::from(text.to_owned());
                            entity.update(cx, |this, cx| {
                                this.last_submitted = Some(owned);
                                cx.notify();
                            });
                        }),
                ),
            )
            .when_some(submitted_line, |d, line| d.child(line))
            .child(
                div().w(px(480.)).rounded(px(12.)).overflow_hidden().child(
                    GlowKeyboard::new("gk-demo-compact")
                        .w(px(480.))
                        .placeholder("Search docs or run a command...")
                        .prompts(["Summarize Q3 roadmap", "Draft release notes"]),
                ),
            )
    }
}

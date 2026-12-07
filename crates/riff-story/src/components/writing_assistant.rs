use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::writing_assistant::{
    WritingAssistant, WritingAssistantPin, WritingMessage, default_respond,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "name",
    "tagline",
    "greeting",
    "suggestions",
    "placeholder",
    "dictation",
    "width",
    "pin_draft",
    "pin_chat_prompt",
    "pin_dictating",
    "pin_dictation_text",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut el = WritingAssistant::new(format!("story-wa-{id}"));
    let mut wa_pin = WritingAssistantPin {
        freeze: pin.freeze,
        ..Default::default()
    };

    if let Some(name) = props.str("name") {
        el = el.name(name.to_owned());
    }
    if let Some(tagline) = props.str("tagline") {
        el = el.tagline(tagline.to_owned());
    }
    if let Some(greeting) = props.str("greeting") {
        el = el.greeting(greeting.to_owned());
    }
    if let Some(suggestions) = props.strings("suggestions") {
        el = el.suggestions(suggestions.into_iter().map(str::to_owned));
    }
    if let Some(placeholder) = props.str("placeholder") {
        el = el.placeholder(placeholder.to_owned());
    }
    if let Some(dictation) = props.str("dictation") {
        el = el.dictation(dictation.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if let Some(draft) = props.str("pin_draft") {
        wa_pin.draft = Some(draft.to_owned().into());
    }
    if let Some(prompt) = props.str("pin_chat_prompt") {
        let reply = default_respond(prompt);
        wa_pin.messages = Some(vec![
            WritingMessage::user(prompt.to_owned()),
            WritingMessage::assistant(reply),
        ]);
    }
    if props.keys().any(|k| k == "pin_dictating") {
        wa_pin.listening = Some(props.bool("pin_dictating"));
    }
    if let Some(dt) = props.str("pin_dictation_text") {
        wa_pin.dictation_text = Some(dt.to_owned().into());
    }

    Ok(el.pin(wa_pin).into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(24.))
            .child(WritingAssistant::new("writing-assistant-demo"))
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo)));

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::*;

#[test]
fn default_respond_matches_keywords() {
    assert!(default_respond("Polish my email").contains("typos"));
    assert!(default_respond("Make it shorter").contains("tighter version"));
    assert!(default_respond("Fix the tone").contains("softened"));
    assert!(default_respond("Draft a reply").contains("Hi Sam"));
    assert!(default_respond("Write a reminder").contains("friendly nudge"));
    assert!(default_respond("Something else").contains("first draft"));
}

#[test]
fn split_words_preserves_original_text() {
    let sample = "Hello, world — let's ship it Friday.";
    let parts = split_words_preserve(sample);
    assert_eq!(parts.concat(), sample);
    assert_eq!(parts.len(), 7);
}

struct Harness {
    pin: WritingAssistantPin,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(16.)).child(
            WritingAssistant::new("wa-test")
                .w(px(360.))
                .pin(self.pin.clone()),
        )
    }
}

#[gpui_kit::test]
fn welcome_chat_and_dictating_modes_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, _| Harness {
        pin: WritingAssistantPin {
            freeze: Some(Duration::from_millis(400)),
            ..Default::default()
        },
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("welcome render");

    view.update(vcx, |this, cx| {
        this.pin = WritingAssistantPin {
            messages: Some(vec![
                WritingMessage::user("Polish my email"),
                WritingMessage::assistant(default_respond("Polish my email")),
            ]),
            freeze: Some(Duration::from_millis(400)),
            ..Default::default()
        };
        cx.notify();
    });
    vcx.refresh().expect("chat render");

    view.update(vcx, |this, cx| {
        this.pin = WritingAssistantPin {
            listening: Some(true),
            dictation_text: Some("Write a friendly reminder".into()),
            freeze: Some(Duration::from_millis(400)),
            ..Default::default()
        };
        cx.notify();
    });
    vcx.refresh().expect("dictating render");
}

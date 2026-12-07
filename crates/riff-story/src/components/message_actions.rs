use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::message_actions::{
    FeedbackKind, MessageActionKey, MessageActions, MessageActionsPin, MessageText,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "text",
    "actions",
    "versions",
    "version",
    "regenerating",
    "speaking",
    "quiet",
    "width",
    "pin_copied",
    "pin_vote",
    "pin_panel_open",
    "pin_reason",
    "pin_sent",
];

fn parse_action(s: &str) -> Result<MessageActionKey, String> {
    match s {
        "copy" => Ok(MessageActionKey::Copy),
        "regenerate" => Ok(MessageActionKey::Regenerate),
        "feedback" => Ok(MessageActionKey::Feedback),
        "speak" => Ok(MessageActionKey::Speak),
        other => Err(format!("unknown action {other:?}")),
    }
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut el = MessageActions::new(format!("story-ma-{id}")).text("Sample AI response text.");
    let mut ma_pin = MessageActionsPin {
        freeze: pin.freeze,
        ..Default::default()
    };
    let mut top_pad = 0.0f32;

    if let Some(text) = props.str("text") {
        el = el.text(text.to_owned());
    }
    if let Some(actions) = props.strings("actions") {
        let parsed = actions
            .into_iter()
            .map(parse_action)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.actions(parsed);
    }
    if let Some(v) = props.i64("versions") {
        el = el.versions(v.max(1) as usize);
    }
    if let Some(v) = props.i64("version") {
        el = el.version(v.max(0) as usize);
    }
    if props.keys().any(|k| k == "regenerating") {
        el = el.regenerating(props.bool("regenerating"));
    }
    if props.keys().any(|k| k == "speaking") {
        el = el.speaking(props.bool("speaking"));
    }
    if props.keys().any(|k| k == "quiet") {
        el = el.quiet(props.bool("quiet"));
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if props.keys().any(|k| k == "pin_copied") {
        let c = props.bool("pin_copied");
        ma_pin.copied = Some(c);
        if c {
            top_pad = 28.;
        }
    }
    if let Some(v) = props.str("pin_vote") {
        ma_pin.vote = Some(match v {
            "up" => FeedbackKind::Up,
            "down" => FeedbackKind::Down,
            other => return Err(format!("unknown pin_vote {other:?}")),
        });
    }
    if props.keys().any(|k| k == "pin_panel_open") {
        ma_pin.panel_open = Some(props.bool("pin_panel_open"));
    }
    if let Some(r) = props.str("pin_reason") {
        ma_pin.selected_reason = Some(r.to_owned().into());
    }
    if props.keys().any(|k| k == "pin_sent") {
        ma_pin.sent = Some(props.bool("pin_sent"));
    }

    let inner = el.pin(ma_pin);
    if top_pad > 0. {
        Ok(div().pt(px(top_pad)).child(inner).into_any_element())
    } else {
        Ok(inner.into_any_element())
    }
}

struct Demo {
    versions: Vec<String>,
    active: usize,
}

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let text = self.versions[self.active].clone();
        let view = cx.entity().clone();
        let view_regen = cx.entity().clone();

        div()
            .p(px(24.))
            .max_w(px(480.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(MessageText::new(
                "ma-demo-text",
                self.active.to_string(),
                div()
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .text_color(theme.ink)
                    .child(text.clone()),
            ))
            .child(
                MessageActions::new("ma-demo-bar")
                    .text(text)
                    .quiet(false)
                    .versions(self.versions.len())
                    .version(self.active)
                    .on_version_change(move |idx, _, cx| {
                        view.update(cx, |this, cx| {
                            this.active = idx;
                            cx.notify();
                        });
                    })
                    .on_regenerate(move |_, cx| {
                        view_regen.update(cx, |this, cx| {
                            let n = this.versions.len() + 1;
                            this.versions.push(format!(
                                "Version {n}: A fresh take that keeps the core recommendation concise and actionable."
                            ));
                            this.active = this.versions.len() - 1;
                            cx.notify();
                        });
                    }),
            )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| {
    AnyView::from(cx.new(|_| Demo {
        versions: vec![
            "Start with the smallest slice that ships end to end, then expand once the loop is verified.".to_owned(),
            "Keep the first milestone narrow: one vertical flow tested end to end before adding variants.".to_owned(),
        ],
        active: 0,
    }))
});

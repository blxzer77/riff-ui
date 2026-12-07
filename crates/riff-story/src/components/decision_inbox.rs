use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::decision_inbox::{Decision, DecisionInbox};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn queue_decisions() -> Vec<Decision> {
    vec![
        Decision::new(
            "renewal",
            "Renew Figma for the design team?",
            "Renew",
            "Change seats",
        )
        .detail("12 seats · $1,800 per year · renews in 5 days"),
        Decision::new(
            "export",
            "Share Q3 usage report with external auditors?",
            "Approve",
            "Review scope",
        )
        .detail("Read-only CSV snapshot · expires in 14 days")
        .collapsed(true),
        Decision::new(
            "deploy",
            "Promote billing worker v2.14 to production?",
            "Promote",
            "Hold",
        )
        .collapsed(true),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if key != "variant" {
            return Err(format!("unknown decision-inbox prop: {key}"));
        }
    }
    let decisions = match props.str("variant").unwrap_or("queue") {
        "queue" => queue_decisions(),
        "empty" => Vec::new(),
        other => return Err(format!("unknown decision-inbox variant: {other}")),
    };
    Ok(div()
        .w(px(440.))
        .child(DecisionInbox::new(id.to_owned(), decisions))
        .into_any_element())
}

struct InboxDemoView {
    last: String,
}

impl Render for InboxDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(DecisionInbox::new("di-demo", queue_decisions()).on_decide(
                move |decision, answer, _, cx| {
                    this.update(cx, |v, cx| {
                        v.last = format!("{} -> {answer:?}", decision.id);
                        cx.notify();
                    });
                },
            ))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.last.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| InboxDemoView {
        last: "Pick an answer to confirm and fold it away, or click a folded title to open".into(),
    })
    .into()
}

use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};

use crate::theme::{ThemeMode, set_mode};

use super::{
    Decision, DecisionCard, DecisionFact, DecisionKind, DecisionOption, WireBlock, WireTone,
};

struct Host {
    folded: bool,
    width: f32,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        DecisionCard::new(
            "dc-test",
            vec![
                Decision::new("queue", "Which queue should the ingest service use?")
                    .task("Ingest pipeline")
                    .options(vec![
                        DecisionOption::new("kafka", "Kafka")
                            .summary("A durable log – a day of events to replay")
                            .recommended(true),
                        DecisionOption::new("sqs", "SQS")
                            .summary("Managed, nothing to run – but no replay"),
                    ]),
                Decision::new("empty", "Which empty state for the dashboard?")
                    .kind(DecisionKind::Pick)
                    .task("Client dashboard")
                    .options(vec![DecisionOption::new("ill", "Illustration").blocks(
                        vec![
                            WireBlock::new(48., 16., 24., 20.).radius(5.).tone(WireTone::Mid),
                        ],
                    )]),
                Decision::new("weekly", "Send the weekly update to Northwind?")
                    .kind(DecisionKind::Approval)
                    .task("Weekly update")
                    .facts(vec![DecisionFact::new("To", "Dana Reyes, Northwind")]),
            ],
        )
        .default_folded(self.folded)
        .width(px(self.width))
    }
}

#[gpui_kit::test]
fn renders_decision_card_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        for (folded, width) in [(false, 580.), (true, 580.), (false, 380.)] {
            let (_view, vcx) = cx.add_window_view(|_, _| Host { folded, width });
            vcx.run_until_parked();
        }
    }
}

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_fleet::FleetStatus;
use riff_ui::agent_lanes::LaneTaskStatus;
use riff_ui::agent_recap::RecapEventKind;
use riff_ui::mission_timeline::{
    MissionAgent, MissionEvent, MissionFilter, MissionTask, MissionTimeline,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const NOW: i64 = 1_760_000_000_000;
const M: i64 = 60_000;

fn t(mins: i64) -> i64 {
    NOW - mins * M
}

fn sample_agents() -> Vec<MissionAgent> {
    vec![
        MissionAgent::new(
            "launch",
            "Launch lead",
            "Launch the new pricing page by Friday",
            FleetStatus::Running,
        )
        .model("Opus 5.5")
        .cost(1.42)
        .started(t(26))
        .tasks(vec![
            MissionTask::new("plan", "Plan the launch", LaneTaskStatus::Done, t(26)).end(t(19)),
            MissionTask::new(
                "steer",
                "Coordinate the team",
                LaneTaskStatus::Running,
                t(18),
            ),
        ])
        .children(vec![
            MissionAgent::new(
                "research",
                "Researcher",
                "Compare the pricing of five competitors",
                FleetStatus::Done,
            )
            .model("Sonnet 5.5")
            .cost(0.18)
            .started(t(24))
            .ended(t(9))
            .tasks(vec![
                MissionTask::new("compare", "Competitor pricing", LaneTaskStatus::Done, t(24))
                    .end(t(9)),
            ]),
            MissionAgent::new(
                "writer",
                "Writer",
                "Write the copy for the three plans",
                FleetStatus::Running,
            )
            .model("Sonnet 5.5")
            .cost(0.21)
            .started(t(18))
            .tasks(vec![MissionTask::new(
                "copy",
                "Draft plan copy",
                LaneTaskStatus::Running,
                t(18),
            )]),
            MissionAgent::new(
                "release",
                "Release",
                "Merge the checkout fix",
                FleetStatus::Waiting,
            )
            .model("GPT-6 Sol")
            .ask("All 212 tests are green – merge to main?")
            .cost(0.34)
            .started(t(14))
            .tasks(vec![MissionTask::new(
                "merge",
                "Merge the checkout fix",
                LaneTaskStatus::Waiting,
                t(14),
            )]),
        ]),
        MissionAgent::new(
            "support",
            "Support lead",
            "Answer the open tickets in the queue",
            FleetStatus::Running,
        )
        .model("Sonnet 5.5")
        .cost(0.96)
        .started(t(29))
        .tasks(vec![MissionTask::new(
            "queue",
            "Answer 38 tickets",
            LaneTaskStatus::Running,
            t(29),
        )])
        .children(vec![
            MissionAgent::new(
                "billing",
                "Billing",
                "Refund $240 to Acme Corp",
                FleetStatus::Failed,
            )
            .model("Sonnet 5.5")
            .error("Stripe declined the refund – the card on file expired")
            .cost(0.06)
            .started(t(21))
            .ended(t(17))
            .tasks(vec![
                MissionTask::new("refund", "Refund Acme Corp", LaneTaskStatus::Failed, t(21))
                    .end(t(17)),
            ]),
        ]),
        MissionAgent::new("ops", "Ops", "Rotate the API keys", FleetStatus::Waiting)
            .model("Gemini 3.8 Flash")
            .ask("Rotate the Stripe keys in production now?")
            .cost(0.05)
            .started(t(11))
            .tasks(vec![
                MissionTask::new("crm", "Sync CRM", LaneTaskStatus::Done, t(28)).end(t(23)),
                MissionTask::new("keys", "Rotate API keys", LaneTaskStatus::Waiting, t(11)),
            ]),
    ]
}

fn sample_events() -> Vec<MissionEvent> {
    vec![
        MissionEvent::new(
            "e1",
            "support",
            t(40),
            RecapEventKind::Done,
            "Answered support tickets",
        )
        .detail("first reply in 2 min")
        .count(38),
        MissionEvent::new(
            "e2",
            "research",
            t(9),
            RecapEventKind::Done,
            "Compared competitor pricing",
        )
        .detail("5 companies"),
        MissionEvent::new("e3", "ops", t(23), RecapEventKind::Done, "Synced the CRM").count(1312),
        MissionEvent::new(
            "e4",
            "billing",
            t(17),
            RecapEventKind::Failed,
            "Refund to Acme Corp",
        )
        .detail("card on file expired"),
        MissionEvent::new(
            "e5",
            "release",
            t(14),
            RecapEventKind::Needs,
            "Merge the checkout fix",
        )
        .detail("all 212 tests green"),
        MissionEvent::new(
            "e6",
            "writer",
            t(36),
            RecapEventKind::Done,
            "Drafted the plan names",
        )
        .count(3),
        MissionEvent::new(
            "e7",
            "ops",
            t(11),
            RecapEventKind::Needs,
            "Rotate the API keys",
        )
        .detail("production"),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    props.only(&["filter", "width"])?;
    let width = props.f32("width").unwrap_or(1060.);
    let filter = match props.str("filter").unwrap_or("all") {
        "all" => MissionFilter::All,
        "running" => MissionFilter::Running,
        "waiting" => MissionFilter::Waiting,
        "failed" => MissionFilter::Failed,
        other => return Err(format!("unknown filter {other:?}")),
    };
    let mut mt = MissionTimeline::new(
        gpui_kit::SharedString::from(format!("mission-timeline-{id}")),
        sample_agents(),
        sample_events(),
        t(45),
        NOW,
    )
    .span_ms(30 * 60_000)
    .filter(filter)
    .width(px(width));
    if let Some(at) = pin.freeze {
        mt = mt.freeze_motion_at(at);
    }
    Ok(mt.into_any_element())
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().p_6().child(
            MissionTimeline::new(
                "mission-timeline-demo",
                sample_agents(),
                sample_events(),
                t(45),
                NOW,
            )
            .width(px(1060.)),
        )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo).into()
}

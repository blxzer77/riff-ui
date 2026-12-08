use std::time::Duration;

use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};

use crate::agent_fleet::FleetStatus;
use crate::agent_lanes::LaneTaskStatus;
use crate::agent_recap::RecapEventKind;
use crate::theme::{ThemeMode, set_mode};

use super::{MissionAgent, MissionEvent, MissionFilter, MissionTask, MissionTimeline};

const NOW: i64 = 1_760_000_000_000;
const M: i64 = 60_000;

fn sample_agents() -> Vec<MissionAgent> {
    vec![
        MissionAgent::new(
            "launch",
            "Launch lead",
            "Launch the new pricing page",
            FleetStatus::Running,
        )
        .model("Opus 5.5")
        .tasks(vec![
            MissionTask::new(
                "plan",
                "Plan the launch",
                LaneTaskStatus::Done,
                NOW - 26 * M,
            )
            .end(NOW - 19 * M),
            MissionTask::new(
                "steer",
                "Coordinate the team",
                LaneTaskStatus::Running,
                NOW - 18 * M,
            ),
        ]),
        MissionAgent::new("ops", "Ops", "Rotate the API keys", FleetStatus::Waiting)
            .model("Gemini 3.8 Flash")
            .ask("Rotate Stripe keys in production?")
            .tasks(vec![
                MissionTask::new("crm", "Sync CRM", LaneTaskStatus::Done, NOW - 28 * M)
                    .end(NOW - 23 * M),
                MissionTask::new(
                    "keys",
                    "Rotate API keys",
                    LaneTaskStatus::Waiting,
                    NOW - 11 * M,
                ),
            ]),
    ]
}

struct Host {
    filter: MissionFilter,
    width: f32,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        MissionTimeline::new(
            "mt-test",
            sample_agents(),
            vec![MissionEvent::new(
                "e1",
                "ops",
                NOW - 11 * M,
                RecapEventKind::Needs,
                "Rotate API keys",
            )],
            NOW - 45 * M,
            NOW,
        )
        .filter(self.filter)
        .width(px(self.width))
        .freeze_motion_at(Duration::from_millis(400))
    }
}

#[gpui_kit::test]
fn renders_mission_timeline_light_and_dark(cx: &mut TestAppContext) {
    cx.update(crate::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| set_mode(mode, cx));
        for (filter, width) in [
            (MissionFilter::All, 1060.),
            (MissionFilter::Waiting, 1060.),
            (MissionFilter::All, 680.),
        ] {
            let (_view, vcx) = cx.add_window_view(|_, _| Host { filter, width });
            vcx.run_until_parked();
        }
    }
}

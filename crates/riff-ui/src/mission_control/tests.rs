use std::time::Duration;

use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px};

use crate::agent_fleet::FleetStatus;
use crate::agent_recap::RecapEventKind;
use crate::theme::{ThemeMode, set_mode};

use super::{MissionAgent, MissionControl, MissionEvent, MissionFilter};

const NOW: i64 = 1_760_000_000_000;
const MIN: i64 = 60_000;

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
        .started(NOW - 26 * MIN)
        .children(vec![
            MissionAgent::new(
                "release",
                "Release",
                "Merge the checkout fix",
                FleetStatus::Waiting,
            )
            .model("GPT-6 Sol")
            .ask("All 212 tests are green – merge to main?")
            .cost(0.34)
            .started(NOW - 14 * MIN),
        ]),
        MissionAgent::new(
            "support",
            "Support lead",
            "Answer open tickets",
            FleetStatus::Running,
        )
        .children(vec![
            MissionAgent::new(
                "billing",
                "Billing",
                "Refund $240 to Acme Corp",
                FleetStatus::Failed,
            )
            .error("Card on file expired")
            .cost(0.06)
            .started(NOW - 21 * MIN)
            .ended(NOW - 17 * MIN),
        ]),
    ]
}

fn sample_events() -> Vec<MissionEvent> {
    vec![
        MissionEvent::new(
            "e1",
            "support",
            NOW - 40 * MIN,
            RecapEventKind::Done,
            "Answered support tickets",
        )
        .count(38),
        MissionEvent::new(
            "e2",
            "billing",
            NOW - 17 * MIN,
            RecapEventKind::Failed,
            "Refund to Acme Corp",
        ),
        MissionEvent::new(
            "e3",
            "release",
            NOW - 14 * MIN,
            RecapEventKind::Needs,
            "Merge the checkout fix",
        ),
    ]
}

struct Host {
    filter: MissionFilter,
    width: f32,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        MissionControl::new(
            "mc-test",
            sample_agents(),
            sample_events(),
            NOW - 45 * MIN,
            NOW,
        )
        .filter(self.filter)
        .width(px(self.width))
        .freeze_motion_at(Duration::from_millis(400))
    }
}

#[test]
fn needs_you_filter_matches_waiting_and_failed() {
    assert!(MissionFilter::Waiting.matches(FleetStatus::Waiting));
    assert!(MissionFilter::Waiting.matches(FleetStatus::Failed));
    assert!(!MissionFilter::Waiting.matches(FleetStatus::Running));
    assert!(MissionFilter::Failed.matches(FleetStatus::Failed));
    assert!(!MissionFilter::Failed.matches(FleetStatus::Waiting));
}

#[gpui_kit::test]
fn renders_mission_control_light_and_dark(cx: &mut TestAppContext) {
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

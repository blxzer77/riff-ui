use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};

use super::{ChangeDirection, ChangeSummary, ChangeTone, MetricChange};

#[test]
fn default_directions_follow_tone() {
    assert_eq!(
        MetricChange::new("Users", "Up 6%")
            .tone(ChangeTone::Good)
            .resolved_direction(),
        ChangeDirection::Up
    );
    assert_eq!(
        MetricChange::new("Churn", "Down 0.5%")
            .tone(ChangeTone::Good)
            .direction(ChangeDirection::Down)
            .resolved_direction(),
        ChangeDirection::Down
    );
    assert_eq!(
        MetricChange::new("Latency", "Down")
            .tone(ChangeTone::Bad)
            .resolved_direction(),
        ChangeDirection::Down
    );
}

struct Host;

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(500.)).p(px(16.)).child(
            ChangeSummary::new(
                "cs-test",
                [
                    MetricChange::new("Active users", "Up 6.1% to 18.2K").tone(ChangeTone::Good),
                    MetricChange::new("Churn", "Down to 2.1% from 2.6%")
                        .tone(ChangeTone::Good)
                        .direction(ChangeDirection::Down),
                    MetricChange::new("Tickets", "Up 14% to 312")
                        .tone(ChangeTone::Bad)
                        .direction(ChangeDirection::Up),
                    MetricChange::new("Uptime", "Steady at 99.98%"),
                ],
            )
            .period("This week"),
        )
    }
}

#[gpui_kit::test]
fn renders_all_tones_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");
}

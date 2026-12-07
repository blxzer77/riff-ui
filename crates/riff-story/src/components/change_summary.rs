use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::change_summary::{ChangeDirection, ChangeSummary, ChangeTone, MetricChange};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn sample_changes() -> Vec<MetricChange> {
    vec![
        MetricChange::new("Active users", "Up 6.1% to 18.2K").tone(ChangeTone::Good),
        MetricChange::new("Churn", "Down to 2.1% from 2.6%")
            .tone(ChangeTone::Good)
            .direction(ChangeDirection::Down),
        MetricChange::new("Support tickets", "Up 14% to 312")
            .tone(ChangeTone::Bad)
            .direction(ChangeDirection::Up),
        MetricChange::new("Uptime", "Steady at 99.98%").tone(ChangeTone::Neutral),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "width" | "title" | "period") {
            return Err(format!("unknown change-summary prop: {key}"));
        }
    }
    let width = props.f32("width").unwrap_or(480.0);
    let mut cs = ChangeSummary::new(id.to_owned(), sample_changes()).width(px(width));
    if let Some(title) = props.str("title") {
        cs = cs.title(title.to_owned());
    }
    if let Some(period) = props.str("period") {
        cs = cs.period(period.to_owned());
    }
    Ok(div().w(px(width)).child(cs).into_any_element())
}

struct DemoView;

impl Render for DemoView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child(ChangeSummary::new("cs-demo", sample_changes()).period("This week"))
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DemoView).into()
}

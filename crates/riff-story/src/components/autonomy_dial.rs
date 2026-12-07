use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::autonomy_dial::{ActionIcon, ActionRisk, AgentAction, AutonomyDial, AutonomyLevel};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn sample_actions() -> Vec<AgentAction> {
    vec![
        AgentAction::new("notes", "Save meeting notes", ActionRisk::Safe)
            .detail("Write summaries to the team workspace")
            .icon(ActionIcon::Notion),
        AgentAction::new("crm", "Update deal stage", ActionRisk::Safe)
            .detail("Sync fields on open opportunities")
            .icon(ActionIcon::HubSpot),
        AgentAction::new("email", "Send client email", ActionRisk::Risky)
            .detail("Replies directly from your inbox")
            .icon(ActionIcon::Gmail),
        AgentAction::new("share", "Share external files", ActionRisk::Risky)
            .detail("Grants link access outside your org")
            .icon(ActionIcon::Drive),
        AgentAction::new("spend", "Issue refunds", ActionRisk::Destructive)
            .detail("Moves funds back to customer cards")
            .icon(ActionIcon::Stripe),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "width" | "level" | "pinned") {
            return Err(format!("unknown autonomy-dial prop: {key}"));
        }
    }
    let width = props.f32("width").unwrap_or(400.0);
    let level = match props.i64("level").unwrap_or(1) {
        0 => AutonomyLevel::AlwaysAsk,
        1 => AutonomyLevel::IfRisky,
        2 => AutonomyLevel::FullAuto,
        other => return Err(format!("unknown autonomy-dial level: {other}")),
    };
    let pinned: Vec<String> = props
        .strings("pinned")
        .unwrap_or_default()
        .into_iter()
        .map(ToOwned::to_owned)
        .collect();

    Ok(div()
        .w(px(width))
        .child(
            AutonomyDial::new(id.to_owned(), sample_actions())
                .width(px(width))
                .default_level(level)
                .default_pinned(pinned),
        )
        .into_any_element())
}

struct DialDemoView {
    level: AutonomyLevel,
    pinned: Vec<SharedString>,
}

impl Render for DialDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this_l = cx.entity().clone();
        let this_p = cx.entity().clone();
        let locked_str = if self.pinned.is_empty() {
            "none".to_owned()
        } else {
            self.pinned
                .iter()
                .map(|s| s.as_ref())
                .collect::<Vec<_>>()
                .join(", ")
        };

        div()
            .w(px(400.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AutonomyDial::new("adl-demo", sample_actions())
                    .default_level(AutonomyLevel::IfRisky)
                    .default_pinned(["spend"])
                    .on_level_change(move |lvl, _, cx| {
                        this_l.update(cx, |v, cx| {
                            v.level = lvl;
                            cx.notify();
                        });
                    })
                    .on_pinned_change(move |ids, _, cx| {
                        let next = ids.to_vec();
                        this_p.update(cx, |v, cx| {
                            v.pinned = next;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(format!(
                        "{} ({}) · locked: {locked_str}",
                        self.level.label(),
                        self.level.description()
                    )),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DialDemoView {
        level: AutonomyLevel::IfRisky,
        pinned: vec!["spend".into()],
    })
    .into()
}

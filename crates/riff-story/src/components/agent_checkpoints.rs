use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use riff_ui::agent_checkpoints::{
    AgentCheckpoints, Checkpoint, CheckpointStatus, CheckpointToolIcon,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn branched_checkpoints() -> Vec<Checkpoint> {
    vec![
        Checkpoint::new("c1", "Read Slack brief")
            .icon(CheckpointToolIcon::Slack)
            .status(CheckpointStatus::Done)
            .at(0.0)
            .files(1)
            .cost(0.02),
        Checkpoint::new("c2", "Inspect auth module")
            .icon(CheckpointToolIcon::GitHub)
            .parent("c1")
            .status(CheckpointStatus::Done)
            .at(18_000.0)
            .files(4)
            .cost(0.05),
        Checkpoint::new("c3", "Patch token refresh")
            .icon(CheckpointToolIcon::GitHub)
            .parent("c2")
            .status(CheckpointStatus::Failed)
            .at(52_000.0)
            .files(2)
            .cost(0.09),
        Checkpoint::new("c4", "Check Notion spec")
            .icon(CheckpointToolIcon::Notion)
            .parent("c2")
            .status(CheckpointStatus::Done)
            .at(71_000.0)
            .files(1)
            .cost(0.04),
        Checkpoint::new("c5", "Update Figma tokens")
            .icon(CheckpointToolIcon::Figma)
            .parent("c4")
            .status(CheckpointStatus::Done)
            .at(118_000.0)
            .files(3)
            .cost(0.06),
        Checkpoint::new("c6", "Verify Stripe webhook")
            .icon(CheckpointToolIcon::Stripe)
            .parent("c5")
            .status(CheckpointStatus::Running)
            .at(164_000.0)
            .files(2)
            .cost(0.08),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "variant" | "width") {
            return Err(format!("unknown agent-checkpoints prop: {key}"));
        }
    }
    let width = props.f32("width").unwrap_or(580.0);
    let variant = props.str("variant").unwrap_or("branched");
    let (checkpoints, task) = match variant {
        "branched" => (branched_checkpoints(), Some("Fix OAuth refresh")),
        "empty" => (Vec::new(), None),
        other => return Err(format!("unknown agent-checkpoints variant: {other}")),
    };

    let mut ack = AgentCheckpoints::new(id.to_owned(), checkpoints)
        .width(px(width))
        .on_rewind(|_, _, _| {})
        .freeze_motion_at(pin.freeze.unwrap_or(Duration::ZERO));
    if let Some(t) = task {
        ack = ack.task(t);
    }

    Ok(div().w(px(width)).child(ack).into_any_element())
}

struct CheckpointsDemoView {
    head: SharedString,
    status: String,
}

impl Render for CheckpointsDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this = cx.entity().clone();
        let this_reset = cx.entity().clone();

        div()
            .w(px(580.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentCheckpoints::new("ack-demo", branched_checkpoints())
                    .task("Fix OAuth refresh")
                    .head(self.head.clone())
                    .on_rewind(move |cp, _, cx| {
                        let id = cp.id.clone();
                        let title = cp.title.clone();
                        this.update(cx, |v, cx| {
                            v.head = id.clone();
                            v.status = format!("Rewound head to \"{title}\" ({id})");
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(self.status.clone()),
                    )
                    .child(
                        div()
                            .id("ack-demo-reset")
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(theme.subtle)
                            .text_size(px(12.))
                            .text_color(theme.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_click(move |_, _, cx| {
                                this_reset.update(cx, |v, cx| {
                                    v.head = "c6".into();
                                    v.status =
                                        "Hover any earlier checkpoint or use ↑/↓ + Enter to rewind"
                                            .into();
                                    cx.notify();
                                });
                            })
                            .child("Reset head"),
                    ),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| CheckpointsDemoView {
        head: "c6".into(),
        status: "Hover any earlier checkpoint or use ↑/↓ + Enter to rewind".into(),
    })
    .into()
}

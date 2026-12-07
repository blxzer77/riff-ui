//! Agent Tree: story cells + interactive live demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::agent_tree::{
    AgentNode, AgentResolveAction, AgentStatus, AgentToolBadge, AgentTree, AgentTreePin,
};
use riff_ui::button::Button;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "root",
    "beside",
    "title",
    "now",
    "defaultCollapsed",
    "width",
];
const NODE_PROPS: &[&str] = &[
    "id", "name", "model", "status", "task", "cost", "started", "ended", "ask", "error", "children",
];

fn parse_node(props: &Props) -> Result<AgentNode, String> {
    if let Some(unknown) = props.keys().find(|k| !NODE_PROPS.contains(k)) {
        return Err(format!("unknown agent node prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "agent node missing id".to_owned())?;
    let name = props
        .str("name")
        .ok_or_else(|| "agent node missing name".to_owned())?;
    let mut node = AgentNode::new(id.to_owned(), name.to_owned());

    if let Some(model) = props.str("model") {
        node = node.model(model.to_owned());
    }
    if let Some(status) = props.str("status") {
        let parsed = AgentStatus::from_str_id(status)
            .ok_or_else(|| format!("unknown agent status {status:?}"))?;
        node = node.status(parsed);
    }
    if let Some(task) = props.str("task") {
        node = node.task(task.to_owned());
    }
    if let Some(cost) = props.f32("cost") {
        node = node.cost(f64::from(cost));
    }
    if let Some(started) = props.i64("started") {
        node = node.started(started);
    }
    if let Some(ended) = props.i64("ended") {
        node = node.ended(ended);
    }
    if let Some(ask) = props.str("ask") {
        node = node.ask(ask.to_owned());
    }
    if let Some(err) = props.str("error") {
        node = node.error(err.to_owned());
    }
    if let Some(children) = props.objects("children") {
        let mut parsed_children = Vec::with_capacity(children.len());
        for child in &children {
            parsed_children.push(parse_node(child)?);
        }
        node = node.children(parsed_children);
    }
    Ok(node)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let root_props = props
        .object("root")
        .ok_or_else(|| "agent-tree cell missing root".to_owned())?;
    let root = parse_node(&root_props)?;
    let width = props.f32("width").unwrap_or(760.0);

    let mut el = AgentTree::new(SharedString::from(format!("story-{id}")), root).width(px(width));
    if let Some(beside) = props.object("beside") {
        el = el.beside(parse_node(&beside)?);
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(now) = props.i64("now") {
        el = el.now(now);
    }
    if let Some(collapsed) = props.strings("defaultCollapsed") {
        el = el.default_collapsed(collapsed.into_iter().map(str::to_owned));
    }
    el = el.pin(AgentTreePin {
        open_dialog: None,
        freeze: pin.freeze.or(Some(Duration::ZERO)),
    });
    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| Demo {
        root: demo_tree(),
        last_event:
            "Click nodes to highlight subtrees, fold branches, or resolve waiting/failed pills"
                .to_owned(),
    })
    .into()
});

fn demo_tree() -> AgentNode {
    AgentNode::new("lead", "Orchestrator")
        .model("opus-4.5")
        .status(AgentStatus::Running)
        .task("Coordinate Q4 pricing launch across research, engineering and QA")
        .cost(0.18)
        .started(1_700_000_000_000)
        .children([
            AgentNode::new("research", "Researcher")
                .model("sonnet-4.5")
                .status(AgentStatus::Done)
                .task("Compare competitor tier pricing and usage caps")
                .cost(0.12)
                .started(1_700_000_005_000)
                .ended(1_700_000_090_000)
                .tools([AgentToolBadge::new("Web"), AgentToolBadge::new("Docs")])
                .children([
                    AgentNode::new("docs", "Docs Crawler")
                        .model("haiku-4.5")
                        .status(AgentStatus::Done)
                        .task("Extract pricing tables from 14 vendor pages")
                        .cost(0.04)
                        .started(1_700_000_008_000)
                        .ended(1_700_000_053_000),
                    AgentNode::new("bench", "Benchmark")
                        .model("haiku-4.5")
                        .status(AgentStatus::Done)
                        .task("Normalize seats and API overage tiers")
                        .cost(0.03)
                        .started(1_700_000_053_000)
                        .ended(1_700_000_088_000),
                ]),
            AgentNode::new("coder", "Engineer")
                .model("opus-4.5")
                .status(AgentStatus::Waiting)
                .task("Apply billing migration and update checkout API")
                .ask("Run schema migration 042 on staging database?")
                .cost(0.24)
                .started(1_700_000_040_000)
                .tools([
                    AgentToolBadge::new("GitHub"),
                    AgentToolBadge::new("SQL"),
                    AgentToolBadge::new("Linear"),
                    AgentToolBadge::new("Docker"),
                    AgentToolBadge::new("Sentry"),
                ])
                .children([AgentNode::new("tests", "Test Runner")
                    .model("haiku-4.5")
                    .status(AgentStatus::Running)
                    .task("Verify checkout unit and webhook suites")
                    .cost(0.05)
                    .started(1_700_000_110_000)]),
            AgentNode::new("reviewer", "QA Auditor")
                .model("haiku-4.5")
                .status(AgentStatus::Failed)
                .task("Run staging smoke suite against preview build")
                .error("Timeout reaching preview server after 30s")
                .cost(0.06)
                .started(1_700_000_095_000)
                .ended(1_700_000_125_000),
        ])
}

fn update_status(node: &mut AgentNode, id: &str, status: AgentStatus) {
    if node.id.as_ref() == id {
        node.status = status;
        return;
    }
    for child in &mut node.children {
        update_status(child, id, status);
    }
}

struct Demo {
    root: AgentNode,
    last_event: String,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak_sel = cx.entity().downgrade();
        let weak_res = cx.entity().downgrade();
        let weak_rst = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(760.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(self.last_event.clone()),
                    )
                    .child(
                        Button::new("agt-demo-reset")
                            .small()
                            .secondary()
                            .label("Reset")
                            .on_click(move |_, _, cx| {
                                let _ = weak_rst.update(cx, |this, cx| {
                                    this.root = demo_tree();
                                    this.last_event = "Reset hierarchy".to_owned();
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                AgentTree::new("agt-demo", self.root.clone())
                    .width(px(760.))
                    .now(1_700_000_180_000)
                    .on_select(move |node, _, cx| {
                        let name = node.name.to_string();
                        let _ = weak_sel.update(cx, |this, cx| {
                            this.last_event = format!("Selected {name}");
                            cx.notify();
                        });
                    })
                    .on_resolve(move |node, action, _, cx| {
                        let id = node.id.to_string();
                        let name = node.name.to_string();
                        let next_status = match action {
                            AgentResolveAction::Approve => AgentStatus::Running,
                            AgentResolveAction::Reject => AgentStatus::Stopped,
                            AgentResolveAction::Retry => AgentStatus::Running,
                            AgentResolveAction::Dismiss => AgentStatus::Stopped,
                        };
                        let _ = weak_res.update(cx, |this, cx| {
                            update_status(&mut this.root, &id, next_status);
                            this.last_event = format!("{action:?} -> {name}");
                            cx.notify();
                        });
                    }),
            )
    }
}

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_graph::{
    AgentGraph, AgentGraphPin, GraphCall, GraphCallStatus, GraphEdge, GraphNode, GraphNodeIcon,
    GraphNodeKind, GraphNodeStatus,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "width",
    "height",
    "now",
    "heat_window",
    "nodes",
    "edges",
    "calls",
    "selected",
];

const NODE_PROPS: &[&str] = &[
    "id", "name", "short", "kind", "lead", "status", "detail", "doing", "cost", "icon", "brand",
];
const EDGE_PROPS: &[&str] = &["from", "to"];
const CALL_PROPS: &[&str] = &["id", "from", "to", "label", "at", "duration", "status"];

const DEMO_NOW: i64 = 1_700_000_000_000;

fn parse_icon(name: &str) -> Result<GraphNodeIcon, String> {
    match name {
        "claude" => Ok(GraphNodeIcon::Claude),
        "openai" => Ok(GraphNodeIcon::OpenAi),
        "gemini" => Ok(GraphNodeIcon::Gemini),
        "github" => Ok(GraphNodeIcon::GitHub),
        "notion" => Ok(GraphNodeIcon::Notion),
        "slack" => Ok(GraphNodeIcon::Slack),
        "linear" => Ok(GraphNodeIcon::Linear),
        "search" => Ok(GraphNodeIcon::Search),
        "db" => Ok(GraphNodeIcon::Db),
        other => Err(format!("unknown graph node icon {other:?}")),
    }
}

fn parse_node(p: &Props) -> Result<GraphNode, String> {
    if let Some(unknown) = p.keys().find(|k| !NODE_PROPS.contains(k)) {
        return Err(format!("unknown graph node prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("node.id must be a string")?;
    let name = p.str("name").ok_or("node.name must be a string")?;
    let kind = match p.str("kind").unwrap_or("agent") {
        "agent" => GraphNodeKind::Agent,
        "tool" => GraphNodeKind::Tool,
        "user" => GraphNodeKind::User,
        other => return Err(format!("unknown node.kind {other:?}")),
    };
    let status = match p.str("status").unwrap_or("idle") {
        "idle" => GraphNodeStatus::Idle,
        "working" => GraphNodeStatus::Working,
        "waiting" => GraphNodeStatus::Waiting,
        "done" => GraphNodeStatus::Done,
        "error" => GraphNodeStatus::Error,
        other => return Err(format!("unknown node.status {other:?}")),
    };

    let mut node = GraphNode::new(id.to_owned(), name.to_owned())
        .kind(kind)
        .lead(p.bool("lead"))
        .status(status)
        .brand(p.bool("brand"));
    if let Some(short) = p.str("short") {
        node = node.short(short.to_owned());
    }
    if let Some(detail) = p.str("detail") {
        node = node.detail(detail.to_owned());
    }
    if let Some(doing) = p.str("doing") {
        node = node.doing(doing.to_owned());
    }
    if let Some(cost) = p.f32("cost") {
        node = node.cost(f64::from(cost));
    }
    if let Some(icon) = p.str("icon") {
        node = node.icon(parse_icon(icon)?);
    }
    Ok(node)
}

fn parse_edge(p: &Props) -> Result<GraphEdge, String> {
    if let Some(unknown) = p.keys().find(|k| !EDGE_PROPS.contains(k)) {
        return Err(format!("unknown graph edge prop {unknown:?}"));
    }
    let from = p.str("from").ok_or("edge.from must be a string")?;
    let to = p.str("to").ok_or("edge.to must be a string")?;
    Ok(GraphEdge::new(from.to_owned(), to.to_owned()))
}

fn parse_call(p: &Props) -> Result<GraphCall, String> {
    if let Some(unknown) = p.keys().find(|k| !CALL_PROPS.contains(k)) {
        return Err(format!("unknown graph call prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("call.id must be a string")?;
    let from = p.str("from").ok_or("call.from must be a string")?;
    let to = p.str("to").ok_or("call.to must be a string")?;
    let label = p.str("label").ok_or("call.label must be a string")?;
    let at = p.i64("at").ok_or("call.at must be an integer")?;
    let status = match p.str("status").unwrap_or("ok") {
        "ok" | "done" => GraphCallStatus::Ok,
        "running" | "pending" => GraphCallStatus::Running,
        "error" | "failed" => GraphCallStatus::Error,
        other => return Err(format!("unknown call.status {other:?}")),
    };
    let mut call = GraphCall::new(
        id.to_owned(),
        from.to_owned(),
        to.to_owned(),
        label.to_owned(),
        at,
    )
    .status(status);
    if let Some(dur) = p.i64("duration") {
        call = call.duration_ms(dur.max(0) as u64);
    }
    Ok(call)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-graph prop {unknown:?}"));
    }

    let nodes = props
        .objects("nodes")
        .map(|arr| arr.iter().map(parse_node).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let edges = props
        .objects("edges")
        .map(|arr| arr.iter().map(parse_edge).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let calls = props
        .objects("calls")
        .map(|arr| arr.iter().map(parse_call).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut agg_pin = AgentGraphPin {
        freeze: pin.freeze,
        ..Default::default()
    };
    if let Some(sel) = props.str("selected") {
        agg_pin.selected = Some(sel.to_owned().into());
    }

    let mut el = AgentGraph::new(format!("story-agg-{id}"), nodes)
        .edges(edges)
        .calls(calls)
        .now_ms(props.i64("now").unwrap_or(DEMO_NOW))
        .on_select(|_, _, _| {})
        .pin(agg_pin);

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if let Some(h) = props.f32("height") {
        el = el.height(px(h));
    }
    if let Some(hw) = props.i64("heat_window") {
        el = el.heat_window_ms(hw);
    }

    Ok(el.into_any_element())
}

struct GraphDemoView {
    log: String,
}

impl Render for GraphDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_sel = cx.entity().clone();

        let nodes = vec![
            GraphNode::agent("orch", "Orchestrator")
                .short("Orch")
                .lead(true)
                .status(GraphNodeStatus::Working)
                .detail("Claude Sonnet")
                .doing("Coordinating release checks across 3 subagents")
                .icon(GraphNodeIcon::Claude)
                .cost(0.14),
            GraphNode::agent("writer", "Writer")
                .short("Writer")
                .status(GraphNodeStatus::Waiting)
                .detail("Release notes")
                .doing("Waiting for your sign-off on customer notice")
                .icon(GraphNodeIcon::Gemini)
                .cost(0.06),
            GraphNode::agent("coder", "Coder")
                .short("Coder")
                .status(GraphNodeStatus::Error)
                .detail("Webhook tests")
                .doing("Signature replay fixture failed")
                .icon(GraphNodeIcon::OpenAi)
                .cost(0.11),
            GraphNode::agent("reviewer", "Reviewer")
                .short("Review")
                .status(GraphNodeStatus::Done)
                .detail("Security audit")
                .icon(GraphNodeIcon::Claude)
                .cost(0.05),
            GraphNode::tool("github", "GitHub")
                .short("GH")
                .icon(GraphNodeIcon::GitHub),
            GraphNode::tool("notion", "Notion")
                .short("Docs")
                .icon(GraphNodeIcon::Notion),
            GraphNode::tool("slack", "Slack")
                .short("Slack")
                .icon(GraphNodeIcon::Slack),
            GraphNode::tool("linear", "Linear")
                .short("Linear")
                .icon(GraphNodeIcon::Linear),
            GraphNode::tool("search", "Web Search")
                .short("Search")
                .icon(GraphNodeIcon::Search),
            GraphNode::user("you", "You").short("You"),
        ];

        let edges = vec![
            GraphEdge::new("orch", "writer"),
            GraphEdge::new("orch", "coder"),
            GraphEdge::new("orch", "reviewer"),
            GraphEdge::new("writer", "notion"),
            GraphEdge::new("writer", "you"),
            GraphEdge::new("coder", "github"),
            GraphEdge::new("coder", "linear"),
            GraphEdge::new("reviewer", "slack"),
            GraphEdge::new("reviewer", "search"),
        ];

        let calls = vec![
            GraphCall::new(
                "c1",
                "orch",
                "writer",
                "draft_release_notes",
                DEMO_NOW - 2_000,
            )
            .duration_ms(740),
            GraphCall::new(
                "c2",
                "writer",
                "notion",
                "load_launch_brief",
                DEMO_NOW - 3_500,
            )
            .duration_ms(320),
            GraphCall::new(
                "c3",
                "writer",
                "you",
                "approve_customer_notice",
                DEMO_NOW - 1_200,
            )
            .status(GraphCallStatus::Running),
            GraphCall::new("c4", "orch", "coder", "run_webhook_suite", DEMO_NOW - 2_800)
                .duration_ms(1820)
                .status(GraphCallStatus::Error),
            GraphCall::new("c5", "coder", "github", "fetch_ci_logs", DEMO_NOW - 4_100)
                .duration_ms(410)
                .status(GraphCallStatus::Error),
            GraphCall::new(
                "c6",
                "orch",
                "reviewer",
                "audit_permissions",
                DEMO_NOW - 9_000,
            )
            .duration_ms(510),
            GraphCall::new(
                "c7",
                "reviewer",
                "slack",
                "post_audit_summary",
                DEMO_NOW - 8_200,
            )
            .duration_ms(290),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentGraph::new("agent-graph-demo", nodes)
                    .title("Launch Orchestration")
                    .edges(edges)
                    .calls(calls)
                    .now_ms(DEMO_NOW)
                    .w(px(720.))
                    .height(px(440.))
                    .on_select(move |node, _, cx| {
                        let msg = match node {
                            Some(n) => format!("Selected {} ({:?})", n.name, n.status),
                            None => "Selection cleared".into(),
                        };
                        this_sel.update(cx, |v, cx| {
                            v.log = msg;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    AnyView::from(cx.new(|_| GraphDemoView {
        log: "Hover any node to trace its links; click a node or header alert chip to inspect calls; press Escape or click outside to close."
            .into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);

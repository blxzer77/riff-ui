//! Agent Crew: story cells + interactive live demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::agent_crew::{
    AgentCrew, AgentCrewPin, AgentCrewProject, AgentCrewStatus, CrewAgent, CrewAgentLogo,
    CrewHandoff, CrewSteerAction, CrewTool,
};
use riff_ui::button::Button;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "lead",
    "projects",
    "project",
    "title",
    "now",
    "width",
    "openAgent",
];
const PROJECT_PROPS: &[&str] = &["id", "name", "lead"];
const AGENT_PROPS: &[&str] = &[
    "id",
    "name",
    "model",
    "status",
    "activity",
    "task",
    "context",
    "contextLimit",
    "cost",
    "tokens",
    "started",
    "ended",
    "logo",
    "tools",
    "handoff",
    "children",
];
const TOOL_PROPS: &[&str] = &["name", "logo"];
const HANDOFF_PROPS: &[&str] = &["from", "text"];

fn parse_tool(props: &Props) -> Result<CrewTool, String> {
    if let Some(unknown) = props.keys().find(|k| !TOOL_PROPS.contains(k)) {
        return Err(format!("unknown agent-crew tool prop {unknown:?}"));
    }
    let name = props
        .str("name")
        .ok_or_else(|| "agent-crew tool missing name".to_owned())?;
    Ok(match props.str("logo") {
        Some(slug) => CrewTool::brand(name.to_owned(), slug.to_owned()),
        None => CrewTool::new(name.to_owned()),
    })
}

fn parse_handoff(props: &Props) -> Result<CrewHandoff, String> {
    if let Some(unknown) = props.keys().find(|k| !HANDOFF_PROPS.contains(k)) {
        return Err(format!("unknown agent-crew handoff prop {unknown:?}"));
    }
    let from = props
        .str("from")
        .ok_or_else(|| "agent-crew handoff missing from".to_owned())?;
    let text = props
        .str("text")
        .ok_or_else(|| "agent-crew handoff missing text".to_owned())?;
    Ok(CrewHandoff::new(from.to_owned(), text.to_owned()))
}

fn parse_agent(props: &Props) -> Result<CrewAgent, String> {
    if let Some(unknown) = props.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent-crew node prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "agent-crew node missing id".to_owned())?;
    let name = props
        .str("name")
        .ok_or_else(|| "agent-crew node missing name".to_owned())?;
    let mut agent = CrewAgent::new(id.to_owned(), name.to_owned());

    if let Some(model) = props.str("model") {
        agent = agent.model(model.to_owned());
    }
    if let Some(status) = props.str("status") {
        let parsed = AgentCrewStatus::from_str_id(status)
            .ok_or_else(|| format!("unknown agent-crew status {status:?}"))?;
        agent = agent.status(parsed);
    }
    if let Some(activity) = props.str("activity") {
        agent = agent.activity(activity.to_owned());
    }
    if let Some(task) = props.str("task") {
        agent = agent.task(task.to_owned());
    }
    if let Some(context) = props.f32("context") {
        let pct = if context <= 1.0 {
            context * 100.0
        } else {
            context
        };
        agent = agent.context(pct);
    }
    if let Some(limit) = props.i64("contextLimit") {
        let lim =
            u64::try_from(limit).map_err(|_| format!("invalid negative contextLimit {limit}"))?;
        agent = agent.context_limit(lim);
    }
    if let Some(cost) = props.f32("cost") {
        agent = agent.cost(f64::from(cost));
    }
    if let Some(tokens) = props.i64("tokens") {
        let tok = u64::try_from(tokens).map_err(|_| format!("invalid negative tokens {tokens}"))?;
        agent = agent.tokens(tok);
    }
    if let Some(started) = props.i64("started") {
        agent = agent.started(started);
    }
    if let Some(ended) = props.i64("ended") {
        agent = agent.ended(ended);
    }
    if let Some(logo) = props.str("logo") {
        agent = agent.logo(CrewAgentLogo::brand(logo.to_owned()));
    }
    if let Some(tools) = props.objects("tools") {
        let mut parsed = Vec::with_capacity(tools.len());
        for t in &tools {
            parsed.push(parse_tool(t)?);
        }
        agent = agent.tools(parsed);
    }
    if let Some(handoff) = props.object("handoff") {
        agent = agent.handoff(parse_handoff(&handoff)?);
    }
    if let Some(children) = props.objects("children") {
        let mut parsed = Vec::with_capacity(children.len());
        for child in &children {
            parsed.push(parse_agent(child)?);
        }
        agent = agent.children(parsed);
    }
    Ok(agent)
}

fn parse_project(props: &Props) -> Result<AgentCrewProject, String> {
    if let Some(unknown) = props.keys().find(|k| !PROJECT_PROPS.contains(k)) {
        return Err(format!("unknown agent-crew project prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "agent-crew project missing id".to_owned())?;
    let name = props
        .str("name")
        .ok_or_else(|| "agent-crew project missing name".to_owned())?;
    let lead_props = props
        .object("lead")
        .ok_or_else(|| "agent-crew project missing lead".to_owned())?;
    let lead = parse_agent(&lead_props)?;
    Ok(AgentCrewProject::new(id.to_owned(), name.to_owned(), lead))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(760.0);
    let elem_id = SharedString::from(format!("story-{id}"));

    let mut crew = if let Some(proj_objs) = props.objects("projects") {
        let mut projects = Vec::with_capacity(proj_objs.len());
        for p in &proj_objs {
            projects.push(parse_project(p)?);
        }
        AgentCrew::from_projects(elem_id, projects)
    } else {
        let lead_props = props
            .object("lead")
            .ok_or_else(|| "agent-crew cell missing lead or projects".to_owned())?;
        AgentCrew::new(elem_id, parse_agent(&lead_props)?)
    };

    crew = crew.width(px(width));
    if let Some(project_id) = props.str("project") {
        crew = crew.project(project_id.to_owned());
    }
    if let Some(title) = props.str("title") {
        crew = crew.title(title.to_owned());
    }
    if let Some(now) = props.i64("now") {
        crew = crew.now(now);
    }
    let open_agent = props
        .str("openAgent")
        .map(|s| SharedString::from(s.to_owned()));
    crew = crew.pin(AgentCrewPin {
        open_agent,
        open_projects: false,
        freeze: pin.freeze.or(Some(Duration::ZERO)),
    });
    Ok(crew.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo {
        projects: demo_projects(),
        active_project: "checkout".into(),
        last_event:
            "Click any agent card to inspect details, steer actions, send messages, or switch projects"
                .to_owned(),
    })
    .into()
}

fn demo_projects() -> Vec<AgentCrewProject> {
    vec![
        AgentCrewProject::new(
            "checkout",
            "Checkout v2",
            CrewAgent::new("lead", "Orchestrator")
                .model("opus-4.5")
                .status(AgentCrewStatus::Active)
                .activity("Coordinating checkout launch across 3 branches")
                .task("Ship Q4 pricing launch with schema migration, benchmark report, and QA verification")
                .context(68.0)
                .context_limit(200_000)
                .cost(0.52)
                .tokens(148_000)
                .started(1_700_000_000_000)
                .tools([
                    CrewTool::brand("GitHub", "github"),
                    CrewTool::brand("Linear", "linear"),
                    CrewTool::brand("Vercel", "vercel"),
                    CrewTool::brand("Notion", "notion"),
                    CrewTool::brand("Slack", "slack"),
                ])
                .handoff(CrewHandoff::new(
                    "Engineer",
                    "Migration 042 ready for staging review",
                ))
                .children([
                    CrewAgent::new("research", "Researcher")
                        .model("sonnet-4.5")
                        .status(AgentCrewStatus::Done)
                        .activity("Published 14-vendor pricing matrix")
                        .context(38.0)
                        .cost(0.14)
                        .tokens(42_000)
                        .started(1_700_000_005_000)
                        .ended(1_700_000_090_000)
                        .tools([
                            CrewTool::brand("Notion", "notion"),
                            CrewTool::brand("Linear", "linear"),
                        ])
                        .children([
                            CrewAgent::new("docs", "Docs Crawler")
                                .status(AgentCrewStatus::Done)
                                .activity("Parsed 14 pricing pages")
                                .context(42.0),
                            CrewAgent::new("bench", "Benchmark")
                                .status(AgentCrewStatus::Idle)
                                .activity("Standing by for tier updates")
                                .context(12.0),
                        ]),
                    CrewAgent::new("coder", "Engineer")
                        .model("opus-4.5")
                        .status(AgentCrewStatus::Waiting)
                        .activity("Approve staging migration 042?")
                        .task("Apply billing migration and update checkout API")
                        .context(84.0)
                        .context_limit(200_000)
                        .cost(0.31)
                        .tokens(168_000)
                        .started(1_700_000_040_000)
                        .tools([
                            CrewTool::brand("GitHub", "github"),
                            CrewTool::brand("Vercel", "vercel"),
                        ])
                        .handoff(CrewHandoff::new(
                            "Researcher",
                            "Tier limits verified against spec",
                        ))
                        .children([CrewAgent::new("tests", "Test Runner")
                            .status(AgentCrewStatus::Paused)
                            .activity("Paused before staging deploy")
                            .context(61.0)]),
                    CrewAgent::new("reviewer", "QA Auditor")
                        .model("haiku-4.5")
                        .status(AgentCrewStatus::Failed)
                        .activity("Preview smoke suite timed out")
                        .task("Run staging smoke suite against preview build")
                        .context(96.0)
                        .context_limit(128_000)
                        .cost(0.08)
                        .tokens(123_000)
                        .started(1_700_000_095_000)
                        .ended(1_700_000_125_000)
                        .tools([CrewTool::brand("GitHub", "github")]),
                ]),
        ),
        AgentCrewProject::new(
            "search",
            "Search index",
            CrewAgent::new("sr-lead", "Index Lead")
                .model("sonnet-4.5")
                .status(AgentCrewStatus::Active)
                .activity("Rebalancing vector shards")
                .task("Roll out hybrid BM25 + dense retrieval index")
                .context(45.0)
                .context_limit(200_000)
                .cost(0.22)
                .tokens(90_000)
                .started(1_700_000_060_000)
                .tools([
                    CrewTool::brand("GitHub", "github"),
                    CrewTool::brand("Vercel", "vercel"),
                ])
                .children([
                    CrewAgent::new("sr-ingest", "Ingestor")
                        .model("haiku-4.5")
                        .status(AgentCrewStatus::Active)
                        .activity("Embedding 24k changelog docs")
                        .context(51.0),
                    CrewAgent::new("sr-eval", "Recall Eval")
                        .model("sonnet-4.5")
                        .status(AgentCrewStatus::Done)
                        .activity("NDCG@10 improved +4.2%")
                        .context(33.0),
                ]),
        ),
    ]
}

fn apply_steer(node: &mut CrewAgent, id: &str, action: &CrewSteerAction) {
    if node.id.as_ref() == id {
        match action {
            CrewSteerAction::Pause => {
                node.status = AgentCrewStatus::Paused;
                node.activity = Some("Paused by operator".into());
            }
            CrewSteerAction::Resume | CrewSteerAction::Approve | CrewSteerAction::Retry => {
                node.status = AgentCrewStatus::Active;
                node.activity = Some("Resumed execution".into());
            }
            CrewSteerAction::Stop | CrewSteerAction::Decline => {
                node.status = AgentCrewStatus::Idle;
                node.activity = Some("Stopped by operator".into());
            }
            CrewSteerAction::Message(text) => {
                node.handoff = Some(CrewHandoff::new("You", text.clone()));
            }
        }
        return;
    }
    for child in &mut node.children {
        apply_steer(child, id, action);
    }
}

struct Demo {
    projects: Vec<AgentCrewProject>,
    active_project: SharedString,
    last_event: String,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak_proj = cx.entity().downgrade();
        let weak_steer = cx.entity().downgrade();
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
                        Button::new("acr-demo-reset")
                            .small()
                            .secondary()
                            .label("Reset")
                            .on_click(move |_, _, cx| {
                                let _ = weak_rst.update(cx, |this, cx| {
                                    this.projects = demo_projects();
                                    this.active_project = "checkout".into();
                                    this.last_event = "Reset crew state".to_owned();
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                AgentCrew::from_projects("acr-demo", self.projects.clone())
                    .project(self.active_project.clone())
                    .width(px(760.))
                    .now(1_700_000_180_000)
                    .on_project_change(move |pid, _, cx| {
                        let next = pid.to_owned();
                        let _ = weak_proj.update(cx, |this, cx| {
                            this.active_project = next.clone().into();
                            this.last_event = format!("Switched project -> {next}");
                            cx.notify();
                        });
                    })
                    .on_steer(move |agent, action, _, cx| {
                        let aid = agent.id.to_string();
                        let name = agent.name.to_string();
                        let _ = weak_steer.update(cx, |this, cx| {
                            for proj in &mut this.projects {
                                apply_steer(&mut proj.lead, &aid, &action);
                            }
                            this.last_event = format!("{action:?} -> {name}");
                            cx.notify();
                        });
                    }),
            )
    }
}

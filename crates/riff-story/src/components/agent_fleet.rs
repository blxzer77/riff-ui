//! Agent Fleet: story cells matching `stories/agent-fleet.json` + interactive demo.

use gpui_kit::*;
use riff_ui::agent_fleet::{
    AgentFleet, AgentFleetPin, FleetAgent, FleetIcon, FleetResolveAction, FleetStatus, FleetStep,
};
use riff_ui::button::Button;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "title",
    "agents",
    "open",
    "defaultOpen",
    "highlight",
    "now",
    "hasResolve",
    "pinPopover",
];

const AGENT_PROPS: &[&str] = &[
    "id", "name", "task", "model", "avatar", "tools", "status", "steps", "cost", "started",
    "ended", "ask", "error", "children",
];

const STEP_PROPS: &[&str] = &["title", "status", "tool", "took"];

fn parse_status(raw: &str) -> Result<FleetStatus, String> {
    match raw {
        "queued" => Ok(FleetStatus::Queued),
        "running" => Ok(FleetStatus::Running),
        "waiting" => Ok(FleetStatus::Waiting),
        "done" => Ok(FleetStatus::Done),
        "failed" => Ok(FleetStatus::Failed),
        "stopped" => Ok(FleetStatus::Stopped),
        other => Err(format!("unknown agent status {other:?}")),
    }
}

fn parse_step(raw: &Props) -> Result<FleetStep, String> {
    if let Some(unknown) = raw.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown step prop {unknown:?}"));
    }
    let title = raw
        .str("title")
        .ok_or_else(|| "step missing title".to_owned())?;
    let mut step = FleetStep::new(title.to_owned());
    if let Some(st) = raw.str("status") {
        step = step.status(parse_status(st)?);
    }
    if let Some(tool) = raw.str("tool") {
        step = step.tool(FleetIcon::lucide(tool));
    }
    if let Some(took) = raw.i64("took") {
        step = step.took(took.max(0) as u64);
    }
    Ok(step)
}

fn parse_agent(raw: &Props) -> Result<FleetAgent, String> {
    if let Some(unknown) = raw.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let id = raw.str("id").ok_or_else(|| "agent missing id".to_owned())?;
    let name = raw
        .str("name")
        .ok_or_else(|| "agent missing name".to_owned())?;
    let task = raw
        .str("task")
        .ok_or_else(|| "agent missing task".to_owned())?;
    let status = parse_status(raw.str("status").unwrap_or("queued"))?;

    let mut agent = FleetAgent::new(id.to_owned(), name.to_owned(), task.to_owned(), status);
    if let Some(model) = raw.str("model") {
        agent = agent.model(model.to_owned());
    }
    if let Some(avatar) = raw.str("avatar") {
        agent = agent.avatar(FleetIcon::lucide(avatar));
    }
    if let Some(tools) = raw.strings("tools") {
        agent = agent.tools(tools.into_iter().map(FleetIcon::lucide));
    }
    if let Some(raw_steps) = raw.objects("steps") {
        let mut steps = Vec::with_capacity(raw_steps.len());
        for s in &raw_steps {
            steps.push(parse_step(s)?);
        }
        agent = agent.steps(steps);
    }
    if let Some(cost) = raw.f32("cost") {
        agent = agent.cost(f64::from(cost));
    }
    if let Some(started) = raw.i64("started") {
        agent = agent.started(started);
    }
    if let Some(ended) = raw.i64("ended") {
        agent = agent.ended(ended);
    }
    if let Some(ask) = raw.str("ask") {
        agent = agent.ask(ask.to_owned());
    }
    if let Some(err) = raw.str("error") {
        agent = agent.error(err.to_owned());
    }
    if let Some(raw_children) = raw.objects("children") {
        let mut children = Vec::with_capacity(raw_children.len());
        for child in &raw_children {
            children.push(parse_agent(child)?);
        }
        agent = agent.children(children);
    }
    Ok(agent)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let raw_agents = props.objects("agents").unwrap_or_default();
    let mut agents = Vec::with_capacity(raw_agents.len());
    for raw in &raw_agents {
        agents.push(parse_agent(raw)?);
    }

    let mut el = AgentFleet::new(SharedString::from(format!("story-agf-{id}")), agents);
    if let Some(w) = props.f32("width") {
        el = el.width(px(w));
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if props.keys().any(|k| k == "open") {
        el = el.open(props.str("open").map(str::to_owned));
    }
    if props.keys().any(|k| k == "defaultOpen") {
        el = el.default_open(props.str("defaultOpen").map(str::to_owned));
    }
    if let Some(hl) = props.str("highlight") {
        el = el.highlight(hl.to_owned());
    }
    if let Some(now) = props.i64("now") {
        el = el.now(now);
    }
    if props.bool("hasResolve") {
        el = el.on_resolve(|_, _, _, _| {});
    }

    let pin_popover = props
        .str("pinPopover")
        .map(|s| SharedString::from(s.to_owned()));
    if pin.freeze.is_some() || pin_popover.is_some() {
        el = el.pin(AgentFleetPin {
            freeze: pin.freeze,
            open_popover: pin_popover,
            hovered_id: None,
        });
    }

    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

const DEMO_NOW: i64 = 1_700_000_300_000;

fn demo_agents() -> Vec<FleetAgent> {
    vec![
        FleetAgent::new(
            "release",
            "Release Lead",
            "Ship v4.2 billing patch to staging and verify checks",
            FleetStatus::Running,
        )
        .model("Claude Sonnet 4.5")
        .avatar(FleetIcon::lucide("file-code"))
        .tools([
            FleetIcon::lucide("search"),
            FleetIcon::lucide("file-code"),
            FleetIcon::lucide("settings"),
            FleetIcon::lucide("lock"),
            FleetIcon::lucide("copy"),
        ])
        .cost(0.14)
        .started(DEMO_NOW - 240_000)
        .children([
            FleetAgent::new(
                "schema",
                "Schema Guard",
                "Validate zero-downtime billing migration",
                FleetStatus::Waiting,
            )
            .model("Claude Opus 4.5")
            .avatar(FleetIcon::lucide("lock"))
            .tools([FleetIcon::lucide("search"), FleetIcon::lucide("file-text")])
            .cost(0.34)
            .started(DEMO_NOW - 120_000)
            .ask("Drop unused column legacy_tier on prod_billing?")
            .steps([
                FleetStep::new("Parse migration SQL")
                    .tool(FleetIcon::lucide("file-code"))
                    .took(4000),
                FleetStep::new("Scan live query logs")
                    .tool(FleetIcon::lucide("search"))
                    .took(12000),
                FleetStep::new("Confirm column drop")
                    .tool(FleetIcon::lucide("lock"))
                    .status(FleetStatus::Waiting),
            ])
            .children([FleetAgent::new(
                "schema-diff",
                "Index Auditor",
                "Check composite index selectivity",
                FleetStatus::Done,
            )
            .model("GPT-5 mini")
            .tools([FleetIcon::lucide("file-text")])
            .cost(0.06)
            .started(DEMO_NOW - 110_000)
            .ended(DEMO_NOW - 78_000)
            .steps([FleetStep::new("Inspect pg_stat_user_indexes").took(9000)])]),
            FleetAgent::new(
                "smoke",
                "Smoke Runner",
                "Run checkout and webhook integration suite",
                FleetStatus::Running,
            )
            .model("GPT-5")
            .avatar(FleetIcon::lucide("repeat"))
            .tools([FleetIcon::lucide("repeat"), FleetIcon::lucide("eye")])
            .cost(0.21)
            .started(DEMO_NOW - 90_000)
            .steps([
                FleetStep::new("Seed test workspace")
                    .tool(FleetIcon::lucide("folder"))
                    .took(7000),
                FleetStep::new("Replay stripe webhooks")
                    .tool(FleetIcon::lucide("repeat"))
                    .status(FleetStatus::Running),
            ]),
            FleetAgent::new(
                "canary",
                "Canary Check",
                "Verify p99 latency under 120ms",
                FleetStatus::Failed,
            )
            .model("Gemini 3 Flash")
            .cost(0.08)
            .started(DEMO_NOW - 100_000)
            .ended(DEMO_NOW - 45_000)
            .error("eu-west-1 canary exceeded 180ms p99 for 2 minutes."),
            FleetAgent::new(
                "announce",
                "Release Notes",
                "Publish changelog once checks pass",
                FleetStatus::Queued,
            )
            .cost(0.0),
        ]),
        FleetAgent::new(
            "triage",
            "Support Triage",
            "Classify 18 overnight priority tickets",
            FleetStatus::Done,
        )
        .model("GPT-5 mini")
        .avatar(FleetIcon::lucide("inbox"))
        .tools([FleetIcon::lucide("inbox"), FleetIcon::lucide("search")])
        .cost(0.09)
        .started(DEMO_NOW - 280_000)
        .ended(DEMO_NOW - 155_000)
        .children([FleetAgent::new(
            "billing-q",
            "Billing Router",
            "Route invoice requests to finance",
            FleetStatus::Done,
        )
        .cost(0.05)
        .started(DEMO_NOW - 270_000)
        .ended(DEMO_NOW - 220_000)]),
    ]
}

fn apply_resolution(agents: &mut [FleetAgent], target_id: &str, action: FleetResolveAction) {
    for agent in agents {
        if agent.id.as_ref() == target_id {
            agent.status = match action {
                FleetResolveAction::Approve => FleetStatus::Done,
                FleetResolveAction::Reject | FleetResolveAction::Dismiss => FleetStatus::Stopped,
                FleetResolveAction::Retry => FleetStatus::Running,
            };
            for step in &mut agent.steps {
                if matches!(step.status, FleetStatus::Waiting | FleetStatus::Failed) {
                    step.status = agent.status;
                }
            }
            return;
        }
        apply_resolution(&mut agent.children, target_id, action);
    }
}

struct Demo {
    agents: Vec<FleetAgent>,
    narrow: bool,
    status_log: String,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let entity_res = cx.entity().downgrade();
        let entity_sel = cx.entity().downgrade();
        let entity_mode = cx.entity().downgrade();
        let entity_reset = cx.entity().downgrade();

        let width = if self.narrow { px(420.) } else { px(680.) };

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("agf-demo-width")
                            .secondary()
                            .small()
                            .label(if self.narrow {
                                "Switch to wide (680px)"
                            } else {
                                "Switch to narrow (420px)"
                            })
                            .on_click(move |_, _, cx| {
                                let _ = entity_mode.update(cx, |this, cx| {
                                    this.narrow = !this.narrow;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("agf-demo-reset")
                            .ghost()
                            .small()
                            .label("Reset fleet")
                            .on_click(move |_, _, cx| {
                                let _ = entity_reset.update(cx, |this, cx| {
                                    this.agents = demo_agents();
                                    this.status_log = "Fleet reset.".to_owned();
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                AgentFleet::new("agf-demo", self.agents.clone())
                    .width(width)
                    .now(DEMO_NOW)
                    .on_select(move |agent, _, cx| {
                        let msg = format!("Selected {} ({})", agent.name, agent.status.label());
                        let _ = entity_sel.update(cx, |this, cx| {
                            this.status_log = msg;
                            cx.notify();
                        });
                    })
                    .on_resolve(move |agent, action, _, cx| {
                        let aid = agent.id.to_string();
                        let msg = format!("Resolved {} -> {action:?}", agent.name);
                        let _ = entity_res.update(cx, |this, cx| {
                            apply_resolution(&mut this.agents, &aid, action);
                            this.status_log = msg;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status_log.clone()),
            )
    }
}

fn demo(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo {
        agents: demo_agents(),
        narrow: false,
        status_log: "Click a main card to open/fold its tree, or click a sub-agent to view tasks and resolve.".to_owned(),
    })
    .into()
}

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_lanes::{
    AgentLanes, AgentLanesPin, LaneAgent, LaneLogo, LaneTask, LaneTaskStatus, LaneToolIcon,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "agents",
    "tasks",
    "now",
    "span",
    "highlight",
    "width",
];

const AGENT_PROPS: &[&str] = &["id", "name", "model", "avatar"];
const TASK_PROPS: &[&str] = &[
    "id",
    "agentId",
    "title",
    "status",
    "start",
    "end",
    "handoffTo",
    "ask",
    "summary",
    "tools",
];

fn parse_agent(p: &Props) -> Result<LaneAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown lane agent prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("agent.id must be a string")?;
    let name = p.str("name").ok_or("agent.name must be a string")?;
    let mut agent = LaneAgent::new(id.to_owned(), name.to_owned());
    if let Some(model) = p.str("model") {
        agent = agent.model(model.to_owned());
    }
    if let Some(av) = p.str("avatar") {
        let logo =
            LaneLogo::from_key(av).ok_or_else(|| format!("unknown agent.avatar logo {av:?}"))?;
        agent = agent.avatar(logo);
    }
    Ok(agent)
}

fn parse_task(p: &Props) -> Result<LaneTask, String> {
    if let Some(unknown) = p.keys().find(|k| !TASK_PROPS.contains(k)) {
        return Err(format!("unknown lane task prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("task.id must be a string")?;
    let agent_id = p.str("agentId").ok_or("task.agentId must be a string")?;
    let title = p.str("title").ok_or("task.title must be a string")?;
    let status = match p.str("status").ok_or("task.status must be a string")? {
        "done" => LaneTaskStatus::Done,
        "running" => LaneTaskStatus::Running,
        "waiting" => LaneTaskStatus::Waiting,
        "failed" => LaneTaskStatus::Failed,
        other => return Err(format!("unknown task.status {other:?}")),
    };
    let start = p.i64("start").ok_or("task.start must be an integer")?;

    let mut task = LaneTask::new(
        id.to_owned(),
        agent_id.to_owned(),
        title.to_owned(),
        status,
        start,
    );
    if let Some(end) = p.i64("end") {
        task = task.end(end);
    }
    if let Some(handoff) = p.str("handoffTo") {
        task = task.handoff_to(handoff.to_owned());
    }
    if let Some(ask) = p.str("ask") {
        task = task.ask(ask.to_owned());
    }
    if let Some(summary) = p.strings("summary") {
        task = task.summary(summary.into_iter().map(ToOwned::to_owned));
    }
    if let Some(tools) = p.strings("tools") {
        let parsed = tools
            .into_iter()
            .map(|k| {
                LaneToolIcon::from_key(k).ok_or_else(|| format!("unknown task.tools icon {k:?}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        task = task.tools(parsed);
    }
    Ok(task)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-lanes prop {unknown:?}"));
    }

    let agents = props
        .objects("agents")
        .map(|arr| arr.iter().map(parse_agent).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let tasks = props
        .objects("tasks")
        .map(|arr| arr.iter().map(parse_task).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut el = AgentLanes::new(format!("story-al-{id}"), agents, tasks).pin(AgentLanesPin {
        freeze: pin.freeze,
        ..Default::default()
    });

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(now) = props.i64("now") {
        el = el.now_ms(now);
    }
    if let Some(span) = props.i64("span") {
        el = el.span_ms(span.max(60_000) as u64);
    }
    if let Some(hl) = props.str("highlight") {
        el = el.highlight(hl.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct AgentLanesDemoView {
    log: String,
}

impl Render for AgentLanesDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_open = cx.entity().clone();

        let agents = vec![
            LaneAgent::new("a1", "Claude")
                .model("Sonnet 4.5")
                .avatar(LaneLogo::Claude),
            LaneAgent::new("a2", "Codex")
                .model("GPT-5")
                .avatar(LaneLogo::OpenAi),
            LaneAgent::new("a3", "Gemini")
                .model("2.5 Pro")
                .avatar(LaneLogo::Gemini),
            LaneAgent::new("a4", "Alex Rivera").model("Planner"),
        ];

        let tasks = vec![
            LaneTask::new(
                "t0",
                "a4",
                "Scope webhook rotation",
                LaneTaskStatus::Done,
                120_000,
            )
            .end(540_000)
            .handoff_to("t1")
            .tools([LaneToolIcon::Notion, LaneToolIcon::Google])
            .summary(["Mapped 4 signing consumers", "Drafted rollout checklist"]),
            LaneTask::new(
                "t1",
                "a1",
                "Audit signature verifier",
                LaneTaskStatus::Done,
                600_000,
            )
            .end(1_080_000)
            .handoff_to("t2")
            .tools([LaneToolIcon::GitHub])
            .summary(["Found 2 single-secret checks"]),
            LaneTask::new(
                "t1b",
                "a1",
                "Write replay fixtures",
                LaneTaskStatus::Running,
                1_140_000,
            )
            .tools([LaneToolIcon::GitHub]),
            LaneTask::new(
                "t2",
                "a2",
                "Deploy dual-secret config",
                LaneTaskStatus::Waiting,
                1_140_000,
            )
            .ask("Approve rolling out rotated HMAC keys to staging.")
            .tools([LaneToolIcon::GitHub, LaneToolIcon::Slack]),
            LaneTask::new(
                "t3a",
                "a3",
                "Backfill Stripe events",
                LaneTaskStatus::Running,
                -300_000,
            )
            .tools([LaneToolIcon::Stripe]),
            LaneTask::new(
                "t3b",
                "a3",
                "Replay dead-letter queue",
                LaneTaskStatus::Failed,
                480_000,
            )
            .end(840_000),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentLanes::new("agent-lanes-demo", agents, tasks)
                    .now_ms(1_800_000)
                    .span_ms(1_800_000)
                    .w(px(740.))
                    .on_open(move |task, _, cx| {
                        let msg = format!("Opened task: {} ({})", task.title, task.id);
                        this_open.update(cx, |v, cx| {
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
    AnyView::from(cx.new(|_| AgentLanesDemoView {
        log: "Click any block to inspect its summary, or click the waiting block to Approve/Reject.".into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);

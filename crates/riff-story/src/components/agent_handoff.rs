use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_handoff::{
    AgentHandoff, AgentHandoffPin, Handoff, HandoffAgent, HandoffItem, HandoffItemKind,
    HandoffTask, HandoffTaskStatus, HandoffTool,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "agents",
    "handoffs",
    "tasks",
    "width",
    "can_assign",
    "can_restore",
];

const AGENT_PROPS: &[&str] = &["id", "name", "model", "avatar", "description", "cost"];
const TASK_PROPS: &[&str] = &[
    "id",
    "title",
    "logo",
    "description",
    "status",
    "agent",
    "note",
    "tools",
];
const TOOL_PROPS: &[&str] = &["id", "name", "logo", "detail"];
const HANDOFF_PROPS: &[&str] = &["id", "from", "to", "task", "items"];
const ITEM_PROPS: &[&str] = &["id", "label", "kind", "lost", "why"];

fn parse_task_status(s: &str) -> Result<HandoffTaskStatus, String> {
    match s {
        "todo" => Ok(HandoffTaskStatus::Todo),
        "working" => Ok(HandoffTaskStatus::Working),
        "done" => Ok(HandoffTaskStatus::Done),
        "warning" => Ok(HandoffTaskStatus::Warning),
        other => Err(format!("unknown agent-handoff task status {other:?}")),
    }
}

fn parse_item_kind(s: &str) -> Result<HandoffItemKind, String> {
    match s {
        "file" => Ok(HandoffItemKind::File),
        "source" => Ok(HandoffItemKind::Source),
        "fact" => Ok(HandoffItemKind::Fact),
        "decision" => Ok(HandoffItemKind::Decision),
        "note" => Ok(HandoffItemKind::Note),
        other => Err(format!("unknown agent-handoff item kind {other:?}")),
    }
}

fn parse_agent(p: &Props) -> Result<HandoffAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("agent.id must be a string")?;
    let name = p.str("name").ok_or("agent.name must be a string")?;
    let mut ag = HandoffAgent::new(id.to_owned(), name.to_owned());
    if let Some(model) = p.str("model") {
        ag = ag.model(model.to_owned());
    }
    if let Some(av) = p.str("avatar") {
        ag = ag.avatar_svg(format!("icons/{av}.svg"));
    }
    if let Some(desc) = p.str("description") {
        ag = ag.description(desc.to_owned());
    }
    if let Some(cost) = p.f32("cost") {
        ag = ag.cost(f64::from(cost));
    }
    Ok(ag)
}

fn parse_tool(p: &Props) -> Result<HandoffTool, String> {
    if let Some(unknown) = p.keys().find(|k| !TOOL_PROPS.contains(k)) {
        return Err(format!("unknown tool prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("tool.id must be a string")?;
    let name = p.str("name").ok_or("tool.name must be a string")?;
    let mut tl = HandoffTool::new(id.to_owned(), name.to_owned());
    if let Some(logo) = p.str("logo") {
        tl = tl.logo_svg(format!("icons/{logo}.svg"));
    }
    if let Some(detail) = p.str("detail") {
        tl = tl.detail(detail.to_owned());
    }
    Ok(tl)
}

fn parse_task(p: &Props) -> Result<HandoffTask, String> {
    if let Some(unknown) = p.keys().find(|k| !TASK_PROPS.contains(k)) {
        return Err(format!("unknown task prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("task.id must be a string")?;
    let title = p.str("title").ok_or("task.title must be a string")?;
    let status = parse_task_status(p.str("status").unwrap_or("todo"))?;
    let mut task = HandoffTask::new(id.to_owned(), title.to_owned()).status(status);
    if let Some(logo) = p.str("logo") {
        task = task.logo_svg(format!("icons/{logo}.svg"));
    }
    if let Some(desc) = p.str("description") {
        task = task.description(desc.to_owned());
    }
    if let Some(ag) = p.str("agent") {
        task = task.agent(ag.to_owned());
    }
    if let Some(note) = p.str("note") {
        task = task.note(note.to_owned());
    }
    if let Some(tools) = p.objects("tools") {
        let parsed = tools
            .iter()
            .map(parse_tool)
            .collect::<Result<Vec<_>, _>>()?;
        task = task.tools(parsed);
    }
    Ok(task)
}

fn parse_item(p: &Props) -> Result<HandoffItem, String> {
    if let Some(unknown) = p.keys().find(|k| !ITEM_PROPS.contains(k)) {
        return Err(format!("unknown handoff item prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("item.id must be a string")?;
    let label = p.str("label").ok_or("item.label must be a string")?;
    let mut item = HandoffItem::new(id.to_owned(), label.to_owned()).lost(p.bool("lost"));
    if let Some(kind) = p.str("kind") {
        item = item.kind(parse_item_kind(kind)?);
    }
    if let Some(why) = p.str("why") {
        item = item.why(why.to_owned());
    }
    Ok(item)
}

fn parse_handoff(p: &Props) -> Result<Handoff, String> {
    if let Some(unknown) = p.keys().find(|k| !HANDOFF_PROPS.contains(k)) {
        return Err(format!("unknown handoff prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("handoff.id must be a string")?;
    let from = p.str("from").ok_or("handoff.from must be a string")?;
    let to = p.str("to").ok_or("handoff.to must be a string")?;
    let task = p.str("task").ok_or("handoff.task must be a string")?;
    let items = p
        .objects("items")
        .map(|arr| arr.iter().map(parse_item).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();
    Ok(Handoff::new(
        id.to_owned(),
        from.to_owned(),
        to.to_owned(),
        task.to_owned(),
    )
    .items(items))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-handoff prop {unknown:?}"));
    }

    let agents = props
        .objects("agents")
        .map(|arr| arr.iter().map(parse_agent).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let handoffs = props
        .objects("handoffs")
        .map(|arr| arr.iter().map(parse_handoff).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let tasks = props
        .objects("tasks")
        .map(|arr| arr.iter().map(parse_task).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut el = AgentHandoff::new(format!("story-ah-{id}"), agents, handoffs)
        .tasks(tasks)
        .pin(AgentHandoffPin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if props.bool("can_assign") {
        el = el.on_assign(|_, _, _, _| {});
    }
    if props.bool("can_restore") {
        el = el.on_restore(|_, _, _, _| {});
    }

    Ok(el.into_any_element())
}

struct HandoffDemoView {
    agents: Vec<HandoffAgent>,
    tasks: Vec<HandoffTask>,
    handoffs: Vec<Handoff>,
    log: String,
}

impl Render for HandoffDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_a = cx.entity().clone();
        let this_r = cx.entity().clone();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentHandoff::new(
                    "agent-handoff-demo",
                    self.agents.clone(),
                    self.handoffs.clone(),
                )
                .tasks(self.tasks.clone())
                .w(px(920.))
                .on_assign(move |task, agent, _, cx| {
                    let tid = task.id.clone();
                    let ttitle = task.title.clone();
                    let aid = agent.id.clone();
                    let aname = agent.name.clone();
                    this_a.update(cx, |v, cx| {
                        for t in &mut v.tasks {
                            if t.id == tid {
                                t.status = HandoffTaskStatus::Working;
                                t.agent = Some(aid.clone());
                                t.note = Some("Just assigned".into());
                            }
                        }
                        v.log = format!("Assigned \"{ttitle}\" to {aname}");
                        cx.notify();
                    });
                })
                .on_restore(move |handoff, item, _, cx| {
                    let hid = handoff.id.clone();
                    let iid = item.id.clone();
                    let lbl = item.label.clone();
                    this_r.update(cx, |v, cx| {
                        for h in &mut v.handoffs {
                            if h.id == hid {
                                for it in &mut h.items {
                                    if it.id == iid {
                                        it.lost = false;
                                    }
                                }
                            }
                        }
                        v.log = format!("Restored \"{lbl}\" back into handoff {hid}");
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
    AnyView::from(cx.new(|_| HandoffDemoView {
        agents: vec![
            HandoffAgent::new("researcher", "Researcher")
                .model("claude-sonnet-4")
                .description("Gathers benchmarks, customer quotes, and release facts from workspace docs.")
                .cost(0.018),
            HandoffAgent::new("writer", "Writer")
                .model("claude-sonnet-4")
                .description("Drafts positioning copy, launch posts, and changelog notes from sourced facts.")
                .cost(0.042),
            HandoffAgent::new("reviewer", "Reviewer")
                .model("gpt-4.1")
                .description("Checks claims against sources, verifies tone, and flags missing caveats.")
                .cost(0.009),
        ],
        tasks: vec![
            HandoffTask::new("t1", "Launch post")
                .logo_svg("icons/file-text.svg")
                .status(HandoffTaskStatus::Working)
                .agent("writer")
                .note("Drafting section 3")
                .description("Announce v2.4 streaming workflows with verified customer latency benchmarks.")
                .tools([
                    HandoffTool::new("tl1", "Docs")
                        .logo_svg("icons/file-text.svg")
                        .detail("12 files"),
                    HandoffTool::new("tl2", "Search")
                        .logo_svg("icons/search.svg")
                        .detail("4 queries"),
                ]),
            HandoffTask::new("t2", "Pricing page copy")
                .logo_svg("icons/globe.svg")
                .status(HandoffTaskStatus::Todo)
                .description("Refresh enterprise tier comparison table before Q3 launch."),
            HandoffTask::new("t3", "API migration note")
                .logo_svg("icons/file-text.svg")
                .status(HandoffTaskStatus::Done)
                .note("Approved"),
            HandoffTask::new("t4", "Security FAQ")
                .logo_svg("icons/search.svg")
                .status(HandoffTaskStatus::Warning)
                .note("2 claims unverified"),
        ],
        handoffs: vec![
            Handoff::new("h2", "researcher", "writer", "t3").items([
                HandoffItem::new("i4", "v2.4 breaking changes").kind(HandoffItemKind::Decision),
                HandoffItem::new("i5", "SDK upgrade guide").kind(HandoffItemKind::Source),
            ]),
            Handoff::new("h1", "researcher", "writer", "t1").items([
                HandoffItem::new("i1", "benchmarks.md").kind(HandoffItemKind::File),
                HandoffItem::new("i2", "p99 latency dropped 42%").kind(HandoffItemKind::Fact),
                HandoffItem::new("i3", "Enterprise quote caveat")
                    .kind(HandoffItemKind::Note)
                    .lost(true)
                    .why("Trimmed when handoff summary exceeded 4k tokens."),
            ]),
            Handoff::new("h3", "writer", "reviewer", "t4").items([
                HandoffItem::new("i6", "SOC 2 Type II scope").kind(HandoffItemKind::Fact),
                HandoffItem::new("i7", "Regional residency table")
                    .kind(HandoffItemKind::File)
                    .lost(true)
                    .why("Attachment reference was dropped during markdown export."),
            ]),
        ],
        log: "Click an agent card to peek/assign tasks, or expand a handoff card to inspect and restore lost items.".into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_inbox::{
    AgentInbox, AgentInboxLane, AgentInboxPin, AgentInboxView, AgentTask, AgentTaskStatus,
    AgentTaskStep,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "action_label",
    "view",
    "lanes",
    "highlight",
    "width",
    "can_open",
    "pin_expanded_id",
    "tasks",
];

const TASK_PROPS: &[&str] = &[
    "id",
    "title",
    "description",
    "agent",
    "status",
    "elapsed_ms",
    "tools",
    "sources",
    "steps",
];

const STEP_PROPS: &[&str] = &["label", "time"];

fn parse_step(p: &Props) -> Result<AgentTaskStep, String> {
    if let Some(unknown) = p.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown task step prop {unknown:?}"));
    }
    let label = p.str("label").ok_or("step.label must be a string")?;
    let mut step = AgentTaskStep::new(label.to_owned());
    if let Some(time) = p.str("time") {
        step = step.time(time.to_owned());
    }
    Ok(step)
}

fn parse_task(p: &Props) -> Result<AgentTask, String> {
    if let Some(unknown) = p.keys().find(|k| !TASK_PROPS.contains(k)) {
        return Err(format!("unknown task prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("task.id must be a string")?;
    let title = p.str("title").ok_or("task.title must be a string")?;
    let agent = p.str("agent").ok_or("task.agent must be a string")?;
    let status = match p.str("status").ok_or("task.status must be a string")? {
        "running" => AgentTaskStatus::Running,
        "waiting" => AgentTaskStatus::Waiting,
        "done" => AgentTaskStatus::Done,
        "failed" => AgentTaskStatus::Failed,
        other => return Err(format!("unknown task.status {other:?}")),
    };

    let mut task = AgentTask::new(id.to_owned(), title.to_owned(), agent.to_owned(), status);
    if let Some(desc) = p.str("description") {
        task = task.description(desc.to_owned());
    }
    if let Some(ms) = p.i64("elapsed_ms") {
        task = task.elapsed_ms(ms.max(0) as u64);
    }
    if let Some(tools) = p.i64("tools") {
        task = task.tools(tools.max(0) as u64);
    }
    if let Some(sources) = p.i64("sources") {
        task = task.sources(sources.max(0) as u64);
    }
    if let Some(steps) = p.objects("steps") {
        let parsed = steps
            .iter()
            .map(parse_step)
            .collect::<Result<Vec<_>, _>>()?;
        task = task.steps(parsed);
    }
    Ok(task)
}

fn parse_lane(raw: &str) -> Result<AgentInboxLane, String> {
    match raw {
        "needs" => Ok(AgentInboxLane::Needs),
        "running" => Ok(AgentInboxLane::Running),
        "done" => Ok(AgentInboxLane::Done),
        other => Err(format!("unknown lane {other:?}")),
    }
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-inbox prop {unknown:?}"));
    }

    let tasks = props
        .objects("tasks")
        .map(|arr| arr.iter().map(parse_task).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut ai_pin = AgentInboxPin {
        freeze: pin.freeze,
        ..Default::default()
    };
    if let Some(exp) = props.str("pin_expanded_id") {
        ai_pin.expanded_id = Some(exp.to_owned().into());
    }

    let mut el = AgentInbox::new(format!("story-ai-{id}"), tasks).pin(ai_pin);
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(action_label) = props.str("action_label") {
        el = el.action(action_label.to_owned(), |_, _| {});
    }
    if let Some(view) = props.str("view") {
        let parsed = match view {
            "board" => AgentInboxView::Board,
            "list" => AgentInboxView::List,
            other => return Err(format!("unknown view {other:?}")),
        };
        el = el.view(parsed);
    }
    if let Some(lanes) = props.strings("lanes") {
        let parsed = lanes
            .into_iter()
            .map(parse_lane)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.lanes(parsed);
    }
    if let Some(highlight) = props.str("highlight") {
        el = el.highlight(highlight.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if props.bool("can_open") {
        el = el.on_open(|_, _, _| {});
    }

    Ok(el.into_any_element())
}

struct InboxDemoView {
    log: String,
}

impl Render for InboxDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_new = cx.entity().clone();
        let this_open = cx.entity().clone();

        let tasks = vec![
            AgentTask::new(
                "t-wait",
                "Send Q3 enterprise invoice batch",
                "Billing agent",
                AgentTaskStatus::Waiting,
            )
            .description("48 invoices validated and ready to dispatch pending your sign-off.")
            .elapsed_ms(195_000)
            .sources(12)
            .tools(4)
            .steps([
                AgentTaskStep::new("Pulled active enterprise accounts").time("3m ago"),
                AgentTaskStep::new("Verified EU VAT registrations").time("1m ago"),
                AgentTaskStep::new("Waiting for approval to send").time("now"),
            ]),
            AgentTask::new(
                "t-fail",
                "Sync HubSpot deal owners",
                "RevOps agent",
                AgentTaskStatus::Failed,
            )
            .description("CRM webhook returned HTTP 429 after 3 retry attempts.")
            .tools(3)
            .steps([AgentTaskStep::new("Rate limited by upstream API").time("4m ago")]),
            AgentTask::new(
                "t-run",
                "Draft v2.15 release notes",
                "Release agent",
                AgentTaskStatus::Running,
            )
            .description("Grouping 26 merged PRs into customer-facing changelog highlights.")
            .elapsed_ms(84_000)
            .sources(26)
            .tools(5),
            AgentTask::new(
                "t-done",
                "Triage overnight support queue",
                "Support agent",
                AgentTaskStatus::Done,
            )
            .description("Classified 19 tickets and routed 4 urgent bugs to on-call.")
            .elapsed_ms(142_000)
            .sources(19)
            .tools(6),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentInbox::new("agent-inbox-demo", tasks)
                    .w(px(960.))
                    .action("New task", move |_, cx| {
                        this_new.update(cx, |v, cx| {
                            v.log = "Clicked New task".into();
                            cx.notify();
                        });
                    })
                    .on_open(move |task, _, cx| {
                        let msg = format!("Opened task: {}", task.title);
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

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| {
    AnyView::from(cx.new(|_| InboxDemoView {
        log: "Click any card to expand its steps, then Approve, Reject, Retry, or switch Board/List."
            .into(),
    }))
});

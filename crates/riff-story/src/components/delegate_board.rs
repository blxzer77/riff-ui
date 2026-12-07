use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::delegate_board::{
    DelegateAgent, DelegateBoard, DelegateBoardPin, DelegateIcon, DelegateMode, DelegateSuggestion,
    DelegateTask,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "mode",
    "now",
    "width",
    "agents",
    "tasks",
    "suggestion",
];

const AGENT_PROPS: &[&str] = &["id", "name", "model", "avatar", "current", "rate"];
const TASK_PROPS: &[&str] = &["id", "title", "estimate", "tools", "agent_id"];
const SUGGESTION_PROPS: &[&str] = &["task_id", "agent_id"];

fn parse_icon(name: &str) -> Result<DelegateIcon, String> {
    match name {
        "slack" => Ok(DelegateIcon::Slack),
        "github" => Ok(DelegateIcon::GitHub),
        "notion" => Ok(DelegateIcon::Notion),
        "figma" => Ok(DelegateIcon::Figma),
        "stripe" => Ok(DelegateIcon::Stripe),
        "linear" => Ok(DelegateIcon::Linear),
        other => Err(format!("unknown delegate icon {other:?}")),
    }
}

fn parse_agent(p: &Props) -> Result<DelegateAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("agent.id must be a string")?;
    let name = p.str("name").ok_or("agent.name must be a string")?;
    let mut agent = DelegateAgent::new(id.to_owned(), name.to_owned());
    if let Some(model) = p.str("model") {
        agent = agent.model(model.to_owned());
    }
    if let Some(avatar) = p.str("avatar") {
        agent = agent.avatar(parse_icon(avatar)?);
    }
    if let Some(current) = p.f32("current") {
        agent = agent.current(f64::from(current));
    }
    if let Some(rate) = p.f32("rate") {
        agent = agent.rate(f64::from(rate));
    }
    Ok(agent)
}

fn parse_task(p: &Props) -> Result<DelegateTask, String> {
    if let Some(unknown) = p.keys().find(|k| !TASK_PROPS.contains(k)) {
        return Err(format!("unknown task prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("task.id must be a string")?;
    let title = p.str("title").ok_or("task.title must be a string")?;
    let estimate = p.f32("estimate").ok_or("task.estimate must be a number")?;
    let mut task = DelegateTask::new(id.to_owned(), title.to_owned(), f64::from(estimate));
    if let Some(tools) = p.strings("tools") {
        let parsed = tools
            .into_iter()
            .map(parse_icon)
            .collect::<Result<Vec<_>, _>>()?;
        task = task.tools(parsed);
    }
    if let Some(agent_id) = p.str("agent_id") {
        task = task.agent_id(agent_id.to_owned());
    }
    Ok(task)
}

fn parse_suggestion(p: &Props) -> Result<DelegateSuggestion, String> {
    if let Some(unknown) = p.keys().find(|k| !SUGGESTION_PROPS.contains(k)) {
        return Err(format!("unknown suggestion prop {unknown:?}"));
    }
    let task_id = p
        .str("task_id")
        .ok_or("suggestion.task_id must be a string")?;
    let agent_id = p
        .str("agent_id")
        .ok_or("suggestion.agent_id must be a string")?;
    Ok(DelegateSuggestion::new(
        task_id.to_owned(),
        agent_id.to_owned(),
    ))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown delegate-board prop {unknown:?}"));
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

    let mut el = DelegateBoard::new(format!("story-db-{id}"), agents, tasks)
        .on_assign(|_, _, _, _| {})
        .on_mode_change(|_, _, _| {})
        .pin(DelegateBoardPin {
            freeze: pin.freeze.or(Some(Duration::ZERO)),
            ..Default::default()
        });

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(mode) = props.str("mode") {
        let parsed = match mode {
            "auto" => DelegateMode::Auto,
            "manual" => DelegateMode::Manual,
            other => return Err(format!("unknown mode {other:?}")),
        };
        el = el.mode(parsed);
    }
    if let Some(now) = props.i64("now") {
        el = el.now(now);
    }
    if let Some(sug) = props.object("suggestion") {
        el = el.suggestion(parse_suggestion(&sug)?);
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct DelegateDemoView {
    mode: DelegateMode,
    agents: Vec<DelegateAgent>,
    tasks: Vec<DelegateTask>,
    log: String,
}

impl Render for DelegateDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_assign = cx.entity().clone();
        let this_mode = cx.entity().clone();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                DelegateBoard::new(
                    "delegate-board-demo",
                    self.agents.clone(),
                    self.tasks.clone(),
                )
                .mode(self.mode)
                .now(1_765_117_200_000)
                .on_mode_change(move |next, _, cx| {
                    this_mode.update(cx, |v, cx| {
                        v.mode = next;
                        v.log = format!("Mode switched to {next:?}");
                        cx.notify();
                    });
                })
                .on_assign(move |tid, aid, _, cx| {
                    let tid = tid.to_owned();
                    let aid = aid.map(ToOwned::to_owned);
                    this_assign.update(cx, |v, cx| {
                        if let Some(task) = v.tasks.iter_mut().find(|t| t.id.as_ref() == tid) {
                            task.agent_id = aid.clone().map(Into::into);
                        }
                        v.log = match aid {
                            Some(agent) => format!("Assigned {tid} to {agent}"),
                            None => format!("Returned {tid} to unassigned pile"),
                        };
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
    AnyView::from(cx.new(|_| DelegateDemoView {
        mode: DelegateMode::Manual,
        agents: vec![
            DelegateAgent::new("a1", "Atlas")
                .model("Claude Sonnet")
                .avatar(DelegateIcon::GitHub)
                .current(6.0)
                .rate(0.04),
            DelegateAgent::new("a2", "Nova")
                .model("GPT-5")
                .avatar(DelegateIcon::Figma)
                .rate(0.03),
            DelegateAgent::new("a3", "Kestrel")
                .model("Claude Haiku")
                .rate(0.02),
        ],
        tasks: vec![
            DelegateTask::new("u1", "Audit OAuth token scopes", 12.0)
                .tools([DelegateIcon::GitHub, DelegateIcon::Slack]),
            DelegateTask::new("u2", "Backfill EU invoice tax IDs", 18.0)
                .tools([DelegateIcon::Stripe, DelegateIcon::Notion]),
            DelegateTask::new("q1", "Migrate checkout webhooks", 14.0)
                .tool(DelegateIcon::Stripe)
                .agent_id("a1"),
            DelegateTask::new("q2", "Verify replay fixtures", 9.0)
                .tool(DelegateIcon::GitHub)
                .agent_id("a1"),
            DelegateTask::new("q3", "Refresh spacing audit", 12.0)
                .tool(DelegateIcon::Figma)
                .agent_id("a2"),
        ],
        log: "Click an unassigned task, then click an agent to delegate it, or toggle Auto.".into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);

use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::theme::RiffTheme;
use riff_ui::tool_access_map::{
    AccessTool, AgentAvatar, AgentToolGrant, MapAgent, MapAgentStatus, ToolAccessMap,
    ToolAccessMapPin, ToolCall, ToolCallStatus, ToolIcon,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const PROPS: &[&str] = &[
    "width",
    "title",
    "tools",
    "agents",
    "default_agent",
    "open_tool",
    "can_replay",
];

const TOOL_PROPS: &[&str] = &["id", "name", "icon", "description"];
const AGENT_PROPS: &[&str] = &["id", "name", "model", "avatar", "status", "task", "tools"];
const GRANT_PROPS: &[&str] = &["id", "name", "icon", "description", "calls"];
const CALL_PROPS: &[&str] = &[
    "id", "status", "input", "output", "error", "at", "duration", "replay",
];

fn parse_tool_icon(raw: &str) -> Result<ToolIcon, String> {
    match raw {
        "slack" => Ok(ToolIcon::Slack),
        "github" => Ok(ToolIcon::GitHub),
        "notion" => Ok(ToolIcon::Notion),
        "figma" => Ok(ToolIcon::Figma),
        "stripe" => Ok(ToolIcon::Stripe),
        "postgres" => Ok(ToolIcon::Postgres),
        "terminal" => Ok(ToolIcon::Terminal),
        "browser" => Ok(ToolIcon::Browser),
        other => Err(format!("unknown tool-access-map icon {other:?}")),
    }
}

fn parse_avatar(raw: &str) -> Result<AgentAvatar, String> {
    match raw {
        "claude" => Ok(AgentAvatar::Claude),
        "openai" => Ok(AgentAvatar::OpenAi),
        "gemini" => Ok(AgentAvatar::Gemini),
        "grok" => Ok(AgentAvatar::Grok),
        other => Err(format!("unknown tool-access-map avatar {other:?}")),
    }
}

fn parse_agent_status(raw: &str) -> Result<MapAgentStatus, String> {
    match raw {
        "queued" => Ok(MapAgentStatus::Queued),
        "running" => Ok(MapAgentStatus::Running),
        "waiting" => Ok(MapAgentStatus::Waiting),
        "done" => Ok(MapAgentStatus::Done),
        "failed" => Ok(MapAgentStatus::Failed),
        other => Err(format!("unknown agent status {other:?}")),
    }
}

fn parse_call_status(raw: &str) -> Result<ToolCallStatus, String> {
    match raw {
        "running" => Ok(ToolCallStatus::Running),
        "done" => Ok(ToolCallStatus::Done),
        "failed" => Ok(ToolCallStatus::Failed),
        other => Err(format!("unknown call status {other:?}")),
    }
}

fn parse_access_tool(p: &Props) -> Result<AccessTool, String> {
    if let Some(unknown) = p.keys().find(|k| !TOOL_PROPS.contains(k)) {
        return Err(format!("unknown tool prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("tool.id must be a string")?;
    let name = p.str("name").ok_or("tool.name must be a string")?;
    let mut t = AccessTool::new(id.to_owned(), name.to_owned());
    if let Some(icon) = p.str("icon") {
        t = t.icon(parse_tool_icon(icon)?);
    }
    if let Some(desc) = p.str("description") {
        t = t.description(desc.to_owned());
    }
    Ok(t)
}

fn parse_call(p: &Props) -> Result<ToolCall, String> {
    if let Some(unknown) = p.keys().find(|k| !CALL_PROPS.contains(k)) {
        return Err(format!("unknown call prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("call.id must be a string")?;
    let status = parse_call_status(p.str("status").ok_or("call.status must be a string")?)?;
    let input = p.str("input").ok_or("call.input must be a string")?;
    let mut c = ToolCall::new(id.to_owned(), status, input.to_owned());
    if let Some(output) = p.str("output") {
        c = c.output(output.to_owned());
    }
    if let Some(error) = p.str("error") {
        c = c.error(error.to_owned());
    }
    if let Some(at) = p.f32("at") {
        c = c.at(f64::from(at));
    }
    if let Some(dur) = p.f32("duration") {
        c = c.duration(f64::from(dur));
    }
    if p.bool("replay") {
        c = c.replay(true);
    }
    Ok(c)
}

fn parse_grant(p: &Props) -> Result<AgentToolGrant, String> {
    if let Some(unknown) = p.keys().find(|k| !GRANT_PROPS.contains(k)) {
        return Err(format!("unknown agent tool grant prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("grant.id must be a string")?;
    let mut g = AgentToolGrant::new(id.to_owned());
    if let Some(name) = p.str("name") {
        g = g.name(name.to_owned());
    }
    if let Some(icon) = p.str("icon") {
        g = g.icon(parse_tool_icon(icon)?);
    }
    if let Some(desc) = p.str("description") {
        g = g.description(desc.to_owned());
    }
    if let Some(calls) = p.objects("calls") {
        let parsed = calls
            .iter()
            .map(parse_call)
            .collect::<Result<Vec<_>, _>>()?;
        g = g.calls(parsed);
    }
    Ok(g)
}

fn parse_agent(p: &Props) -> Result<MapAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("agent.id must be a string")?;
    let name = p.str("name").ok_or("agent.name must be a string")?;
    let status = parse_agent_status(p.str("status").ok_or("agent.status must be a string")?)?;
    let mut ag = MapAgent::new(id.to_owned(), name.to_owned()).status(status);
    if let Some(model) = p.str("model") {
        ag = ag.model(model.to_owned());
    }
    if let Some(avatar) = p.str("avatar") {
        ag = ag.avatar(parse_avatar(avatar)?);
    }
    if let Some(task) = p.str("task") {
        ag = ag.task(task.to_owned());
    }
    if let Some(tools) = p.objects("tools") {
        let parsed = tools
            .iter()
            .map(parse_grant)
            .collect::<Result<Vec<_>, _>>()?;
        ag = ag.tools(parsed);
    }
    Ok(ag)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown tool-access-map prop {unknown:?}"));
    }

    let agents = props
        .objects("agents")
        .map(|arr| arr.iter().map(parse_agent).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let width = props.f32("width").unwrap_or(640.0);
    let mut tam_pin = ToolAccessMapPin {
        freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
        ..Default::default()
    };
    if let Some(open_tool) = props.str("open_tool") {
        tam_pin.open_tool = Some(open_tool.to_owned().into());
    }

    let mut el = ToolAccessMap::new(format!("story-tam-{id}"), agents)
        .w(px(width))
        .pin(tam_pin);

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(tools) = props.objects("tools") {
        let parsed = tools
            .iter()
            .map(parse_access_tool)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.tools(parsed);
    }
    if let Some(def_ag) = props.str("default_agent") {
        el = el.default_agent(def_ag.to_owned());
    }
    if props.bool("can_replay") {
        el = el.on_replay(|_, _, _, _, _, _| {});
    }

    Ok(div().w(px(width)).child(el).into_any_element())
}

struct ToolAccessMapDemoView {
    status: String,
    replay_seq: usize,
}

impl Render for ToolAccessMapDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let ent_agent = cx.entity().downgrade();
        let ent_replay = cx.entity().downgrade();

        let tools = vec![
            AccessTool::new("slack", "Slack")
                .icon(ToolIcon::Slack)
                .description("Post thread updates"),
            AccessTool::new("github", "GitHub")
                .icon(ToolIcon::GitHub)
                .description("Read PR diffs and checks"),
            AccessTool::new("stripe", "Stripe")
                .icon(ToolIcon::Stripe)
                .description("Inspect invoices and webhooks"),
            AccessTool::new("notion", "Notion")
                .icon(ToolIcon::Notion)
                .description("Search incident runbooks"),
            AccessTool::new("figma", "Figma")
                .icon(ToolIcon::Figma)
                .description("Read design tokens"),
            AccessTool::new("postgres", "Postgres")
                .icon(ToolIcon::Postgres)
                .description("Query read replicas"),
        ];

        let agents = vec![
            MapAgent::new("billing", "Billing agent")
                .model("Claude Opus")
                .avatar(AgentAvatar::Claude)
                .status(MapAgentStatus::Running)
                .task("Reconcile failed EU VAT webhook retries across Q3 enterprise invoices")
                .tool(
                    AgentToolGrant::new("slack")
                        .call(
                            ToolCall::new(
                                "k1",
                                ToolCallStatus::Done,
                                r##"{"channel":"#billing-ops","text":"Checking retry queue"}"##,
                            )
                            .output(r#"{"ok":true}"#)
                            .at(14_000.0)
                            .duration(290.0),
                        )
                        .call(
                            ToolCall::new(
                                "k2",
                                ToolCallStatus::Done,
                                r##"{"channel":"#billing-ops","text":"Found 3 failed VAT hooks"}"##,
                            )
                            .output(r#"{"ok":true}"#)
                            .at(46_000.0)
                            .duration(420.0),
                        ),
                )
                .tool(
                    AgentToolGrant::new("github")
                        .call(
                            ToolCall::new(
                                "g1",
                                ToolCallStatus::Done,
                                r#"{"repo":"acme/billing","pr":418}"#,
                            )
                            .output(r#"{"files":6,"checks":"pass"}"#)
                            .at(22_000.0)
                            .duration(380.0),
                        )
                        .call(
                            ToolCall::new(
                                "g2",
                                ToolCallStatus::Failed,
                                r#"{"repo":"acme/billing","ref":"v2.14.3","check":"webhook-e2e"}"#,
                            )
                            .error("HTTP 429 rate limit exceeded on check-runs endpoint")
                            .at(58_000.0)
                            .duration(940.0)
                            .replay(true),
                        ),
                )
                .tool(
                    AgentToolGrant::new("stripe")
                        .call(
                            ToolCall::new(
                                "s1",
                                ToolCallStatus::Done,
                                r#"{"customer":"cus_eu_942","limit":5}"#,
                            )
                            .output(r#"{"invoices":4}"#)
                            .at(31_000.0)
                            .duration(510.0),
                        )
                        .call(
                            ToolCall::new(
                                "s2",
                                ToolCallStatus::Running,
                                r#"{"event":"evt_1Q9xVat","action":"replay_webhook"}"#,
                            )
                            .at(79_000.0),
                        ),
                )
                .tool(AgentToolGrant::new("notion")),
            MapAgent::new("release", "Release bot")
                .model("GPT-5")
                .avatar(AgentAvatar::OpenAi)
                .status(MapAgentStatus::Done)
                .task("Draft v2.15 release notes from merged pull requests")
                .tool(
                    AgentToolGrant::new("slack").call(
                        ToolCall::new(
                            "rk1",
                            ToolCallStatus::Done,
                            r##"{"channel":"#releases","text":"v2.15 notes ready"}"##,
                        )
                        .output(r#"{"ok":true}"#)
                        .at(92_000.0)
                        .duration(240.0),
                    ),
                )
                .tool(
                    AgentToolGrant::new("github").call(
                        ToolCall::new(
                            "rg1",
                            ToolCallStatus::Done,
                            r#"{"repo":"acme/app","since":"v2.14.0"}"#,
                        )
                        .output(r#"{"merged":26}"#)
                        .at(18_000.0)
                        .duration(610.0),
                    ),
                )
                .tool(AgentToolGrant::new("notion"))
                .tool(AgentToolGrant::new("postgres")),
            MapAgent::new("triage", "Triage agent")
                .model("Gemini 2.5")
                .avatar(AgentAvatar::Gemini)
                .status(MapAgentStatus::Waiting)
                .task("Waiting for approval before updating Figma tokens")
                .tool(AgentToolGrant::new("slack"))
                .tool(AgentToolGrant::new("figma")),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ToolAccessMap::new("tool-access-map-demo", agents)
                    .tools(tools)
                    .w(px(640.))
                    .on_agent_change(move |id, _, cx| {
                        let id = id.to_owned();
                        let _ = ent_agent.update(cx, |this, cx| {
                            this.status = format!("Switched active agent to \"{id}\"");
                            cx.notify();
                        });
                    })
                    .on_replay(move |call, input, tool, agent, _, cx| {
                        let cid = call.id.clone();
                        let tname = tool.name.clone();
                        let aname = agent.name.clone();
                        let inp = input.to_owned();
                        let _ = ent_replay.update(cx, |this, cx| {
                            this.replay_seq += 1;
                            this.status = format!(
                                "Replay #{}: {aname} → {tname} ({cid}) with {inp}",
                                this.replay_seq
                            );
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| ToolAccessMapDemoView {
        status: "Switch agent tabs, click any accessible tool to inspect its Calls history, edit input, or Replay."
            .into(),
        replay_seq: 0,
    })
    .into()
}

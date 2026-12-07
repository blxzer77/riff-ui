//! Agent Findings: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AppContext as _, Context, CursorStyle, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};
use riff_ui::agent_findings::{
    AgentFindings, AgentFindingsAvatar, AgentFindingsPin, AgentFindingsStatus, Finding,
    FindingAgent, FindingSeverity,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const ROOT_PROPS: &[&str] = &["agents", "findings", "title", "rows", "now", "width"];
const AGENT_PROPS: &[&str] = &[
    "id", "name", "model", "avatar", "step", "done", "total", "status",
];
const FINDING_PROPS: &[&str] = &["id", "agentId", "title", "severity", "location", "at"];

fn parse_agent(raw: &Props) -> Result<FindingAgent, String> {
    if let Some(unknown) = raw.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("agent missing id")?;
    let name = raw.str("name").ok_or("agent missing name")?;
    let done = raw.i64("done").ok_or("agent missing done")?.max(0) as u32;
    let total = raw.i64("total").ok_or("agent missing total")?.max(0) as u32;

    let mut agent = FindingAgent::new(id.to_owned(), name.to_owned(), done, total);
    if let Some(model) = raw.str("model") {
        agent = agent.model(model.to_owned());
    }
    if let Some(avatar) = raw.str("avatar") {
        let parsed = match avatar {
            "claude" => AgentFindingsAvatar::Claude,
            "openai" => AgentFindingsAvatar::OpenAi,
            "gemini" => AgentFindingsAvatar::Gemini,
            other => AgentFindingsAvatar::Initials(other.to_owned().into()),
        };
        agent = agent.avatar(parsed);
    }
    if let Some(step) = raw.str("step") {
        agent = agent.step(step.to_owned());
    }
    if let Some(status) = raw.str("status") {
        let parsed = match status {
            "running" => AgentFindingsStatus::Running,
            "done" => AgentFindingsStatus::Done,
            "failed" => AgentFindingsStatus::Failed,
            other => return Err(format!("unknown agent status: {other}")),
        };
        agent = agent.status(parsed);
    }
    Ok(agent)
}

fn parse_finding(raw: &Props) -> Result<Finding, String> {
    if let Some(unknown) = raw.keys().find(|k| !FINDING_PROPS.contains(k)) {
        return Err(format!("unknown finding prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("finding missing id")?;
    let agent_id = raw.str("agentId").ok_or("finding missing agentId")?;
    let title = raw.str("title").ok_or("finding missing title")?;
    let severity = match raw.str("severity").ok_or("finding missing severity")? {
        "critical" => FindingSeverity::Critical,
        "warning" => FindingSeverity::Warning,
        "note" => FindingSeverity::Note,
        other => return Err(format!("unknown finding severity: {other}")),
    };
    let at = raw.i64("at").ok_or("finding missing at")?;

    let mut finding = Finding::new(
        id.to_owned(),
        agent_id.to_owned(),
        title.to_owned(),
        severity,
        at,
    );
    if let Some(location) = raw.str("location") {
        finding = finding.location(location.to_owned());
    }
    Ok(finding)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown agent-findings prop: {unknown}"));
    }
    let raw_agents = props
        .objects("agents")
        .ok_or("agent-findings missing agents array")?;
    let mut agents = Vec::with_capacity(raw_agents.len());
    for item in &raw_agents {
        agents.push(parse_agent(item)?);
    }
    let raw_findings = props
        .objects("findings")
        .ok_or("agent-findings missing findings array")?;
    let mut findings = Vec::with_capacity(raw_findings.len());
    for item in &raw_findings {
        findings.push(parse_finding(item)?);
    }

    let width = props.f32("width").unwrap_or(640.0);
    let mut el = AgentFindings::new(format!("story-af-{id}"), agents, findings)
        .width(px(width))
        .on_open(|_, _, _| {})
        .pin(AgentFindingsPin {
            selected_agent: None,
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
        });

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(rows) = props.i64("rows") {
        el = el.rows(rows.max(1) as usize);
    }
    if let Some(now) = props.i64("now") {
        el = el.now(now);
    }

    Ok(div().w(px(width)).child(el).into_any_element())
}

const DEMO_NOW: i64 = 1_760_000_000_000;

struct AgentFindingsDemo {
    tick: u32,
    last_opened: String,
}

fn demo_swarm(tick: u32) -> (Vec<FindingAgent>, Vec<Finding>) {
    let sec_done = (9 + tick).min(14);
    let perf_done = (6 + tick).min(10);
    let agents = vec![
        FindingAgent::new("sec", "Security", sec_done, 14)
            .model("Opus 4.6")
            .avatar(AgentFindingsAvatar::Claude)
            .step("Auditing token verification paths"),
        FindingAgent::new("perf", "Perf", perf_done, 10)
            .model("GPT-6")
            .avatar(AgentFindingsAvatar::OpenAi)
            .step("Profiling checkout SQL queries"),
        FindingAgent::new("types", "Type safety", 12, 12)
            .model("Gemini 2.5 Pro")
            .avatar(AgentFindingsAvatar::Gemini),
        FindingAgent::new("schema", "Schema lint", 4, 8).status(AgentFindingsStatus::Failed),
    ];
    let mut findings = vec![
        Finding::new(
            "f1",
            "sec",
            "JWT audience claim not checked on webhook",
            FindingSeverity::Critical,
            DEMO_NOW - 2_000,
        )
        .location("src/auth/verify.ts:64"),
        Finding::new(
            "f2",
            "perf",
            "N+1 query inside invoice line loader",
            FindingSeverity::Warning,
            DEMO_NOW - 38_000,
        )
        .location("src/billing/load.ts:118"),
        Finding::new(
            "f3",
            "types",
            "Unchecked cast on Stripe metadata payload",
            FindingSeverity::Warning,
            DEMO_NOW - 240_000,
        )
        .location("src/billing/stripe.ts:42"),
        Finding::new(
            "f4",
            "schema",
            "Nullable column added without default value",
            FindingSeverity::Note,
            DEMO_NOW - 3_600_000,
        )
        .location("migrations/042_vat.sql:9"),
    ];
    if tick > 0 {
        findings.push(
            Finding::new(
                "f5",
                "sec",
                "Missing rate limit on password reset endpoint",
                FindingSeverity::Critical,
                DEMO_NOW,
            )
            .location("src/auth/reset.ts:31"),
        );
    }
    (agents, findings)
}

impl Render for AgentFindingsDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak = cx.entity().downgrade();
        let (agents, findings) = demo_swarm(self.tick);

        let step_btn = {
            let weak = weak.clone();
            div()
                .id("af-demo-step")
                .role(Role::Button)
                .aria_label("Advance verification checks")
                .h(px(28.))
                .px(px(12.))
                .rounded_full()
                .bg(theme.subtle)
                .border_1()
                .border_color(theme.border)
                .flex()
                .items_center()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink)
                .cursor(CursorStyle::PointingHand)
                .on_click(move |_, _, cx| {
                    _ = weak.update(cx, |this, cx| {
                        this.tick = (this.tick + 1) % 6;
                        cx.notify();
                    });
                })
                .child("Advance checks")
                .test_support()
        };

        div()
            .w(px(640.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(step_btn)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.muted)
                            .child(self.last_opened.clone()),
                    ),
            )
            .child(
                AgentFindings::new("af-demo", agents, findings)
                    .now(DEMO_NOW)
                    .rows(4)
                    .width(px(640.))
                    .on_open(move |finding, _, cx| {
                        let msg = format!(
                            "Opened: {} ({})",
                            finding.title,
                            finding.location.as_deref().unwrap_or("no location")
                        );
                        _ = weak.update(cx, |this, cx| {
                            this.last_opened = msg;
                            cx.notify();
                        });
                    }),
            )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| AgentFindingsDemo {
        tick: 0,
        last_opened: "Click any agent row to filter findings, or click a finding to open it."
            .to_owned(),
    })
    .into()
});

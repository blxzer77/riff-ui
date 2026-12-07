use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_trail::{
    AgentTrail, AgentTrailPin, TrailAgent, TrailStep, TrailStepState, TrailSubstep,
    TrailSubstepState, TrailTool,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const FIXED_NOW: u64 = 1_700_000_000_000;

const PROPS: &[&str] = &[
    "width",
    "title",
    "agent",
    "steps",
    "expanded",
    "interactive_approval",
];

fn parse_step_state(s: &str) -> Result<TrailStepState, String> {
    match s {
        "done" => Ok(TrailStepState::Done),
        "running" => Ok(TrailStepState::Running),
        "pending" => Ok(TrailStepState::Pending),
        "waiting" => Ok(TrailStepState::Waiting),
        "failed" => Ok(TrailStepState::Failed),
        "declined" => Ok(TrailStepState::Declined),
        other => Err(format!("unknown step state {other:?}")),
    }
}

fn parse_substep_state(s: &str) -> Result<TrailSubstepState, String> {
    match s {
        "done" => Ok(TrailSubstepState::Done),
        "running" => Ok(TrailSubstepState::Running),
        "pending" => Ok(TrailSubstepState::Pending),
        other => Err(format!("unknown substep state {other:?}")),
    }
}

fn parse_substep(p: &Props) -> Result<TrailSubstep, String> {
    const SUB_KEYS: &[&str] = &["id", "title", "state", "detail"];
    if let Some(unknown) = p.keys().find(|k| !SUB_KEYS.contains(k)) {
        return Err(format!("unknown substep prop {unknown:?}"));
    }
    let title = p.str("title").ok_or("substep.title must be a string")?;
    let mut sub = TrailSubstep::new(title.to_owned());
    if let Some(id) = p.str("id") {
        sub = sub.id(id.to_owned());
    }
    if let Some(st) = p.str("state") {
        sub = sub.state(parse_substep_state(st)?);
    }
    if let Some(det) = p.str("detail") {
        sub = sub.detail(det.to_owned());
    }
    Ok(sub)
}

fn parse_step(p: &Props) -> Result<TrailStep, String> {
    const STEP_KEYS: &[&str] = &[
        "id",
        "title",
        "state",
        "duration",
        "status",
        "started_ago_ms",
        "gate",
        "tool",
        "ask",
        "substeps",
    ];
    if let Some(unknown) = p.keys().find(|k| !STEP_KEYS.contains(k)) {
        return Err(format!("unknown step prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("step.id must be a string")?;
    let title = p.str("title").unwrap_or("");
    let state = parse_step_state(p.str("state").ok_or("step.state must be a string")?)?;

    let mut step = TrailStep::new(id.to_owned(), title.to_owned(), state);
    if let Some(ms) = p.i64("duration") {
        step = step.duration(ms.max(0) as u64);
    } else if let Some(txt) = p.str("duration") {
        step = step.duration(txt.to_owned());
    }
    if let Some(st) = p.str("status") {
        step = step.status(st.to_owned());
    }
    if let Some(ago) = p.i64("started_ago_ms") {
        step = step.started_at(FIXED_NOW.saturating_sub(ago.max(0) as u64));
    }
    if p.bool("gate") {
        step = step.gate(true);
    }
    if let Some(ask) = p.str("ask") {
        step = step.ask(ask.to_owned());
    }
    if let Some(tool) = p.object("tool") {
        let name = tool.str("name").ok_or("tool.name must be a string")?;
        let logo = tool.str("logo").ok_or("tool.logo must be a string")?;
        step = step.tool(TrailTool::svg(name.to_owned(), format!("icons/{logo}.svg")));
    }
    if let Some(subs) = p.objects("substeps") {
        let parsed = subs
            .iter()
            .map(parse_substep)
            .collect::<Result<Vec<_>, _>>()?;
        step = step.substeps(parsed);
    }
    Ok(step)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut trail = AgentTrail::new(format!("story-atr-{id}"), steps)
        .now(FIXED_NOW)
        .pin(AgentTrailPin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(title) = props.str("title") {
        trail = trail.title(title.to_owned());
    }
    if let Some(ag) = props.object("agent") {
        let name = ag.str("name").ok_or("agent.name must be a string")?;
        let mut agent = TrailAgent::new(name.to_owned());
        if let Some(logo) = ag.str("logo") {
            agent = agent.logo_svg(format!("icons/{logo}.svg"));
        }
        trail = trail.agent(agent);
    }
    if let Some(exp) = props.strings("expanded") {
        trail = trail.expanded(exp.into_iter().map(str::to_owned));
    }
    if props.bool("interactive_approval") {
        trail = trail.on_approve(|_, _, _| {}).on_decline(|_, _, _| {});
    }
    if let Some(w) = props.f32("width") {
        trail = trail.w(px(w));
    }

    Ok(trail.into_any_element())
}

struct Demo {
    steps: Vec<TrailStep>,
}

impl Demo {
    fn new() -> Self {
        Self {
            steps: vec![
                TrailStep::new("repro", "Reproduce timeout locally", TrailStepState::Done)
                    .duration(4200u64)
                    .tool(TrailTool::svg("Search", "icons/search.svg")),
                TrailStep::new("patch", "Patch retry backoff", TrailStepState::Running)
                    .status("Editing")
                    .started_at(FIXED_NOW - 14_000)
                    .tool(TrailTool::svg("Editor", "icons/file-text.svg"))
                    .substeps([
                        TrailSubstep::new("Read checkout client")
                            .state(TrailSubstepState::Done)
                            .detail("src/api/checkout.ts"),
                        TrailSubstep::new("Update retry wrapper")
                            .state(TrailSubstepState::Running)
                            .detail("src/checkout/components/RetryWrapper.tsx:1284"),
                        TrailSubstep::new("Run unit tests").state(TrailSubstepState::Pending),
                    ]),
                TrailStep::new("deploy", "Deploy hotfix to prod", TrailStepState::Waiting)
                    .gate(true)
                    .tool(TrailTool::svg("Deploy", "icons/globe.svg"))
                    .ask("Promote checkout-worker v2.18 to production?"),
                TrailStep::new("verify", "Verify error rate drop", TrailStepState::Pending),
            ],
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let entity_dec = cx.entity().clone();

        div().p(px(24.)).child(
            AgentTrail::new("agent-trail-demo", self.steps.clone())
                .title("Fix checkout timeout")
                .agent(TrailAgent::new("Coder").logo_svg("icons/settings.svg"))
                .now(FIXED_NOW)
                .on_approve(move |step_id, _, cx| {
                    let target = step_id.to_owned();
                    entity.update(cx, |this, cx| {
                        for s in &mut this.steps {
                            if s.id.as_ref() == target {
                                s.state = TrailStepState::Done;
                                s.duration = Some(1200u64.into());
                            }
                        }
                        cx.notify();
                    });
                })
                .on_decline(move |step_id, _, cx| {
                    let target = step_id.to_owned();
                    entity_dec.update(cx, |this, cx| {
                        for s in &mut this.steps {
                            if s.id.as_ref() == target {
                                s.state = TrailStepState::Declined;
                            }
                        }
                        cx.notify();
                    });
                }),
        )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| AnyView::from(cx.new(|_| Demo::new())));

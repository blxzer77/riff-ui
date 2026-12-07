use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use riff_ui::agent_monitor::{
    AgentAsk, AgentCurrent, AgentIdentity, AgentMonitor, AgentMonitorPin, AgentMonitorState,
    AgentOutcome, AgentRunStep, AgentStepKind, AgentStepState,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "state",
    "agent",
    "steps",
    "current",
    "since",
    "until",
    "pausedFor",
    "cost",
    "ask",
    "outcome",
    "error",
    "defaultFolded",
    "width",
    "can_pause",
    "can_resume",
    "can_cancel",
    "can_allow",
    "can_decline",
    "can_retry",
    "can_open_log",
];

const AGENT_PROPS: &[&str] = &["name", "role", "mark"];
const STEP_PROPS: &[&str] = &[
    "id", "label", "kind", "icon", "tool", "detail", "output", "state", "since", "took",
];
const CURRENT_PROPS: &[&str] = &["label", "kind", "icon"];
const ASK_PROPS: &[&str] = &["title", "command", "icon"];
const OUTCOME_PROPS: &[&str] = &["added", "removed", "files", "note"];

fn parse_state(s: &str) -> Result<AgentMonitorState, String> {
    match s {
        "idle" => Ok(AgentMonitorState::Idle),
        "running" => Ok(AgentMonitorState::Running),
        "waiting" => Ok(AgentMonitorState::Waiting),
        "paused" => Ok(AgentMonitorState::Paused),
        "finished" => Ok(AgentMonitorState::Finished),
        "failed" => Ok(AgentMonitorState::Failed),
        "cancelled" => Ok(AgentMonitorState::Cancelled),
        other => Err(format!("unknown agent-monitor state {other:?}")),
    }
}

fn parse_kind(s: &str) -> Result<AgentStepKind, String> {
    match s {
        "read" => Ok(AgentStepKind::Read),
        "search" => Ok(AgentStepKind::Search),
        "edit" => Ok(AgentStepKind::Edit),
        "run" => Ok(AgentStepKind::Run),
        "think" => Ok(AgentStepKind::Think),
        "web" => Ok(AgentStepKind::Web),
        other => Err(format!("unknown agent-monitor step kind {other:?}")),
    }
}

fn parse_step_state(s: &str) -> Result<AgentStepState, String> {
    match s {
        "queued" => Ok(AgentStepState::Queued),
        "running" => Ok(AgentStepState::Running),
        "done" => Ok(AgentStepState::Done),
        "failed" => Ok(AgentStepState::Failed),
        other => Err(format!("unknown agent-monitor step state {other:?}")),
    }
}

fn parse_step(p: &Props) -> Result<AgentRunStep, String> {
    if let Some(unknown) = p.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown step prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("step.id must be a string")?;
    let label = p.str("label").ok_or("step.label must be a string")?;
    let state = parse_step_state(p.str("state").ok_or("step.state must be a string")?)?;
    let mut step = AgentRunStep::new(id.to_owned(), label.to_owned(), state);
    if let Some(k) = p.str("kind") {
        step = step.kind(parse_kind(k)?);
    }
    if let Some(icon) = p.str("icon") {
        step = step.icon_svg(format!("icons/{icon}.svg"));
    }
    if let Some(tool) = p.str("tool") {
        step = step.tool(tool.to_owned());
    }
    if let Some(detail) = p.str("detail") {
        step = step.detail(detail.to_owned());
    }
    if let Some(output) = p.str("output") {
        step = step.output(output.to_owned());
    }
    if let Some(since) = p.i64("since") {
        step = step.since(since.max(0) as u64);
    }
    if let Some(took) = p.i64("took") {
        step = step.took(took.max(0) as u64);
    }
    Ok(step)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-monitor prop {unknown:?}"));
    }

    let state = parse_state(props.str("state").unwrap_or("idle"))?;
    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut monitor = AgentMonitor::new(format!("story-agm-{id}"), steps)
        .state(state)
        .default_folded(props.bool("defaultFolded"))
        .pin(AgentMonitorPin {
            freeze: pin.freeze,
            now_ms: props.i64("until").map(|v| v.max(0) as u64),
            ..Default::default()
        });

    if let Some(ag) = props.object("agent") {
        if let Some(unknown) = ag.keys().find(|k| !AGENT_PROPS.contains(k)) {
            return Err(format!("unknown agent prop {unknown:?}"));
        }
        let name = ag.str("name").ok_or("agent.name must be a string")?;
        let mut ident = AgentIdentity::new(name.to_owned());
        if let Some(role) = ag.str("role") {
            ident = ident.role(role.to_owned());
        }
        if let Some(mark) = ag.str("mark") {
            ident = ident.mark_svg(format!("icons/{mark}.svg"));
        }
        monitor = monitor.agent(ident);
    }

    if let Some(cur) = props.object("current") {
        if let Some(unknown) = cur.keys().find(|k| !CURRENT_PROPS.contains(k)) {
            return Err(format!("unknown current prop {unknown:?}"));
        }
        let label = cur.str("label").ok_or("current.label must be a string")?;
        let mut c = AgentCurrent::new(label.to_owned());
        if let Some(k) = cur.str("kind") {
            c = c.kind(parse_kind(k)?);
        }
        if let Some(icon) = cur.str("icon") {
            c = c.icon_svg(format!("icons/{icon}.svg"));
        }
        monitor = monitor.current(c);
    }

    if let Some(since) = props.i64("since") {
        monitor = monitor.since(since.max(0) as u64);
    }
    if let Some(until) = props.i64("until") {
        monitor = monitor.until(until.max(0) as u64);
    }
    if let Some(paused) = props.i64("pausedFor") {
        monitor = monitor.paused_for(paused.max(0) as u64);
    }
    if let Some(cost) = props.f32("cost") {
        monitor = monitor.cost(f64::from(cost));
    }

    if let Some(ask_obj) = props.object("ask") {
        if let Some(unknown) = ask_obj.keys().find(|k| !ASK_PROPS.contains(k)) {
            return Err(format!("unknown ask prop {unknown:?}"));
        }
        let title = ask_obj.str("title").ok_or("ask.title must be a string")?;
        let mut ask = AgentAsk::new(title.to_owned());
        if let Some(cmd) = ask_obj.str("command") {
            ask = ask.command(cmd.to_owned());
        }
        if let Some(icon) = ask_obj.str("icon") {
            ask = ask.icon_svg(format!("icons/{icon}.svg"));
        }
        monitor = monitor.ask(ask);
    }

    if let Some(out_obj) = props.object("outcome") {
        if let Some(unknown) = out_obj.keys().find(|k| !OUTCOME_PROPS.contains(k)) {
            return Err(format!("unknown outcome prop {unknown:?}"));
        }
        let mut out = AgentOutcome::new();
        if let Some(v) = out_obj.i64("added") {
            out = out.added(v.max(0) as u64);
        }
        if let Some(v) = out_obj.i64("removed") {
            out = out.removed(v.max(0) as u64);
        }
        if let Some(v) = out_obj.i64("files") {
            out = out.files(v.max(0) as u64);
        }
        if let Some(note) = out_obj.str("note") {
            out = out.note(note.to_owned());
        }
        monitor = monitor.outcome(out);
    }

    if let Some(err) = props.str("error") {
        monitor = monitor.error(err.to_owned());
    }
    if let Some(w) = props.f32("width") {
        monitor = monitor.w(px(w));
    }
    if props.bool("can_pause") {
        monitor = monitor.on_pause(|_, _| {});
    }
    if props.bool("can_resume") {
        monitor = monitor.on_resume(|_, _| {});
    }
    if props.bool("can_cancel") {
        monitor = monitor.on_cancel(|_, _| {});
    }
    if props.bool("can_allow") {
        monitor = monitor.on_allow(|_, _| {});
    }
    if props.bool("can_decline") {
        monitor = monitor.on_decline(|_, _| {});
    }
    if props.bool("can_retry") {
        monitor = monitor.on_retry(|_, _| {});
    }
    if props.bool("can_open_log") {
        monitor = monitor.on_open_log(|_, _| {});
    }

    Ok(monitor.into_any_element())
}

const DEMO_START: u64 = 1_700_000_000_000;

struct MonitorDemoView {
    state: AgentMonitorState,
    log: String,
}

impl Render for MonitorDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_p = cx.entity().clone();
        let this_r = cx.entity().clone();
        let this_c = cx.entity().clone();
        let this_a = cx.entity().clone();
        let this_d = cx.entity().clone();
        let this_retry = cx.entity().clone();
        let this_log = cx.entity().clone();

        let steps = vec![
            AgentRunStep::new("s1", "Read checkout client", AgentStepState::Done)
                .kind(AgentStepKind::Read)
                .tool("Read")
                .since(DEMO_START)
                .took(4_200)
                .detail("Inspected retry loop and timeout constants")
                .output("src/api/checkout.ts (142 lines)"),
            AgentRunStep::new("s2", "Search webhook callers", AgentStepState::Done)
                .kind(AgentStepKind::Search)
                .tool("Search")
                .since(DEMO_START + 4_200)
                .took(18_400)
                .detail("Found 4 webhook consumers across billing and checkout"),
            AgentRunStep::new(
                "s3",
                "Patch retry middleware",
                if self.state == AgentMonitorState::Failed {
                    AgentStepState::Failed
                } else if self.state == AgentMonitorState::Finished {
                    AgentStepState::Done
                } else {
                    AgentStepState::Running
                },
            )
            .kind(AgentStepKind::Edit)
            .tool("Editor")
            .since(DEMO_START + 22_600)
            .took(31_000),
            AgentRunStep::new(
                "s4",
                "Run contract tests",
                if self.state == AgentMonitorState::Finished {
                    AgentStepState::Done
                } else {
                    AgentStepState::Queued
                },
            )
            .kind(AgentStepKind::Run)
            .tool("Terminal")
            .since(DEMO_START + 53_600)
            .took(24_000),
        ];

        let mut bar = div().flex().flex_wrap().gap(px(6.));
        for (lbl, st) in [
            ("Running", AgentMonitorState::Running),
            ("Waiting", AgentMonitorState::Waiting),
            ("Paused", AgentMonitorState::Paused),
            ("Finished", AgentMonitorState::Finished),
            ("Failed", AgentMonitorState::Failed),
        ] {
            let e = cx.entity().clone();
            let active = self.state == st;
            bar = bar.child(
                div()
                    .id(format!("demo-agm-st-{lbl}"))
                    .px(px(10.))
                    .h(px(28.))
                    .rounded(px(8.))
                    .bg(if active { theme.ink } else { theme.subtle })
                    .text_color(if active { theme.on_primary } else { theme.ink })
                    .text_size(px(12.))
                    .flex()
                    .items_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_click(move |_, _, cx| {
                        e.update(cx, |v, cx| {
                            v.state = st;
                            v.log = format!("Switched state to {}", st.label());
                            cx.notify();
                        });
                    })
                    .child(lbl),
            );
        }

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(bar)
            .child(
                AgentMonitor::new("agent-monitor-demo", steps)
                    .state(self.state)
                    .agent(AgentIdentity::new("Coder").role("Repo agent"))
                    .since(DEMO_START)
                    .until(DEMO_START + 84_000)
                    .cost(0.042)
                    .ask(AgentAsk::new("Run migration").command("pnpm db:migrate"))
                    .outcome(AgentOutcome::new().added(48).removed(12).files(3))
                    .error("Contract test exited with status 1")
                    .on_pause(move |_, cx| {
                        this_p.update(cx, |v, cx| {
                            v.state = AgentMonitorState::Paused;
                            v.log = "Paused agent".into();
                            cx.notify();
                        });
                    })
                    .on_resume(move |_, cx| {
                        this_r.update(cx, |v, cx| {
                            v.state = AgentMonitorState::Running;
                            v.log = "Resumed agent".into();
                            cx.notify();
                        });
                    })
                    .on_cancel(move |_, cx| {
                        this_c.update(cx, |v, cx| {
                            v.state = AgentMonitorState::Cancelled;
                            v.log = "Cancelled run".into();
                            cx.notify();
                        });
                    })
                    .on_allow(move |_, cx| {
                        this_a.update(cx, |v, cx| {
                            v.state = AgentMonitorState::Running;
                            v.log = "Allowed requested command".into();
                            cx.notify();
                        });
                    })
                    .on_decline(move |_, cx| {
                        this_d.update(cx, |v, cx| {
                            v.state = AgentMonitorState::Cancelled;
                            v.log = "Declined requested command".into();
                            cx.notify();
                        });
                    })
                    .on_retry(move |_, cx| {
                        this_retry.update(cx, |v, cx| {
                            v.state = AgentMonitorState::Running;
                            v.log = "Retrying run".into();
                            cx.notify();
                        });
                    })
                    .on_open_log(move |_, cx| {
                        this_log.update(cx, |v, cx| {
                            v.log = "Opened run log".into();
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
    AnyView::from(cx.new(|_| {
        MonitorDemoView {
        state: AgentMonitorState::Running,
        log: "Click steps or strip segments to inspect, collapse to folded pill, or switch states."
            .into(),
    }
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);

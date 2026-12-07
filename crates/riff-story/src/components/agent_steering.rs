use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::agent_steering::{
    AgentSteering, AgentSteeringPin, AgentSteeringStatus, SteerNote, SteerPicked, SteerStep,
    SteerStepStatus,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "agent",
    "status",
    "elapsed_ms",
    "width",
    "steps",
    "queue",
    "placeholder",
    "highlight",
    "compose",
    "draft",
    "can_pause",
    "can_resume",
    "can_interrupt",
    "can_remove",
];

const STEP_PROPS: &[&str] = &[
    "id",
    "title",
    "status",
    "duration_ms",
    "elapsed_ms",
    "notes",
];

const NOTE_PROPS: &[&str] = &["id", "text", "picked"];

fn parse_note(p: &Props) -> Result<SteerNote, String> {
    if let Some(unknown) = p.keys().find(|k| !NOTE_PROPS.contains(k)) {
        return Err(format!("unknown note prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("note.id must be a string")?;
    let text = p.str("text").ok_or("note.text must be a string")?;
    let mut note = SteerNote::new(id.to_owned(), text.to_owned());
    if let Some(picked) = p.str("picked") {
        let parsed = match picked {
            "next" => SteerPicked::Next,
            "now" => SteerPicked::Now,
            other => return Err(format!("unknown note.picked {other:?}")),
        };
        note = note.picked(parsed);
    }
    Ok(note)
}

fn parse_step(p: &Props) -> Result<SteerStep, String> {
    if let Some(unknown) = p.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown step prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("step.id must be a string")?;
    let title = p.str("title").ok_or("step.title must be a string")?;
    let status = match p.str("status").unwrap_or("pending") {
        "done" => SteerStepStatus::Done,
        "active" => SteerStepStatus::Active,
        "pending" => SteerStepStatus::Pending,
        other => return Err(format!("unknown step.status {other:?}")),
    };
    let mut step = SteerStep::new(id.to_owned(), title.to_owned()).status(status);
    if let Some(ms) = p.i64("duration_ms") {
        step = step.duration_ms(ms.max(0) as u64);
    }
    if let Some(ms) = p.i64("elapsed_ms") {
        step = step.elapsed_ms(ms.max(0) as u64);
    }
    if let Some(notes) = p.objects("notes") {
        let parsed = notes
            .iter()
            .map(parse_note)
            .collect::<Result<Vec<_>, _>>()?;
        step = step.notes(parsed);
    }
    Ok(step)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-steering prop {unknown:?}"));
    }

    let title = props.str("title").ok_or("title must be a string")?;
    let status = match props.str("status").unwrap_or("running") {
        "running" => AgentSteeringStatus::Running,
        "paused" => AgentSteeringStatus::Paused,
        "done" => AgentSteeringStatus::Done,
        other => return Err(format!("unknown status {other:?}")),
    };

    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let queue = props
        .objects("queue")
        .map(|arr| arr.iter().map(parse_note).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut as_pin = AgentSteeringPin {
        freeze: pin.freeze,
        ..Default::default()
    };
    if let Some(ms) = props.i64("elapsed_ms") {
        as_pin.elapsed_ms = Some(ms.max(0) as u64);
    }
    if let Some(d) = props.str("draft") {
        as_pin.draft = Some(d.to_owned().into());
    }

    let mut el = AgentSteering::new(format!("story-as-{id}"), title.to_owned(), steps)
        .status(status)
        .queue(queue)
        .compose(props.bool_or("compose", true))
        .on_queue(|_, _, _| {})
        .pin(as_pin);

    if let Some(agent) = props.str("agent") {
        el = el.agent(agent.to_owned());
    }
    if let Some(ph) = props.str("placeholder") {
        el = el.placeholder(ph.to_owned());
    }
    if let Some(ids) = props.strings("highlight") {
        el = el.highlight(ids.into_iter().map(ToOwned::to_owned));
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if props.bool("can_pause") {
        el = el.on_pause(|_, _| {});
    }
    if props.bool("can_resume") {
        el = el.on_resume(|_, _| {});
    }
    if props.bool("can_interrupt") {
        el = el.on_interrupt(|_, _, _, _| {});
    }
    if props.bool("can_remove") {
        el = el.on_remove(|_, _, _| {});
    }

    Ok(el.into_any_element())
}

struct SteeringDemoView {
    status: AgentSteeringStatus,
    steps: Vec<SteerStep>,
    queue: Vec<SteerNote>,
    next_id: usize,
    log: String,
}

impl Render for SteeringDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_q = cx.entity().clone();
        let this_i = cx.entity().clone();
        let this_r = cx.entity().clone();
        let this_p = cx.entity().clone();
        let this_res = cx.entity().clone();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentSteering::new(
                    "agent-steering-demo",
                    "Migrate checkout webhooks",
                    self.steps.clone(),
                )
                .agent("Repo agent")
                .status(self.status)
                .queue(self.queue.clone())
                .elapsed_ms(126_000)
                .on_queue(move |text, _, cx| {
                    let owned = text.to_owned();
                    this_q.update(cx, |v, cx| {
                        v.next_id += 1;
                        let nid: SharedString = format!("q{}", v.next_id).into();
                        v.queue.push(SteerNote::new(nid, owned.clone()));
                        v.log = format!("Queued: {owned}");
                        cx.notify();
                    });
                })
                .on_interrupt(move |text, queued_id, _, cx| {
                    let owned = text.to_owned();
                    let qid = queued_id.map(ToOwned::to_owned);
                    this_i.update(cx, |v, cx| {
                        if let Some(id) = &qid {
                            v.queue.retain(|n| n.id.as_ref() != id.as_str());
                        }
                        v.next_id += 1;
                        let nid: SharedString = format!("n{}", v.next_id).into();
                        if let Some(active) = v
                            .steps
                            .iter_mut()
                            .find(|s| s.status == SteerStepStatus::Active)
                        {
                            active
                                .notes
                                .push(SteerNote::new(nid, owned.clone()).picked(SteerPicked::Now));
                        }
                        v.log = format!("Interrupted now: {owned}");
                        cx.notify();
                    });
                })
                .on_remove(move |id, _, cx| {
                    let owned = id.to_owned();
                    this_r.update(cx, |v, cx| {
                        v.queue.retain(|n| n.id.as_ref() != owned.as_str());
                        v.log = format!("Removed queued note {owned}");
                        cx.notify();
                    });
                })
                .on_pause(move |_, cx| {
                    this_p.update(cx, |v, cx| {
                        v.status = AgentSteeringStatus::Paused;
                        v.log = "Paused run".into();
                        cx.notify();
                    });
                })
                .on_resume(move |_, cx| {
                    this_res.update(cx, |v, cx| {
                        v.status = AgentSteeringStatus::Running;
                        v.log = "Resumed run".into();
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
    AnyView::from(cx.new(|_| SteeringDemoView {
        status: AgentSteeringStatus::Running,
        steps: vec![
            SteerStep::new("s1", "Scan webhook handlers and fixtures")
                .done()
                .duration_ms(24_300),
            SteerStep::new("s2", "Rewrite signature verification middleware")
                .active()
                .elapsed_ms(18_400)
                .note(
                    SteerNote::new("n1", "Keep legacy HMAC header accepted for 7 days")
                        .picked(SteerPicked::Now),
                ),
            SteerStep::new("s3", "Update contract tests").pending(),
            SteerStep::new("s4", "Open pull request with rollout notes").pending(),
        ],
        queue: vec![SteerNote::new(
            "q1",
            "Run the Stripe replay fixture before opening the PR",
        )],
        next_id: 1,
        log:
            "Type a note and press Enter to queue, click Now to interrupt, or pause/resume.".into(),
    }))
});

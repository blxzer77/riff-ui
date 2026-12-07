use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::run_controls::{
    QueuedPrompt, RunAgent, RunControls, RunControlsPin, RunMode, RunPermission, RunStatus,
    RunSteer,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "agent",
    "prompt",
    "answer",
    "status",
    "steers",
    "queue",
    "mode",
    "permission",
    "context",
    "took",
    "placeholder",
    "width",
];

const AGENT_PROPS: &[&str] = &["id", "name"];
const STEER_PROPS: &[&str] = &["at", "text"];
const QUEUE_PROPS: &[&str] = &["id", "text"];

fn parse_agent(p: &Props) -> Result<RunAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("agent.id must be a string")?;
    let name = p.str("name").ok_or("agent.name must be a string")?;
    Ok(RunAgent::new(id.to_owned(), name.to_owned()))
}

fn parse_steer(p: &Props) -> Result<RunSteer, String> {
    if let Some(unknown) = p.keys().find(|k| !STEER_PROPS.contains(k)) {
        return Err(format!("unknown steer prop {unknown:?}"));
    }
    let at = p.i64("at").ok_or("steer.at must be an integer")?;
    let text = p.str("text").ok_or("steer.text must be a string")?;
    Ok(RunSteer::new(at.max(0) as usize, text.to_owned()))
}

fn parse_queued(p: &Props) -> Result<QueuedPrompt, String> {
    if let Some(unknown) = p.keys().find(|k| !QUEUE_PROPS.contains(k)) {
        return Err(format!("unknown queue item prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("queue.id must be a string")?;
    let text = p.str("text").ok_or("queue.text must be a string")?;
    Ok(QueuedPrompt::new(id.to_owned(), text.to_owned()))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown run-controls prop {unknown:?}"));
    }

    let status = match props.str("status").unwrap_or("idle") {
        "idle" => RunStatus::Idle,
        "running" => RunStatus::Running,
        "stopped" => RunStatus::Stopped,
        "error" => RunStatus::Error,
        "done" => RunStatus::Done,
        other => return Err(format!("unknown status {other:?}")),
    };

    let mode = match props.str("mode").unwrap_or("act") {
        "chat" => RunMode::Chat,
        "act" => RunMode::Act,
        other => return Err(format!("unknown mode {other:?}")),
    };

    let permission = match props.str("permission").unwrap_or("ask") {
        "ask" => RunPermission::Ask,
        "edits" => RunPermission::Edits,
        "full" => RunPermission::Full,
        other => return Err(format!("unknown permission {other:?}")),
    };

    let mut el = RunControls::new(format!("story-rcl-{id}"))
        .status(status)
        .mode(mode)
        .permission(permission)
        .on_send(|_, _, _| {})
        .on_steer(|_, _, _| {})
        .on_queue(|_, _, _| {})
        .on_unqueue(|_, _, _| {})
        .on_stop(|_, _| {})
        .on_resume(|_, _| {})
        .on_retry(|_, _| {})
        .on_dismiss(|_, _| {})
        .pin(RunControlsPin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(agent_obj) = props.object("agent") {
        el = el.agent(parse_agent(&agent_obj)?);
    }
    if let Some(prompt) = props.str("prompt") {
        el = el.prompt(prompt.to_owned());
    }
    if let Some(answer) = props.str("answer") {
        el = el.answer(answer.to_owned());
    }
    if let Some(steers) = props.objects("steers") {
        let parsed = steers
            .iter()
            .map(parse_steer)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.steers(parsed);
    }
    if let Some(queue) = props.objects("queue") {
        let parsed = queue
            .iter()
            .map(parse_queued)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.queue(parsed);
    }
    if let Some(ctx) = props.f32("context") {
        el = el.context(ctx);
    }
    if let Some(took) = props.i64("took") {
        el = el.took(took.max(0) as u64);
    }
    if let Some(ph) = props.str("placeholder") {
        el = el.placeholder(ph.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct RunControlsDemoView {
    prompt: Option<SharedString>,
    answer: String,
    status: RunStatus,
    steers: Vec<RunSteer>,
    queue: Vec<QueuedPrompt>,
    mode: RunMode,
    permission: RunPermission,
    context: f32,
    next_q: usize,
    log: String,
}

impl Render for RunControlsDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let e_send = cx.entity().clone();
        let e_steer = cx.entity().clone();
        let e_queue = cx.entity().clone();
        let e_unq = cx.entity().clone();
        let e_stop = cx.entity().clone();
        let e_res = cx.entity().clone();
        let e_ret = cx.entity().clone();
        let e_dis = cx.entity().clone();
        let e_mode = cx.entity().clone();
        let e_perm = cx.entity().clone();

        let mut rc = RunControls::new("run-controls-demo")
            .agent(RunAgent::new("repo-agent", "Repo agent"))
            .answer(self.answer.clone())
            .status(self.status)
            .steers(self.steers.clone())
            .queue(self.queue.clone())
            .mode(self.mode)
            .permission(self.permission)
            .context(self.context)
            .took(14)
            .w(px(540.))
            .on_send(move |text, _, cx| {
                let owned = text.to_owned();
                e_send.update(cx, |v, cx| {
                    v.prompt = Some(owned.clone().into());
                    v.answer = format!(
                        "Working on \"{owned}\" — scanning workspace modules and drafting minimal changes"
                    );
                    v.steers.clear();
                    v.status = RunStatus::Running;
                    v.context = (v.context + 0.08).min(0.96);
                    v.log = format!("Sent: {owned}");
                    cx.notify();
                });
            })
            .on_steer(move |text, _, cx| {
                let owned = text.to_owned();
                e_steer.update(cx, |v, cx| {
                    let at = v.answer.encode_utf16().count();
                    v.steers.push(RunSteer::new(at, owned.clone()));
                    v.answer
                        .push_str(" — adjusting approach per your steer note");
                    v.log = format!("Steered: {owned}");
                    cx.notify();
                });
            })
            .on_queue(move |text, _, cx| {
                let owned = text.to_owned();
                e_queue.update(cx, |v, cx| {
                    v.next_q += 1;
                    v.queue
                        .push(QueuedPrompt::new(format!("q{}", v.next_q), owned.clone()));
                    v.log = format!("Queued: {owned}");
                    cx.notify();
                });
            })
            .on_unqueue(move |id, _, cx| {
                let owned = id.to_owned();
                e_unq.update(cx, |v, cx| {
                    v.queue.retain(|q| q.id.as_ref() != owned.as_str());
                    v.log = format!("Unqueued {owned}");
                    cx.notify();
                });
            })
            .on_stop(move |_, cx| {
                e_stop.update(cx, |v, cx| {
                    v.status = RunStatus::Stopped;
                    v.log = "Stopped run".into();
                    cx.notify();
                });
            })
            .on_resume(move |_, cx| {
                e_res.update(cx, |v, cx| {
                    v.status = RunStatus::Running;
                    v.answer.push_str(" and completing verification checks.");
                    v.log = "Resumed run".into();
                    cx.notify();
                });
            })
            .on_retry(move |_, cx| {
                e_ret.update(cx, |v, cx| {
                    v.status = RunStatus::Done;
                    v.log = "Retried and finished".into();
                    cx.notify();
                });
            })
            .on_dismiss(move |_, cx| {
                e_dis.update(cx, |v, cx| {
                    v.prompt = None;
                    v.answer.clear();
                    v.steers.clear();
                    v.status = RunStatus::Idle;
                    v.log = "Dismissed run".into();
                    cx.notify();
                });
            })
            .on_mode_change(move |m, _, cx| {
                e_mode.update(cx, |v, cx| {
                    v.mode = m;
                    v.log = format!("Mode -> {m:?}");
                    cx.notify();
                });
            })
            .on_permission_change(move |p, _, cx| {
                e_perm.update(cx, |v, cx| {
                    v.permission = p;
                    v.log = format!("Permission -> {}", p.label());
                    cx.notify();
                });
            });

        if let Some(p) = &self.prompt {
            rc = rc.prompt(p.clone());
        }

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(rc)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    AnyView::from(cx.new(|_| RunControlsDemoView {
        prompt: Some(
            "Refactor the webhook verifier to support rotated signing secrets without dropping in-flight deliveries."
                .into(),
        ),
        answer: "I scanned the webhook middleware and found two places reading a single signing secret. Updating the verifier to accept a rolling list of active keys".into(),
        status: RunStatus::Running,
        steers: vec![RunSteer::new(87, "Keep legacy header for 7 days")],
        queue: vec![QueuedPrompt::new(
            "q1",
            "Add a replay fixture test for rotated keys",
        )],
        mode: RunMode::Act,
        permission: RunPermission::Ask,
        context: 0.42,
        next_q: 1,
        log: "Type to Steer/Queue, press Esc to stop, or switch Chat/Act and permissions.".into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);

use std::collections::HashMap;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::flow_builder::{
    FlowBuilder, FlowBuilderPin, FlowIcon, FlowPath, FlowStep, FlowStepKind, FlowStepStatus,
    count_steps,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "name",
    "steps",
    "status",
    "default_selected",
    "height",
    "width",
    "can_run",
    "can_stop",
];
const STEP_PROPS: &[&str] = &["id", "kind", "title", "detail", "note", "icon", "paths"];
const PATH_PROPS: &[&str] = &["id", "label", "steps"];

fn parse_status(val: &str) -> Result<FlowStepStatus, String> {
    match val {
        "idle" => Ok(FlowStepStatus::Idle),
        "running" => Ok(FlowStepStatus::Running),
        "done" => Ok(FlowStepStatus::Done),
        "failed" => Ok(FlowStepStatus::Failed),
        "skipped" => Ok(FlowStepStatus::Skipped),
        other => Err(format!("unknown status {other:?}")),
    }
}

fn parse_path(p: &Props) -> Result<FlowPath, String> {
    if let Some(unknown) = p.keys().find(|k| !PATH_PROPS.contains(k)) {
        return Err(format!("unknown path prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("path.id must be a string")?;
    let label = p.str("label").ok_or("path.label must be a string")?;
    let steps = p
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();
    Ok(FlowPath::new(id.to_owned(), label.to_owned()).steps(steps))
}

fn parse_step(p: &Props) -> Result<FlowStep, String> {
    if let Some(unknown) = p.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown step prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("step.id must be a string")?;
    let kind = match p.str("kind").unwrap_or("action") {
        "trigger" => FlowStepKind::Trigger,
        "action" => FlowStepKind::Action,
        "agent" => FlowStepKind::Agent,
        "branch" => FlowStepKind::Branch,
        "wait" => FlowStepKind::Wait,
        other => return Err(format!("unknown step.kind {other:?}")),
    };
    let title = p.str("title").ok_or("step.title must be a string")?;
    let mut step = FlowStep::new(id.to_owned(), kind, title.to_owned());
    if let Some(detail) = p.str("detail") {
        step = step.detail(detail.to_owned());
    }
    if let Some(note) = p.str("note") {
        step = step.note(note.to_owned());
    }
    if let Some(icon_name) = p.str("icon") {
        let icon = FlowIcon::from_name(icon_name)
            .ok_or_else(|| format!("unknown step.icon {icon_name:?}"))?;
        step = step.icon(icon);
    }
    if let Some(paths) = p.objects("paths") {
        let parsed = paths
            .iter()
            .map(parse_path)
            .collect::<Result<Vec<_>, _>>()?;
        step = step.paths(parsed);
    }
    Ok(step)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown flow-builder prop {unknown:?}"));
    }

    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut status_map: HashMap<SharedString, FlowStepStatus> = HashMap::new();
    if let Some(status_obj) = props.object("status") {
        for key in status_obj.keys() {
            let val = status_obj
                .str(key)
                .ok_or_else(|| format!("status[{key:?}] must be a string"))?;
            status_map.insert(key.to_owned().into(), parse_status(val)?);
        }
    }

    let mut el = FlowBuilder::new(format!("story-flb-{id}"))
        .default_steps(steps)
        .status(status_map)
        .pin(FlowBuilderPin { freeze: pin.freeze });

    if let Some(name) = props.str("name") {
        el = el.name(name.to_owned());
    }
    if let Some(sel) = props.str("default_selected") {
        el = el.default_selected(sel.to_owned());
    }
    if let Some(h) = props.f32("height") {
        el = el.height(px(h));
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if props.bool("can_run") {
        el = el.on_run(|_, _| {});
    }
    if props.bool("can_stop") {
        el = el.on_stop(|_, _| {});
    }

    Ok(el.into_any_element())
}

struct FlowBuilderDemoView {
    status: HashMap<SharedString, FlowStepStatus>,
    log: String,
}

impl Render for FlowBuilderDemoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_run = cx.entity().clone();
        let this_stop = cx.entity().clone();
        let this_change = cx.entity().clone();

        let initial_steps = vec![
            FlowStep::new("s1", FlowStepKind::Trigger, "Webhook")
                .detail("POST /leads")
                .icon(FlowIcon::Webhook),
            FlowStep::new("s2", FlowStepKind::Agent, "Qualify lead")
                .detail("Sales agent")
                .note("Scores intent and ICP fit"),
            FlowStep::new("s3", FlowStepKind::Branch, "If / else")
                .detail("score >= 80")
                .icon(FlowIcon::Branch)
                .paths([
                    FlowPath::new("p-yes", "Yes").steps([FlowStep::new(
                        "s4",
                        FlowStepKind::Action,
                        "Post message",
                    )
                    .detail("#sales-hot")
                    .icon(FlowIcon::Slack)]),
                    FlowPath::new("p-no", "No").steps([FlowStep::new(
                        "s5",
                        FlowStepKind::Wait,
                        "Wait",
                    )
                    .detail("2 days")
                    .icon(FlowIcon::Wait)]),
                ]),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                FlowBuilder::new("flow-builder-demo")
                    .name("Inbound lead triage")
                    .default_steps(initial_steps)
                    .status(self.status.clone())
                    .w(px(660.))
                    .height(px(480.))
                    .on_steps_change(move |steps, _, cx| {
                        let count = count_steps(steps);
                        this_change.update(cx, |v, cx| {
                            v.log = format!("Workflow updated ({count} steps)");
                            cx.notify();
                        });
                    })
                    .on_run(move |_, cx| {
                        this_run.update(cx, |v, cx| {
                            v.status.clear();
                            v.status.insert("s1".into(), FlowStepStatus::Done);
                            v.status.insert("s2".into(), FlowStepStatus::Done);
                            v.status.insert("s3".into(), FlowStepStatus::Done);
                            v.status.insert("s4".into(), FlowStepStatus::Running);
                            v.status.insert("p-no".into(), FlowStepStatus::Skipped);
                            v.status.insert("s5".into(), FlowStepStatus::Skipped);
                            v.log = "Test run started".into();
                            cx.notify();
                        });
                    })
                    .on_stop(move |_, cx| {
                        this_stop.update(cx, |v, cx| {
                            v.status.clear();
                            v.log = "Test run stopped".into();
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
    cx.new(|_| FlowBuilderDemoView {
        status: HashMap::new(),
        log: "Click any step to select/remove, click + to insert a step, or Run test.".into(),
    })
    .into()
}

pub const DEMO: Option<DemoFn> = Some(demo);

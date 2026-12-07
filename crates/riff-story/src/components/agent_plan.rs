//! Agent Plan: story cells + interactive draft/run/retry demo.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, px,
};
use riff_ui::agent_plan::{AgentPlan, AgentPlanPin, AgentPlanStatus, PlanStep, PlanStepStatus};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "status",
    "title",
    "estimate",
    "steps",
    "cancelable",
    "runnable",
    "retryable",
];

const STEP_PROPS: &[&str] = &[
    "id", "title", "detail", "tool", "status", "duration", "error",
];

fn parse_plan_status(raw: &str) -> Result<AgentPlanStatus, String> {
    match raw {
        "draft" => Ok(AgentPlanStatus::Draft),
        "running" => Ok(AgentPlanStatus::Running),
        "done" => Ok(AgentPlanStatus::Done),
        other => Err(format!("unknown agent-plan status {other:?}")),
    }
}

fn parse_step_status(raw: &str) -> Result<PlanStepStatus, String> {
    match raw {
        "pending" => Ok(PlanStepStatus::Pending),
        "active" => Ok(PlanStepStatus::Active),
        "done" => Ok(PlanStepStatus::Done),
        "failed" => Ok(PlanStepStatus::Failed),
        "skipped" => Ok(PlanStepStatus::Skipped),
        other => Err(format!("unknown plan step status {other:?}")),
    }
}

fn parse_step(p: &Props) -> Result<PlanStep, String> {
    if let Some(unknown) = p.keys().find(|k| !STEP_PROPS.contains(k)) {
        return Err(format!("unknown step prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("step missing id")?;
    let title = p.str("title").ok_or("step missing title")?;
    let mut step = PlanStep::new(id.to_owned(), title.to_owned());
    if let Some(detail) = p.str("detail") {
        step = step.detail(detail.to_owned());
    }
    if let Some(tool) = p.str("tool") {
        step = step.tool(tool.to_owned());
    }
    if let Some(st) = p.str("status") {
        step = step.status(parse_step_status(st)?);
    }
    if let Some(ms) = p.i64("duration") {
        if ms < 0 {
            return Err(format!("step duration must be non-negative, got {ms}"));
        }
        step = step.duration_ms(ms as u64);
    }
    if let Some(err) = p.str("error") {
        step = step.error(err.to_owned());
    }
    Ok(step)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown agent-plan prop {unknown:?}"));
    }
    let status = match props.str("status") {
        Some(raw) => parse_plan_status(raw)?,
        None => AgentPlanStatus::Draft,
    };
    let steps = props
        .objects("steps")
        .map(|arr| arr.iter().map(parse_step).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut el = AgentPlan::new(format!("story-ap-{id}"))
        .steps(steps)
        .status(status)
        .pin(AgentPlanPin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(w) = props.f32("width") {
        el = el.width(px(w));
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(estimate) = props.str("estimate") {
        el = el.estimate(estimate.to_owned());
    }
    if props.bool_or("runnable", true) {
        el = el.on_run(|_, _, _| {});
    }
    if props.bool("cancelable") {
        el = el.on_cancel(|_, _| {});
    }
    if props.bool("retryable") {
        el = el.on_retry(|_, _, _| {});
    }

    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

fn default_demo_steps() -> Vec<PlanStep> {
    vec![
        PlanStep::new("s1", "Pull expiring enterprise contracts")
            .detail("Renewals within 45 days")
            .tool("crm.query"),
        PlanStep::new("s2", "Check open support tickets")
            .detail("Flag accounts with unresolved P1 issues")
            .tool("zendesk.list"),
        PlanStep::new("s3", "Draft personalized renewal notes").tool("mail.draft"),
        PlanStep::new("s4", "Post summary to #renewals").tool("slack.post"),
    ]
}

struct AgentPlanDemo {
    steps: Vec<PlanStep>,
    status: AgentPlanStatus,
    fail_second: bool,
    log: String,
    _run_task: Option<Task<()>>,
}

impl AgentPlanDemo {
    fn start_run(&mut self, from_index: usize, cx: &mut Context<Self>) {
        self.status = AgentPlanStatus::Running;
        for (i, step) in self.steps.iter_mut().enumerate() {
            if i < from_index {
                if step.status != PlanStepStatus::Done {
                    step.status = PlanStepStatus::Done;
                    step.duration_ms = Some(step.duration_ms.unwrap_or(1200));
                }
            } else {
                step.status = PlanStepStatus::Pending;
                step.duration_ms = None;
                step.error = None;
            }
        }
        let fail_second = self.fail_second;
        let total = self.steps.len();
        self.log = format!("Running plan from step {}...", from_index + 1);
        cx.notify();

        self._run_task = Some(cx.spawn(async move |weak, cx| {
            for idx in from_index..total {
                let alive = weak
                    .update(cx, |this, cx| {
                        if let Some(s) = this.steps.get_mut(idx) {
                            s.status = PlanStepStatus::Active;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(900))
                    .await;
                let failed = fail_second && idx == 1 && from_index == 0;
                let keep = weak
                    .update(cx, |this, cx| {
                        if failed {
                            if let Some(s) = this.steps.get_mut(idx) {
                                s.status = PlanStepStatus::Failed;
                                s.error = Some("Rate limit exceeded (429) on /v1/tickets".into());
                            }
                            this.log =
                                format!("Stopped at step {} — click Retry from here", idx + 1);
                            cx.notify();
                            return false;
                        }
                        if let Some(s) = this.steps.get_mut(idx) {
                            s.status = PlanStepStatus::Done;
                            s.duration_ms = Some(1400 + (idx as u64) * 700);
                        }
                        if idx + 1 == total {
                            this.status = AgentPlanStatus::Done;
                            this.log = "Plan completed".into();
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    return;
                }
            }
        }));
    }
}

impl Render for AgentPlanDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let e_change = cx.entity().downgrade();
        let e_run = cx.entity().downgrade();
        let e_cancel = cx.entity().downgrade();
        let e_retry = cx.entity().downgrade();
        let e_reset = cx.entity().downgrade();
        let e_fail = cx.entity().downgrade();
        let fail_second = self.fail_second;

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("ap-demo-reset")
                            .role(Role::Button)
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .bg(theme.subtle)
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_click(move |_, _, cx| {
                                let _ = e_reset.update(cx, |this, cx| {
                                    this._run_task = None;
                                    this.steps = default_demo_steps();
                                    this.status = AgentPlanStatus::Draft;
                                    this.log = "Reset to draft".into();
                                    cx.notify();
                                });
                            })
                            .child("Reset draft"),
                    )
                    .child(
                        div()
                            .id("ap-demo-fail-toggle")
                            .role(Role::Button)
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .bg(theme.subtle)
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_click(move |_, _, cx| {
                                let _ = e_fail.update(cx, |this, cx| {
                                    this.fail_second = !this.fail_second;
                                    cx.notify();
                                });
                            })
                            .child(if fail_second {
                                "Simulate step 2 failure: ON"
                            } else {
                                "Simulate step 2 failure: OFF"
                            }),
                    ),
            )
            .child(
                AgentPlan::new("ap-demo")
                    .steps(self.steps.clone())
                    .status(self.status)
                    .title("Prepare Q3 renewal outreach")
                    .estimate("~2 min")
                    .on_change(move |next, _, cx| {
                        let next_vec = next.to_vec();
                        let _ = e_change.update(cx, |this, cx| {
                            this.steps = next_vec;
                            this.log = format!("Plan updated ({} steps)", this.steps.len());
                            cx.notify();
                        });
                    })
                    .on_run(move |_, _, cx| {
                        let _ = e_run.update(cx, |this, cx| {
                            this.start_run(0, cx);
                        });
                    })
                    .on_cancel(move |_, cx| {
                        let _ = e_cancel.update(cx, |this, cx| {
                            this._run_task = None;
                            this.status = AgentPlanStatus::Draft;
                            this.log = "Plan canceled".into();
                            cx.notify();
                        });
                    })
                    .on_retry(move |step_id, _, cx| {
                        let target = step_id.to_owned();
                        let _ = e_retry.update(cx, |this, cx| {
                            let idx = this
                                .steps
                                .iter()
                                .position(|s| s.id.as_ref() == target)
                                .unwrap_or(0);
                            this.start_run(idx, cx);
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
    cx.new(|_| AgentPlanDemo {
        steps: default_demo_steps(),
        status: AgentPlanStatus::Draft,
        fail_second: true,
        log: "Drag handles or Alt+Up/Down to reorder, double-click to rename, add/remove steps, or click Run plan".into(),
        _run_task: None,
    })
    .into()
}

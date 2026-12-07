//! Fan-out Grid: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::fan_out_grid::{FanOutGrid, FanOutGridPin, FanoutStatus, FanoutTask};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const ROOT_PROPS: &[&str] = &["tasks", "job", "workers", "now", "title", "retry", "width"];
const TASK_PROPS: &[&str] = &[
    "id", "label", "status", "worker", "start", "end", "cost", "attempts", "result", "error",
];

fn parse_task(raw: &Props) -> Result<FanoutTask, String> {
    if let Some(unknown) = raw.keys().find(|k| !TASK_PROPS.contains(k)) {
        return Err(format!("unknown fanout task prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("fanout task missing id")?;
    let label = raw.str("label").ok_or("fanout task missing label")?;
    let status = match raw.str("status").unwrap_or("queued") {
        "queued" => FanoutStatus::Queued,
        "running" => FanoutStatus::Running,
        "retrying" => FanoutStatus::Retrying,
        "done" => FanoutStatus::Done,
        "failed" => FanoutStatus::Failed,
        other => return Err(format!("unknown fanout task status: {other}")),
    };
    let mut task = FanoutTask::new(id.to_owned(), label.to_owned(), status);
    if let Some(worker) = raw.str("worker") {
        task = task.worker(worker.to_owned());
    }
    if let Some(start) = raw.f32("start") {
        task = task.start(f64::from(start));
    }
    if let Some(end) = raw.f32("end") {
        task = task.end(f64::from(end));
    }
    if let Some(cost) = raw.f32("cost") {
        task = task.cost(f64::from(cost));
    }
    if let Some(attempts) = raw.i64("attempts") {
        task = task.attempts(attempts.max(0) as u32);
    }
    if let Some(result) = raw.str("result") {
        task = task.result(result.to_owned());
    }
    if let Some(error) = raw.str("error") {
        task = task.error(error.to_owned());
    }
    Ok(task)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown fan-out-grid prop: {unknown}"));
    }
    let raw_tasks = props
        .objects("tasks")
        .ok_or("fan-out-grid missing tasks array")?;
    let mut tasks = Vec::with_capacity(raw_tasks.len());
    for item in &raw_tasks {
        tasks.push(parse_task(item)?);
    }
    let width = props.f32("width").unwrap_or(640.0);
    let mut el = FanOutGrid::new(format!("story-{id}"), tasks)
        .width(px(width))
        .pin(FanOutGridPin {
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
            ..Default::default()
        });
    if let Some(job) = props.str("job") {
        el = el.job(job.to_owned());
    }
    if let Some(workers) = props.i64("workers") {
        el = el.workers(workers.max(0) as usize);
    }
    if let Some(now) = props.f32("now") {
        el = el.now(f64::from(now));
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if props.bool("retry") {
        el = el.on_retry(|_, _, _| {});
    }
    Ok(div().w(px(width)).child(el).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct FanOutDemo {
    tasks: Vec<FanoutTask>,
    note: String,
}

fn demo_tasks() -> Vec<FanoutTask> {
    let domains = [
        "acme.io",
        "linear.app",
        "vercel.com",
        "stripe.com",
        "raycast.com",
        "figma.com",
        "notion.so",
        "retool.com",
        "supabase.com",
        "posthog.com",
        "clerk.com",
        "resend.com",
        "fly.io",
        "railway.app",
        "neon.tech",
        "modal.com",
    ];
    let mut out = Vec::with_capacity(96);
    for i in 0..96usize {
        let domain = domains[i % domains.len()];
        let label = if i < domains.len() {
            domain.to_owned()
        } else {
            format!("team-{}.{domain}", i + 1)
        };
        let worker = format!("w-{:02}", (i % 8) + 1);
        let task = if i < 58 {
            if i == 11 || i == 27 || i == 43 {
                FanoutTask::new(format!("d-{i}"), label, FanoutStatus::Failed)
                    .worker(worker)
                    .start((i as f64) * 320.0)
                    .end((i as f64) * 320.0 + 4800.0)
                    .cost(0.008)
                    .attempts(3)
                    .error("HTTP 429 rate limited")
            } else {
                FanoutTask::new(format!("d-{i}"), label, FanoutStatus::Done)
                    .worker(worker)
                    .start((i as f64) * 320.0)
                    .end((i as f64) * 320.0 + 3800.0 + ((i % 5) as f64) * 350.0)
                    .cost(0.011 + ((i % 4) as f64) * 0.002)
                    .result("Enriched company profile")
            }
        } else if i < 62 {
            FanoutTask::new(format!("d-{i}"), label, FanoutStatus::Retrying)
                .worker(worker)
                .start(21_000.0)
                .cost(0.005)
                .attempts(2)
                .error("Backoff 1.5s after 503")
        } else if i < 70 {
            FanoutTask::new(format!("d-{i}"), label, FanoutStatus::Running)
                .worker(worker)
                .start(24_200.0)
                .cost(0.003)
        } else {
            FanoutTask::new(format!("d-{i}"), label, FanoutStatus::Queued)
        };
        out.push(task);
    }
    out
}

impl Render for FanOutDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_retry = cx.entity().clone();
        let this_sel = cx.entity().clone();

        div()
            .w(px(640.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                FanOutGrid::new("fog-demo", self.tasks.clone())
                    .job("Enrich Q4 leads")
                    .workers(8)
                    .now(28_400.0)
                    .width(px(640.))
                    .on_retry(move |ids, _, cx| {
                        let count = ids.len();
                        let id_list = ids.to_vec();
                        this_retry.update(cx, |d, cx| {
                            for t in &mut d.tasks {
                                if id_list.contains(&t.id) {
                                    t.status = FanoutStatus::Running;
                                    t.error = None;
                                    t.end = None;
                                }
                            }
                            d.note = format!("Re-queued {count} failed tasks");
                            cx.notify();
                        });
                    })
                    .on_select(move |task, _, cx| {
                        let msg = match task {
                            Some(t) => format!("Pinned: {} ({})", t.label, t.status.pill_label()),
                            None => "Selection cleared".to_owned(),
                        };
                        this_sel.update(cx, |d, cx| {
                            d.note = msg;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(self.note.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| FanOutDemo {
        tasks: demo_tasks(),
        note: "Hover or click a cell to inspect, use arrow keys to navigate, or filter by status"
            .to_owned(),
    })
    .into()
}

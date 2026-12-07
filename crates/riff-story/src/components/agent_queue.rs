use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::agent_queue::{
    AgentQueue, JobKind, JobPriority, JobStatus, QueueJob, QueueWorker, RateLimitBand,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const ROOT_PROPS: &[&str] = &[
    "title",
    "name",
    "now",
    "windowMs",
    "backpressure",
    "paused",
    "rateLimitedUntil",
    "rateLimits",
    "openId",
    "canPause",
    "canScale",
    "width",
    "workers",
    "jobs",
];

const WORKER_PROPS: &[&str] = &["id", "name"];

const JOB_PROPS: &[&str] = &[
    "id",
    "name",
    "kind",
    "detail",
    "status",
    "priority",
    "enqueuedAt",
    "startedAt",
    "finishedAt",
    "estimateMs",
    "progress",
    "workerId",
    "attempt",
    "error",
];

const BAND_PROPS: &[&str] = &["start", "end"];

fn parse_worker(p: &Props) -> Result<QueueWorker, String> {
    if let Some(unknown) = p.keys().find(|k| !WORKER_PROPS.contains(k)) {
        return Err(format!("unknown queue worker prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("worker.id must be a string")?;
    let name = p.str("name").ok_or("worker.name must be a string")?;
    Ok(QueueWorker::new(id.to_owned(), name.to_owned()))
}

fn parse_band(p: &Props) -> Result<RateLimitBand, String> {
    if let Some(unknown) = p.keys().find(|k| !BAND_PROPS.contains(k)) {
        return Err(format!("unknown rateLimit prop {unknown:?}"));
    }
    let start = p.i64("start").ok_or("rateLimit.start must be an int")?;
    let end = p.i64("end").ok_or("rateLimit.end must be an int")?;
    Ok(RateLimitBand::new(start, end))
}

fn parse_job(p: &Props) -> Result<QueueJob, String> {
    if let Some(unknown) = p.keys().find(|k| !JOB_PROPS.contains(k)) {
        return Err(format!("unknown queue job prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("job.id must be a string")?;
    let name = p.str("name").ok_or("job.name must be a string")?;
    let kind = match p.str("kind").unwrap_or("agent") {
        "agent" => JobKind::Agent,
        "llm" => JobKind::Llm,
        "tool" => JobKind::Tool,
        "human" => JobKind::Human,
        other => return Err(format!("unknown job.kind {other:?}")),
    };
    let status = match p.str("status").ok_or("job.status must be a string")? {
        "queued" => JobStatus::Queued,
        "running" => JobStatus::Running,
        "done" => JobStatus::Done,
        "failed" => JobStatus::Failed,
        other => return Err(format!("unknown job.status {other:?}")),
    };
    let enqueued_at = p.i64("enqueuedAt").ok_or("job.enqueuedAt must be an int")?;

    let mut job = QueueJob::new(id.to_owned(), name.to_owned(), kind, status, enqueued_at);
    if let Some(detail) = p.str("detail") {
        job = job.detail(detail.to_owned());
    }
    if let Some(prio) = p.str("priority") {
        let parsed = match prio {
            "high" => JobPriority::High,
            "normal" => JobPriority::Normal,
            "low" => JobPriority::Low,
            other => return Err(format!("unknown job.priority {other:?}")),
        };
        job = job.priority(parsed);
    }
    if let Some(ts) = p.i64("startedAt") {
        job = job.started_at(ts);
    }
    if let Some(ts) = p.i64("finishedAt") {
        job = job.finished_at(ts);
    }
    if let Some(ms) = p.i64("estimateMs") {
        job = job.estimate_ms(ms);
    }
    if let Some(prog) = p.f32("progress") {
        job = job.progress(prog);
    }
    if let Some(wid) = p.str("workerId") {
        job = job.worker_id(wid.to_owned());
    }
    if let Some(att) = p.i64("attempt") {
        job = job.attempt(att.max(1) as u32);
    }
    if let Some(err) = p.str("error") {
        job = job.error(err.to_owned());
    }
    Ok(job)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown agent-queue prop {unknown:?}"));
    }

    let workers = props
        .objects("workers")
        .map(|arr| arr.iter().map(parse_worker).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();
    let jobs = props
        .objects("jobs")
        .map(|arr| arr.iter().map(parse_job).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let width = props.f32("width").unwrap_or(780.0);
    let mut el = AgentQueue::new(format!("story-agq-{id}"), workers, jobs).w(px(width));

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(name) = props.str("name") {
        el = el.name(name.to_owned());
    }
    if let Some(now) = props.i64("now") {
        el = el.now(now);
    }
    if let Some(win) = props.i64("windowMs") {
        el = el.window_ms(win);
    }
    if let Some(bp) = props.i64("backpressure") {
        el = el.backpressure(bp.max(1) as usize);
    }
    if props.bool("paused") {
        el = el.paused(true);
    }
    if let Some(until) = props.i64("rateLimitedUntil") {
        el = el.rate_limited_until(until);
    }
    if let Some(bands) = props.objects("rateLimits") {
        let parsed = bands
            .iter()
            .map(parse_band)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.rate_limits(parsed);
    }
    if let Some(open_id) = props.str("openId") {
        el = el.default_open_id(open_id.to_owned());
    }
    if props.bool("canPause") {
        el = el.show_pause_control(true);
    }
    if props.bool("canScale") {
        el = el.show_worker_stepper(true);
    }

    Ok(div().w(px(width)).child(el).into_any_element())
}

struct QueueDemoView {
    paused: bool,
    worker_count: usize,
    log: String,
}

fn demo_jobs(now: i64) -> Vec<QueueJob> {
    vec![
        QueueJob::new(
            "r1",
            "Summarize enterprise call",
            JobKind::Llm,
            JobStatus::Running,
            now - 55_000,
        )
        .detail("claude-sonnet-4")
        .priority(JobPriority::High)
        .started_at(now - 18_000)
        .estimate_ms(28_000)
        .progress(0.68)
        .worker_id("w1"),
        QueueJob::new(
            "r2",
            "Sync HubSpot accounts",
            JobKind::Tool,
            JobStatus::Running,
            now - 50_000,
        )
        .detail("hubspot.contacts.batch")
        .started_at(now - 11_000)
        .estimate_ms(24_000)
        .progress(0.44)
        .worker_id("w2")
        .attempt(2),
        QueueJob::new(
            "q1",
            "Verify EU VAT invoice",
            JobKind::Human,
            JobStatus::Queued,
            now - 42_000,
        )
        .detail("Billing review")
        .priority(JobPriority::High),
        QueueJob::new(
            "q2",
            "Enrich Northwind lead",
            JobKind::Agent,
            JobStatus::Queued,
            now - 36_000,
        )
        .detail("Research agent"),
        QueueJob::new(
            "q3",
            "Generate renewal quote",
            JobKind::Llm,
            JobStatus::Queued,
            now - 29_000,
        )
        .detail("gpt-5"),
        QueueJob::new(
            "q4",
            "Index changelog PRs",
            JobKind::Tool,
            JobStatus::Queued,
            now - 24_000,
        ),
        QueueJob::new(
            "q5",
            "Score inbound trial",
            JobKind::Agent,
            JobStatus::Queued,
            now - 20_000,
        ),
        QueueJob::new(
            "d1",
            "Parse PDF invoice",
            JobKind::Tool,
            JobStatus::Done,
            now - 240_000,
        )
        .started_at(now - 190_000)
        .finished_at(now - 55_000),
        QueueJob::new(
            "d2",
            "Classify support thread",
            JobKind::Llm,
            JobStatus::Done,
            now - 200_000,
        )
        .started_at(now - 155_000)
        .finished_at(now - 45_000),
        QueueJob::new(
            "d3",
            "Update CRM deal owner",
            JobKind::Agent,
            JobStatus::Done,
            now - 165_000,
        )
        .started_at(now - 110_000)
        .finished_at(now - 32_000),
        QueueJob::new(
            "f1",
            "Export Slack archive",
            JobKind::Tool,
            JobStatus::Failed,
            now - 190_000,
        )
        .started_at(now - 140_000)
        .finished_at(now - 100_000)
        .attempt(3)
        .error("Slack API returned HTTP 429 after 3 retries."),
    ]
}

impl Render for QueueDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let now = 1_760_000_000_000i64;
        let workers: Vec<QueueWorker> = (1..=self.worker_count)
            .map(|i| QueueWorker::new(format!("w{i}"), format!("Worker {i}")))
            .collect();

        let ent_pause = cx.entity().downgrade();
        let ent_workers = cx.entity().downgrade();
        let ent_front = cx.entity().downgrade();
        let ent_cancel = cx.entity().downgrade();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AgentQueue::new("agent-queue-demo", workers, demo_jobs(now))
                    .name("ingest-prod")
                    .now(now)
                    .backpressure(6)
                    .paused(self.paused)
                    .w(px(780.))
                    .on_pause_change(move |paused, _, cx| {
                        let _ = ent_pause.update(cx, |this, cx| {
                            this.paused = paused;
                            this.log = if paused {
                                "Paused queue dispatch".to_owned()
                            } else {
                                "Resumed queue dispatch".to_owned()
                            };
                            cx.notify();
                        });
                    })
                    .on_workers_change(move |count, _, cx| {
                        let _ = ent_workers.update(cx, |this, cx| {
                            this.worker_count = count;
                            this.log = format!("Scaled workers to {count}");
                            cx.notify();
                        });
                    })
                    .on_move_to_front(move |job, _, cx| {
                        let msg = format!("Moved '{}' to front of queue", job.name);
                        let _ = ent_front.update(cx, |this, cx| {
                            this.log = msg;
                            cx.notify();
                        });
                    })
                    .on_cancel(move |job, _, cx| {
                        let msg = format!("Cancelled '{}'", job.name);
                        let _ = ent_cancel.update(cx, |this, cx| {
                            this.log = msg;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| QueueDemoView {
        paused: false,
        worker_count: 3,
        log: "Click any queued or running job to inspect details, move to front, cancel, pause, or scale workers.".to_owned(),
    })
    .into()
}

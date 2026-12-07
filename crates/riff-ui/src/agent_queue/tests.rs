use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px,
};

use super::{
    AgentQueue, JobKind, JobPriority, JobStatus, QueueJob, QueueWorker, RateLimitBand,
    choose_nice_ymax, compute_depth_series, compute_p95_wait, compute_throughput_per_min,
    flow_geometry, format_wait_duration, format_window_ago, monotone_cubic_controls,
    sort_queued_indices,
};

const NOW: i64 = 1_760_000_000_000;

#[test]
fn formatters_and_kpi_math_match_spec() {
    assert_eq!(format_wait_duration(4_200), "4.2s");
    assert_eq!(format_wait_duration(18_000), "18s");
    assert_eq!(format_wait_duration(125_000), "2m 05s");
    assert_eq!(format_wait_duration(3_900_000), "1h 05m");

    assert_eq!(format_window_ago(300_000), "5m ago");
    assert_eq!(format_window_ago(45_000), "45s ago");
    assert_eq!(format_window_ago(3_600_000), "1h ago");

    let jobs = vec![
        QueueJob::new("d1", "Done 1", JobKind::Llm, JobStatus::Done, NOW - 40_000)
            .started_at(NOW - 35_000)
            .finished_at(NOW - 10_000),
        QueueJob::new(
            "d2",
            "Done old",
            JobKind::Tool,
            JobStatus::Done,
            NOW - 150_000,
        )
        .started_at(NOW - 140_000)
        .finished_at(NOW - 90_000),
        QueueJob::new(
            "q1",
            "Waiting",
            JobKind::Agent,
            JobStatus::Queued,
            NOW - 25_000,
        ),
    ];
    assert_eq!(compute_throughput_per_min(&jobs, NOW), 1);
    assert_eq!(compute_p95_wait(&jobs, NOW), Some(25_000));
}

#[test]
fn queued_jobs_sort_by_priority_enqueued_at_then_id() {
    let jobs = vec![
        QueueJob::new(
            "b",
            "Normal B",
            JobKind::Agent,
            JobStatus::Queued,
            NOW - 10_000,
        ),
        QueueJob::new(
            "a",
            "Normal A",
            JobKind::Agent,
            JobStatus::Queued,
            NOW - 10_000,
        ),
        QueueJob::new(
            "lo",
            "Low old",
            JobKind::Tool,
            JobStatus::Queued,
            NOW - 60_000,
        )
        .priority(JobPriority::Low),
        QueueJob::new(
            "hi",
            "High new",
            JobKind::Llm,
            JobStatus::Queued,
            NOW - 1_000,
        )
        .priority(JobPriority::High),
    ];
    let order = sort_queued_indices(&jobs, &[], &HashSet::new());
    assert_eq!(order, vec![3, 1, 0, 2]);
}

#[test]
fn depth_sweep_line_nice_ymax_and_geometry_match_spec() {
    let jobs = vec![
        QueueJob::new("j1", "J1", JobKind::Llm, JobStatus::Done, NOW - 200_000)
            .started_at(NOW - 100_000)
            .finished_at(NOW - 80_000),
        QueueJob::new("j2", "J2", JobKind::Tool, JobStatus::Running, NOW - 150_000)
            .started_at(NOW - 50_000),
        QueueJob::new("j3", "J3", JobKind::Agent, JobStatus::Queued, NOW - 120_000),
    ];
    let series = compute_depth_series(&jobs, NOW, 300_000);
    assert_eq!(series.len(), 97);
    assert_eq!(*series.first().unwrap(), 0);
    assert_eq!(*series.last().unwrap(), 1);
    assert_eq!(*series.iter().max().unwrap(), 3);

    assert_eq!(choose_nice_ymax(2, 2), 4);
    assert_eq!(choose_nice_ymax(6, 6), 8);
    assert_eq!(choose_nice_ymax(10, 8), 12);

    let controls = monotone_cubic_controls(&[(0.0, 100.0), (50.0, 50.0), (100.0, 50.0)]);
    assert_eq!(controls.len(), 2);

    let wide = flow_geometry(772.0, 3);
    assert!(wide.wide);
    assert_eq!(wide.q_x, 16.0);
    assert_eq!(wide.q_w, 201.0);
    assert_eq!(wide.b_w, 92.0);
    assert_eq!(wide.b_x, 772.0 - 16.0 - 92.0);

    let narrow = flow_geometry(472.0, 3);
    assert!(!narrow.wide);
    assert_eq!(narrow.rail_x, 40.0);
}

fn sample_workers() -> Vec<QueueWorker> {
    vec![
        QueueWorker::new("w1", "Worker 1"),
        QueueWorker::new("w2", "Worker 2"),
    ]
}

fn sample_jobs() -> Vec<QueueJob> {
    vec![
        QueueJob::new(
            "r1",
            "Classify inbound tickets",
            JobKind::Llm,
            JobStatus::Running,
            NOW - 32_000,
        )
        .started_at(NOW - 14_000)
        .estimate_ms(25_000)
        .worker_id("w1")
        .detail("claude-sonnet-4"),
        QueueJob::new(
            "q1",
            "Enrich Acme account",
            JobKind::Agent,
            JobStatus::Queued,
            NOW - 24_000,
        )
        .priority(JobPriority::High),
        QueueJob::new(
            "q2",
            "Sync Stripe invoices",
            JobKind::Tool,
            JobStatus::Queued,
            NOW - 12_000,
        )
        .detail("stripe.invoices.list"),
        QueueJob::new(
            "d1",
            "Draft summary",
            JobKind::Llm,
            JobStatus::Done,
            NOW - 80_000,
        )
        .started_at(NOW - 65_000)
        .finished_at(NOW - 20_000),
    ]
}

struct InteractiveHost {
    events: Rc<RefCell<Vec<String>>>,
}

impl Render for InteractiveHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let ev_p = self.events.clone();
        let ev_w = self.events.clone();
        let ev_f = self.events.clone();
        let ev_c = self.events.clone();

        div().p(px(16.)).child(
            AgentQueue::new("agq-test", sample_workers(), sample_jobs())
                .name("ingest-prod")
                .now(NOW)
                .backpressure(4)
                .rate_limits([RateLimitBand::new(NOW - 120_000, NOW - 90_000)])
                .w(px(780.))
                .on_pause_change(move |paused, _, _| {
                    ev_p.borrow_mut().push(format!("paused:{paused}"));
                })
                .on_workers_change(move |n, _, _| {
                    ev_w.borrow_mut().push(format!("workers:{n}"));
                })
                .on_move_to_front(move |job, _, _| {
                    ev_f.borrow_mut().push(format!("front:{}", job.id));
                })
                .on_cancel(move |job, _, _| {
                    ev_c.borrow_mut().push(format!("cancel:{}", job.id));
                }),
        )
    }
}

#[gpui_kit::test]
fn pause_stepper_and_job_popover_actions_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_view, vcx) = cx.add_window_view(|_, _| InteractiveHost {
        events: events.clone(),
    });
    vcx.refresh().expect("initial draw");

    // Toggle Pause -> Resume
    let pause_b = vcx.update(|w, _| w.find_by_label("Pause").bounds());
    vcx.simulate_click(pause_b.center(), Modifiers::none());
    vcx.refresh().expect("after pause");

    let resume_b = vcx.update(|w, _| w.find_by_label("Resume").bounds());
    vcx.simulate_click(resume_b.center(), Modifiers::none());
    vcx.refresh().expect("after resume");

    // Stepper + worker
    let inc_b = vcx.update(|w, _| w.find_by_label("Add worker").bounds());
    vcx.simulate_click(inc_b.center(), Modifiers::none());
    vcx.refresh().expect("after add worker");

    // Click second queued job (`q2`), move to front, then cancel
    let q2_b = vcx.update(|w, _| w.find_by_label("Sync Stripe invoices").bounds());
    vcx.simulate_click(q2_b.center(), Modifiers::none());
    vcx.refresh().expect("after open popover");

    let front_b = vcx.update(|w, _| w.find_by_label("Move to front").bounds());
    vcx.simulate_click(front_b.center(), Modifiers::none());
    vcx.refresh().expect("after move to front");

    let cancel_b = vcx.update(|w, _| w.find_by_label("Cancel job").bounds());
    vcx.simulate_click(cancel_b.center(), Modifiers::none());
    vcx.refresh().expect("after cancel");

    assert_eq!(
        events.borrow().as_slice(),
        &[
            "paused:true".to_owned(),
            "paused:false".to_owned(),
            "workers:3".to_owned(),
            "front:q2".to_owned(),
            "cancel:q2".to_owned(),
        ]
    );
}

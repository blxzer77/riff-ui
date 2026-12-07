use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{
    AgentAsk, AgentIdentity, AgentMonitor, AgentMonitorPin, AgentMonitorState, AgentOutcome,
    AgentRunStep, AgentStepKind, AgentStepState, compute_elapsed, format_clock, format_coarse,
    format_cost, format_step_time,
};

const BASE_TS: u64 = 1_700_000_000_000;

#[test]
fn formatters_match_upstream_spec() {
    assert_eq!(format_clock(0), "0:00");
    assert_eq!(format_clock(5_000), "0:05");
    assert_eq!(format_clock(84_000), "1:24");
    assert_eq!(format_clock(3_665_000), "1:01:05");

    assert_eq!(format_coarse(0), "0s");
    assert_eq!(format_coarse(42_000), "42s");
    assert_eq!(format_coarse(125_000), "2m 05s");

    assert_eq!(format_step_time(850), "0.9s");
    assert_eq!(format_step_time(4_200), "4.2s");
    assert_eq!(format_step_time(12_400), "12s");
    assert_eq!(format_step_time(68_000), "1m 08s");

    assert_eq!(format_cost(0.0), "$0.000");
    assert_eq!(format_cost(0.0004), "<$0.001");
    assert_eq!(format_cost(0.042), "$0.042");
    assert_eq!(format_cost(1.25), "$1.25");
}

#[test]
fn elapsed_subtracts_paused_duration() {
    assert_eq!(
        compute_elapsed(
            Some(BASE_TS),
            Some(BASE_TS + 90_000),
            BASE_TS + 120_000,
            15_000
        ),
        75_000
    );
    assert_eq!(compute_elapsed(None, None, BASE_TS, 0), 0);
}

#[test]
fn state_and_kind_labels_match_upstream() {
    assert_eq!(AgentMonitorState::Idle.label(), "Idle");
    assert_eq!(AgentMonitorState::Running.label(), "Running");
    assert_eq!(AgentMonitorState::Waiting.label(), "Needs you");
    assert_eq!(AgentMonitorState::Paused.label(), "Paused");
    assert_eq!(AgentMonitorState::Finished.label(), "Finished");
    assert_eq!(AgentMonitorState::Failed.label(), "Failed");
    assert_eq!(AgentMonitorState::Cancelled.label(), "Cancelled");

    assert_eq!(AgentStepKind::Read.label(), "Read");
    assert_eq!(AgentStepKind::Search.label(), "Search");
    assert_eq!(AgentStepKind::Edit.label(), "Edit");
    assert_eq!(AgentStepKind::Run.label(), "Terminal");
    assert_eq!(AgentStepKind::Think.label(), "Thinking");
    assert_eq!(AgentStepKind::Web.label(), "Web");
}

struct Host {
    state: AgentMonitorState,
    paused: Rc<RefCell<usize>>,
    resumed: Rc<RefCell<usize>>,
    cancelled: Rc<RefCell<usize>>,
    allowed: Rc<RefCell<usize>>,
    declined: Rc<RefCell<usize>>,
    retried: Rc<RefCell<usize>>,
    logged: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let paused = self.paused.clone();
        let resumed = self.resumed.clone();
        let cancelled = self.cancelled.clone();
        let allowed = self.allowed.clone();
        let declined = self.declined.clone();
        let retried = self.retried.clone();
        let logged = self.logged.clone();

        let steps = vec![
            AgentRunStep::new("s1", "Read checkout client", AgentStepState::Done)
                .kind(AgentStepKind::Read)
                .tool("Read")
                .since(BASE_TS)
                .took(4_200)
                .detail("Inspected retry loop and timeout constants")
                .output("src/api/checkout.ts (142 lines)"),
            AgentRunStep::new("s2", "Search retry usages", AgentStepState::Done)
                .kind(AgentStepKind::Search)
                .tool("Search")
                .since(BASE_TS + 4_200)
                .took(12_800),
            AgentRunStep::new("s3", "Patch backoff handler", AgentStepState::Running)
                .kind(AgentStepKind::Edit)
                .tool("Editor")
                .since(BASE_TS + 17_000),
            AgentRunStep::new("s4", "Run integration suite", AgentStepState::Queued)
                .kind(AgentStepKind::Run),
        ];

        let el = AgentMonitor::new("agm-test", steps)
            .state(self.state)
            .agent(AgentIdentity::new("Coder").role("Repo agent"))
            .since(BASE_TS)
            .until(BASE_TS + 48_000)
            .cost(0.042)
            .ask(AgentAsk::new("Run migration").command("pnpm db:migrate"))
            .outcome(AgentOutcome::new().added(42).removed(11).files(3))
            .error("Test suite exited with code 1")
            .pin(AgentMonitorPin {
                freeze: Some(Duration::ZERO),
                now_ms: Some(BASE_TS + 48_000),
                ..Default::default()
            })
            .on_pause(move |_, _| *paused.borrow_mut() += 1)
            .on_resume(move |_, _| *resumed.borrow_mut() += 1)
            .on_cancel(move |_, _| *cancelled.borrow_mut() += 1)
            .on_allow(move |_, _| *allowed.borrow_mut() += 1)
            .on_decline(move |_, _| *declined.borrow_mut() += 1)
            .on_retry(move |_, _| *retried.borrow_mut() += 1)
            .on_open_log(move |_, _| *logged.borrow_mut() += 1);

        div().p(px(16.)).child(el)
    }
}

#[gpui_kit::test]
fn collapse_expand_and_step_info_card_toggle(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        state: AgentMonitorState::Running,
        paused: Rc::new(RefCell::new(0)),
        resumed: Rc::new(RefCell::new(0)),
        cancelled: Rc::new(RefCell::new(0)),
        allowed: Rc::new(RefCell::new(0)),
        declined: Rc::new(RefCell::new(0)),
        retried: Rc::new(RefCell::new(0)),
        logged: Rc::new(RefCell::new(0)),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Click finished step row -> opens floating step info card
    let step_b = vcx.update(|w, _| w.find_by_label("Read checkout client").bounds());
    vcx.simulate_click(step_b.center(), Modifiers::none());
    vcx.refresh().expect("info card open");

    let close_b = vcx.update(|w, _| w.find_by_label("Close step info").bounds());
    vcx.simulate_click(close_b.center(), Modifiers::none());
    vcx.refresh().expect("info card closed");

    // Collapse monitor -> folded bar appears
    let fold_b = vcx.update(|w, _| w.find_by_label("Collapse monitor").bounds());
    vcx.simulate_click(fold_b.center(), Modifiers::none());
    vcx.refresh().expect("folded");

    let expand_b = vcx.update(|w, _| w.find_by_label("Expand Coder monitor").bounds());
    vcx.simulate_click(expand_b.center(), Modifiers::none());
    vcx.refresh().expect("expanded again");

    // Collapse button is back
    let _ = vcx.update(|w, _| w.find_by_label("Collapse monitor").bounds());
}

#[gpui_kit::test]
fn action_callbacks_fire_across_states(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let paused = Rc::new(RefCell::new(0usize));
    let resumed = Rc::new(RefCell::new(0usize));
    let cancelled = Rc::new(RefCell::new(0usize));
    let allowed = Rc::new(RefCell::new(0usize));
    let declined = Rc::new(RefCell::new(0usize));
    let retried = Rc::new(RefCell::new(0usize));
    let logged = Rc::new(RefCell::new(0usize));

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        state: AgentMonitorState::Running,
        paused: paused.clone(),
        resumed: resumed.clone(),
        cancelled: cancelled.clone(),
        allowed: allowed.clone(),
        declined: declined.clone(),
        retried: retried.clone(),
        logged: logged.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("running draw");

    // Running: Pause, Cancel, Open log
    let pause_b = vcx.update(|w, _| w.find_by_label("Pause").bounds());
    vcx.simulate_click(pause_b.center(), Modifiers::none());
    let cancel_b = vcx.update(|w, _| w.find_by_label("Cancel").bounds());
    vcx.simulate_click(cancel_b.center(), Modifiers::none());
    let log_b = vcx.update(|w, _| w.find_by_label("Open log").bounds());
    vcx.simulate_click(log_b.center(), Modifiers::none());
    vcx.refresh().expect("after running clicks");
    assert_eq!(*paused.borrow(), 1);
    assert_eq!(*cancelled.borrow(), 1);
    assert_eq!(*logged.borrow(), 1);

    // Paused: Resume
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.state = AgentMonitorState::Paused;
            cx.notify();
        });
    });
    vcx.refresh().expect("paused draw");
    let resume_b = vcx.update(|w, _| w.find_by_label("Resume").bounds());
    vcx.simulate_click(resume_b.center(), Modifiers::none());
    vcx.refresh().expect("after resume");
    assert_eq!(*resumed.borrow(), 1);

    // Waiting: Allow & Decline
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.state = AgentMonitorState::Waiting;
            cx.notify();
        });
    });
    vcx.refresh().expect("waiting draw");
    let allow_b = vcx.update(|w, _| w.find_by_label("Allow").bounds());
    vcx.simulate_click(allow_b.center(), Modifiers::none());
    let decline_b = vcx.update(|w, _| w.find_by_label("Decline").bounds());
    vcx.simulate_click(decline_b.center(), Modifiers::none());
    vcx.refresh().expect("after waiting clicks");
    assert_eq!(*allowed.borrow(), 1);
    assert_eq!(*declined.borrow(), 1);

    // Failed: Try again
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.state = AgentMonitorState::Failed;
            cx.notify();
        });
    });
    vcx.refresh().expect("failed draw");
    let retry_b = vcx.update(|w, _| w.find_by_label("Try again").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry");
    assert_eq!(*retried.borrow(), 1);
}

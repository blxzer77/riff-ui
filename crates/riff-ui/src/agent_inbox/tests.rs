use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{
    AgentInbox, AgentInboxPin, AgentInboxView, AgentTask, AgentTaskStatus, AgentTaskStep,
    format_clock, format_compact, format_lane_count,
};

#[test]
fn formatters_match_upstream_spec() {
    assert_eq!(format_clock(48_000), "48s");
    assert_eq!(format_clock(126_000), "2m 06s");
    assert_eq!(format_clock(3_900_000), "1h 05m");
    assert_eq!(format_clock(97_200_000), "1d 3h");

    assert_eq!(format_compact(42), "42");
    assert_eq!(format_compact(1_000), "1k");
    assert_eq!(format_compact(1_240), "1.2k");
    assert_eq!(format_compact(1_500_000), "1.5M");

    assert_eq!(format_lane_count(3), "3");
    assert_eq!(format_lane_count(999), "999");
    assert_eq!(format_lane_count(1_000), "999+");
}

fn sample_tasks() -> Vec<AgentTask> {
    vec![
        AgentTask::new(
            "t-wait",
            "Send Q3 invoice batch",
            "Billing agent",
            AgentTaskStatus::Waiting,
        )
        .description("Ready to dispatch 48 enterprise invoices after your sign-off.")
        .elapsed_ms(195_000)
        .sources(12)
        .tools(4)
        .steps([
            AgentTaskStep::new("Validated tax IDs").time("2m ago"),
            AgentTaskStep::new("Waiting for approval").time("now"),
        ]),
        AgentTask::new(
            "t-fail",
            "Sync CRM contacts",
            "RevOps agent",
            AgentTaskStatus::Failed,
        )
        .description("HubSpot API returned 429 rate limit.")
        .tools(2)
        .steps([AgentTaskStep::new("Hit rate limit after 3 retries").time("4m ago")]),
        AgentTask::new(
            "t-run",
            "Draft release notes",
            "Release agent",
            AgentTaskStatus::Running,
        )
        .elapsed_ms(68_000)
        .sources(9)
        .tools(3),
    ]
}

struct UncontrolledHost {
    views: Rc<RefCell<Vec<AgentInboxView>>>,
    new_clicks: Rc<RefCell<usize>>,
}

impl Render for UncontrolledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let views = self.views.clone();
        let new_clicks = self.new_clicks.clone();
        div().p(px(16.)).child(
            AgentInbox::new("ai-uncontrolled", sample_tasks())
                .w(px(900.))
                .action("New task", move |_, _| *new_clicks.borrow_mut() += 1)
                .on_view_change(move |v, _, _| views.borrow_mut().push(v))
                .pin(AgentInboxPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                }),
        )
    }
}

#[gpui_kit::test]
fn uncontrolled_fold_approve_retry_and_view_switch(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let views = Rc::new(RefCell::new(Vec::new()));
    let new_clicks = Rc::new(RefCell::new(0usize));

    let (_view, vcx) = cx.add_window_view(|_, _| UncontrolledHost {
        views: views.clone(),
        new_clicks: new_clicks.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Click New task button
    let new_b = vcx.update(|w, _| w.find_by_label("New task").bounds());
    vcx.simulate_click(new_b.center(), Modifiers::none());
    vcx.refresh().expect("after action");
    assert_eq!(*new_clicks.borrow(), 1);

    // Switch Board -> List -> Board
    let list_b = vcx.update(|w, _| w.find_by_label("List").bounds());
    vcx.simulate_click(list_b.center(), Modifiers::none());
    vcx.refresh().expect("after list");
    assert_eq!(views.borrow().as_slice(), &[AgentInboxView::List]);

    let board_b = vcx.update(|w, _| w.find_by_label("Board").bounds());
    vcx.simulate_click(board_b.center(), Modifiers::none());
    vcx.refresh().expect("after board");
    assert_eq!(
        views.borrow().as_slice(),
        &[AgentInboxView::List, AgentInboxView::Board]
    );

    // Unfold waiting card, click Approve -> moves to running
    let wait_b = vcx.update(|w, _| w.find_by_label("Send Q3 invoice batch").bounds());
    vcx.simulate_click(wait_b.center(), Modifiers::none());
    vcx.refresh().expect("after unfold wait");

    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");

    // Unfold failed card, click Retry -> moves to running
    let fail_b = vcx.update(|w, _| w.find_by_label("Sync CRM contacts").bounds());
    vcx.simulate_click(fail_b.center(), Modifiers::none());
    vcx.refresh().expect("after unfold fail");

    let retry_b = vcx.update(|w, _| w.find_by_label("Retry").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry");
}

struct ControlledHost {
    events: Rc<RefCell<Vec<(&'static str, String)>>>,
}

impl Render for ControlledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let ev_app = self.events.clone();
        let ev_rej = self.events.clone();
        let ev_open = self.events.clone();
        div().p(px(16.)).child(
            AgentInbox::new("ai-controlled", sample_tasks())
                .w(px(900.))
                .on_approve(move |t, _, _| ev_app.borrow_mut().push(("approve", t.id.to_string())))
                .on_reject(move |t, _, _| ev_rej.borrow_mut().push(("reject", t.id.to_string())))
                .on_open(move |t, _, _| ev_open.borrow_mut().push(("open", t.id.to_string())))
                .pin(AgentInboxPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                }),
        )
    }
}

#[gpui_kit::test]
fn controlled_approve_reject_and_open_callbacks_fire(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let events = Rc::new(RefCell::new(Vec::new()));
    let (_view, vcx) = cx.add_window_view(|_, _| ControlledHost {
        events: events.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    let wait_b = vcx.update(|w, _| w.find_by_label("Send Q3 invoice batch").bounds());
    vcx.simulate_click(wait_b.center(), Modifiers::none());
    vcx.refresh().expect("after unfold wait");

    let reject_b = vcx.update(|w, _| w.find_by_label("Reject").bounds());
    vcx.simulate_click(reject_b.center(), Modifiers::none());
    vcx.refresh().expect("after reject");

    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");

    let run_b = vcx.update(|w, _| w.find_by_label("Draft release notes").bounds());
    vcx.simulate_click(run_b.center(), Modifiers::none());
    vcx.refresh().expect("after unfold run");

    let open_b = vcx.update(|w, _| w.find_by_label("Open").bounds());
    vcx.simulate_click(open_b.center(), Modifiers::none());
    vcx.refresh().expect("after open");

    assert_eq!(
        events.borrow().as_slice(),
        &[
            ("reject", "t-wait".to_owned()),
            ("approve", "t-wait".to_owned()),
            ("open", "t-run".to_owned()),
        ]
    );
}

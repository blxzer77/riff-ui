use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{
    AgentPlan, AgentPlanPin, AgentPlanStatus, PlanStep, PlanStepStatus, format_step_duration,
    format_whole_duration, reorder_steps,
};

#[test]
fn step_and_whole_duration_formatters_match_spec() {
    assert_eq!(format_step_duration(0), "0.0s");
    assert_eq!(format_step_duration(800), "0.8s");
    assert_eq!(format_step_duration(9_900), "9.9s");
    assert_eq!(format_step_duration(10_000), "10s");
    assert_eq!(format_step_duration(45_400), "45s");
    assert_eq!(format_step_duration(60_000), "1m 00s");
    assert_eq!(format_step_duration(125_000), "2m 05s");
    assert_eq!(format_step_duration(3_660_000), "1h 01m");
    assert_eq!(format_step_duration(90_000_000), "1d 1h");

    assert_eq!(format_whole_duration(0), "1s");
    assert_eq!(format_whole_duration(400), "1s");
    assert_eq!(format_whole_duration(12_000), "12s");
    assert_eq!(format_whole_duration(65_000), "1m 05s");
    assert_eq!(format_whole_duration(3_900_000), "1h 05m");
    assert_eq!(format_whole_duration(90_000_000), "1d 1h");
}

#[test]
fn reorder_steps_moves_without_dropping_items() {
    let items = vec![
        PlanStep::new("a", "First"),
        PlanStep::new("b", "Second"),
        PlanStep::new("c", "Third"),
    ];
    let moved = reorder_steps(&items, 0, 2);
    let ids: Vec<&str> = moved.iter().map(|s| s.id.as_ref()).collect();
    assert_eq!(ids, vec!["b", "c", "a"]);

    let back = reorder_steps(&moved, 2, 0);
    let ids_back: Vec<&str> = back.iter().map(|s| s.id.as_ref()).collect();
    assert_eq!(ids_back, vec!["a", "b", "c"]);
}

struct DraftHost {
    ran: Rc<RefCell<Vec<usize>>>,
    canceled: Rc<RefCell<usize>>,
    changed: Rc<RefCell<Vec<usize>>>,
    empty: bool,
}

impl Render for DraftHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let ran = self.ran.clone();
        let canceled = self.canceled.clone();
        let changed = self.changed.clone();
        let steps = if self.empty {
            Vec::new()
        } else {
            vec![
                PlanStep::new("s1", "Fetch renewals").tool("crm.query"),
                PlanStep::new("s2", "Draft emails").detail("Personalized per account"),
            ]
        };
        div().w(px(480.)).p(px(16.)).child(
            AgentPlan::new("ap-draft-test")
                .default_steps(steps)
                .title("Renewal outreach")
                .estimate("~2 min")
                .pin(AgentPlanPin {
                    hovered_step: Some(0),
                    ..Default::default()
                })
                .on_change(move |s, _, _| changed.borrow_mut().push(s.len()))
                .on_run(move |s, _, _| ran.borrow_mut().push(s.len()))
                .on_cancel(move |_, _| *canceled.borrow_mut() += 1),
        )
    }
}

#[gpui_kit::test]
fn draft_run_cancel_and_remove_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let ran = Rc::new(RefCell::new(Vec::new()));
    let canceled = Rc::new(RefCell::new(0usize));
    let changed = Rc::new(RefCell::new(Vec::new()));

    let (r, c, ch) = (ran.clone(), canceled.clone(), changed.clone());
    let (_, vcx) = cx.add_window_view(move |_, _| DraftHost {
        ran: r,
        canceled: c,
        changed: ch,
        empty: false,
    });

    vcx.refresh().expect("initial draw");

    let run_b = vcx.update(|w, _| w.find_by_label("Run plan").bounds());
    vcx.simulate_click(run_b.center(), Modifiers::none());
    vcx.refresh().expect("after run click");
    assert_eq!(*ran.borrow(), vec![2]);

    let cancel_b = vcx.update(|w, _| w.find_by_label("Cancel").bounds());
    vcx.simulate_click(cancel_b.center(), Modifiers::none());
    vcx.refresh().expect("after cancel click");
    assert_eq!(*canceled.borrow(), 1);

    let rm_b = vcx.update(|w, _| w.find_by_label("Remove Fetch renewals").bounds());
    vcx.simulate_click(rm_b.center(), Modifiers::none());
    vcx.refresh().expect("after remove click");
    assert_eq!(*changed.borrow(), vec![1]);
}

#[gpui_kit::test]
fn empty_draft_disables_run_button(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let ran = Rc::new(RefCell::new(Vec::new()));
    let canceled = Rc::new(RefCell::new(0usize));
    let changed = Rc::new(RefCell::new(Vec::new()));

    let (r, c, ch) = (ran.clone(), canceled.clone(), changed.clone());
    let (_, vcx) = cx.add_window_view(move |_, _| DraftHost {
        ran: r,
        canceled: c,
        changed: ch,
        empty: true,
    });

    vcx.refresh().expect("initial draw");
    let run_b = vcx.update(|w, _| w.find_by_label("Run plan").bounds());
    vcx.simulate_click(run_b.center(), Modifiers::none());
    vcx.refresh().expect("after clicking disabled run");
    assert!(ran.borrow().is_empty());
}

struct FailedHost {
    retried: Rc<RefCell<Option<String>>>,
}

impl Render for FailedHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let retried = self.retried.clone();
        div().w(px(480.)).p(px(16.)).child(
            AgentPlan::new("ap-failed-test")
                .status(AgentPlanStatus::Running)
                .steps([
                    PlanStep::new("s1", "Query accounts")
                        .status(PlanStepStatus::Done)
                        .duration_ms(1400),
                    PlanStep::new("s2", "Sync contacts")
                        .status(PlanStepStatus::Failed)
                        .error("Rate limit exceeded (429)"),
                    PlanStep::new("s3", "Send emails").status(PlanStepStatus::Skipped),
                ])
                .freeze_motion_at(Duration::ZERO)
                .on_retry(move |id, _, _| {
                    *retried.borrow_mut() = Some(id.to_owned());
                }),
        )
    }
}

#[gpui_kit::test]
fn failed_step_retry_fires_with_step_id(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let retried = Rc::new(RefCell::new(None));
    let r = retried.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| FailedHost { retried: r });

    vcx.refresh().expect("initial draw");
    let retry_b = vcx.update(|w, _| w.find_by_label("Retry from here").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry click");
    assert_eq!(retried.borrow().as_deref(), Some("s2"));
}

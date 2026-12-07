use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px,
};

use super::{
    FlowBuilder, FlowBuilderPin, FlowIcon, FlowPath, FlowStep, FlowStepKind, FlowStepStatus,
    can_remove_step, count_steps, find_step, format_step_duration, insert_step_at, move_step_by_id,
    pixel_mark, remove_step_by_id,
};

fn sample_workflow() -> Vec<FlowStep> {
    vec![
        FlowStep::new("s1", FlowStepKind::Trigger, "Webhook")
            .detail("POST /leads")
            .icon(FlowIcon::Webhook),
        FlowStep::new("s2", FlowStepKind::Agent, "Qualify lead")
            .detail("Sales agent")
            .note("Scores intent and ICP fit"),
        FlowStep::new("s3", FlowStepKind::Branch, "High intent?")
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
                    "Wait 2 days",
                )
                .detail("48h")
                .icon(FlowIcon::Wait)]),
            ]),
    ]
}

#[test]
fn tree_helpers_count_insert_remove_and_move_steps() {
    let steps = sample_workflow();
    assert_eq!(count_steps(&steps), 5);
    assert!(find_step(&steps, "s4").is_some());
    assert!(find_step(&steps, "missing").is_none());

    // Root trigger cannot be removed while other steps exist
    assert!(!can_remove_step(&steps, "s1"));
    assert!(can_remove_step(&steps, "s2"));
    assert!(can_remove_step(&[steps[0].clone()], "s1"));

    // Insert into nested path
    let inserted = insert_step_at(
        &steps,
        Some("p-yes"),
        1,
        FlowStep::new("s6", FlowStepKind::Action, "Update CRM").icon(FlowIcon::Database),
    );
    assert_eq!(count_steps(&inserted), 6);
    assert_eq!(inserted[2].paths[0].steps.len(), 2);
    assert_eq!(inserted[2].paths[0].steps[1].id.as_ref(), "s6");

    // Move inside root (cannot move above trigger at index 0)
    assert!(move_step_by_id(&steps, "s1", 1).is_none());
    assert!(move_step_by_id(&steps, "s2", -1).is_none());
    let moved = move_step_by_id(&steps, "s2", 1).expect("move s2 down");
    assert_eq!(moved[1].id.as_ref(), "s3");
    assert_eq!(moved[2].id.as_ref(), "s2");

    // Remove nested step
    let (after_rm, removed) = remove_step_by_id(&inserted, "s6");
    assert_eq!(removed.unwrap().id.as_ref(), "s6");
    assert_eq!(count_steps(&after_rm), 5);
}

#[test]
fn pixel_mark_and_duration_format_match_spec() {
    for id in ["s2", "agent-a", "planner", ""] {
        let g1 = pixel_mark(id);
        let g2 = pixel_mark(id);
        assert_eq!(g1, g2);
        assert!(g1.iter().filter(|&&b| b).count() >= 5);
        for r in 0..3 {
            assert_eq!(g1[r * 3], g1[r * 3 + 2]);
        }
    }

    assert_eq!(format_step_duration(420), "420ms");
    assert_eq!(format_step_duration(1_000), "1s");
    assert_eq!(format_step_duration(1_450), "1.5s");
    assert_eq!(format_step_duration(125_000), "2m 05s");
}

struct InteractiveHost {
    initial_steps: Vec<FlowStep>,
    status: HashMap<SharedString, FlowStepStatus>,
    width: f32,
    selected_log: Rc<RefCell<Vec<Option<String>>>>,
    steps_log: Rc<RefCell<Vec<usize>>>,
    runs: Rc<RefCell<usize>>,
    stops: Rc<RefCell<usize>>,
}

impl Render for InteractiveHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let sel_log = self.selected_log.clone();
        let steps_log = self.steps_log.clone();
        let runs = self.runs.clone();
        let stops = self.stops.clone();

        div().p(px(16.)).child(
            FlowBuilder::new("flb-test")
                .name("Inbound triage")
                .default_steps(self.initial_steps.clone())
                .status(self.status.clone())
                .w(px(self.width))
                .height(px(540.))
                .pin(FlowBuilderPin {
                    freeze: Some(Duration::ZERO),
                })
                .on_select(move |id, _, _| {
                    sel_log.borrow_mut().push(id.map(ToOwned::to_owned));
                })
                .on_steps_change(move |steps, _, _| {
                    steps_log.borrow_mut().push(count_steps(steps));
                })
                .on_run(move |_, _| *runs.borrow_mut() += 1)
                .on_stop(move |_, _| *stops.borrow_mut() += 1),
        )
    }
}

#[gpui_kit::test]
fn select_insert_remove_and_undo_workflow_steps(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let selected_log = Rc::new(RefCell::new(Vec::new()));
    let steps_log = Rc::new(RefCell::new(Vec::new()));
    let runs = Rc::new(RefCell::new(0usize));
    let stops = Rc::new(RefCell::new(0usize));

    let (_view, vcx) = cx.add_window_view({
        let selected_log = selected_log.clone();
        let steps_log = steps_log.clone();
        let runs = runs.clone();
        let stops = stops.clone();
        move |_, _| InteractiveHost {
            initial_steps: vec![
                FlowStep::new("s1", FlowStepKind::Trigger, "Webhook").icon(FlowIcon::Webhook),
                FlowStep::new("s2", FlowStepKind::Agent, "Qualify lead"),
            ],
            status: HashMap::new(),
            width: 620.0,
            selected_log,
            steps_log,
            runs,
            stops,
        }
    });
    vcx.refresh().expect("initial draw");

    // Click step s2 -> selects it
    let card_b = vcx.update(|w, _| w.find_by_label("Qualify lead").bounds());
    vcx.simulate_click(card_b.center(), Modifiers::none());
    vcx.refresh().expect("after select");
    assert_eq!(
        selected_log.borrow().last().cloned(),
        Some(Some("s2".to_owned()))
    );

    // Click `+` after Qualify lead -> opens template menu -> click Send email
    let plus_b = vcx.update(|w, _| w.find_by_label("Insert step after Qualify lead").bounds());
    vcx.simulate_click(plus_b.center(), Modifiers::none());
    vcx.refresh().expect("menu open");

    let item_b = vcx.update(|w, _| w.find_by_label("Send email").bounds());
    vcx.simulate_click(item_b.center(), Modifiers::none());
    vcx.refresh().expect("after insert");
    assert_eq!(steps_log.borrow().last().copied(), Some(3));

    // Newly inserted Send email is selected -> click Remove Send email -> shows Undo
    let rm_b = vcx.update(|w, _| w.find_by_label("Remove Send email").bounds());
    vcx.simulate_click(rm_b.center(), Modifiers::none());
    vcx.refresh().expect("after remove");
    assert_eq!(steps_log.borrow().last().copied(), Some(2));

    // Click Undo -> restores Send email
    let undo_b = vcx.update(|w, _| w.find_by_label("Undo").bounds());
    vcx.simulate_click(undo_b.center(), Modifiers::none());
    vcx.refresh().expect("after undo");
    assert_eq!(steps_log.borrow().last().copied(), Some(3));
}

#[gpui_kit::test]
fn run_stop_callbacks_and_empty_trigger_insert_work(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let runs = Rc::new(RefCell::new(0usize));
    let stops = Rc::new(RefCell::new(0usize));
    let steps_log = Rc::new(RefCell::new(Vec::new()));

    let (view, vcx) = cx.add_window_view({
        let runs = runs.clone();
        let stops = stops.clone();
        let steps_log = steps_log.clone();
        move |_, _| InteractiveHost {
            initial_steps: sample_workflow(),
            status: HashMap::new(),
            width: 640.0,
            selected_log: Rc::new(RefCell::new(Vec::new())),
            steps_log,
            runs,
            stops,
        }
    });
    vcx.refresh().expect("idle draw");

    // Click Run test
    let run_b = vcx.update(|w, _| w.find_by_label("Run test").bounds());
    vcx.simulate_click(run_b.center(), Modifiers::none());
    vcx.refresh().expect("after run");
    assert_eq!(*runs.borrow(), 1);

    // Switch to Running -> Stop button appears
    view.update(vcx, |h, cx| {
        h.status.insert("s1".into(), FlowStepStatus::Done);
        h.status.insert("s2".into(), FlowStepStatus::Running);
        h.status.insert("p-no".into(), FlowStepStatus::Skipped);
        cx.notify();
    });
    vcx.refresh().expect("running draw");

    let stop_b = vcx.update(|w, _| w.find_by_label("Stop").bounds());
    vcx.simulate_click(stop_b.center(), Modifiers::none());
    vcx.refresh().expect("after stop");
    assert_eq!(*stops.borrow(), 1);

    // Empty workflow: Add a trigger -> Webhook
    let empty_log = Rc::new(RefCell::new(Vec::new()));
    let (_, vcx_empty) = cx.add_window_view({
        let empty_log = empty_log.clone();
        move |_, _| InteractiveHost {
            initial_steps: Vec::new(),
            status: HashMap::new(),
            width: 440.0,
            selected_log: Rc::new(RefCell::new(Vec::new())),
            steps_log: empty_log,
            runs: Rc::new(RefCell::new(0)),
            stops: Rc::new(RefCell::new(0)),
        }
    });
    vcx_empty.refresh().expect("empty draw");

    let add_trig = vcx_empty.update(|w, _| w.find_by_label("Add a trigger").bounds());
    vcx_empty.simulate_click(add_trig.center(), Modifiers::none());
    vcx_empty.refresh().expect("trigger menu open");

    let hook = vcx_empty.update(|w, _| w.find_by_label("Webhook").bounds());
    vcx_empty.simulate_click(hook.center(), Modifiers::none());
    vcx_empty.refresh().expect("after trigger insert");
    assert_eq!(empty_log.borrow().as_slice(), &[1]);
}

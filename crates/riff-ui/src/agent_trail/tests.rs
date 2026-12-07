use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px,
};

use super::*;

#[test]
fn format_duration_matches_spec() {
    assert_eq!(format_duration(0), "<1s");
    assert_eq!(format_duration(999), "<1s");
    assert_eq!(format_duration(1_000), "1s");
    assert_eq!(format_duration(18_400), "18s");
    assert_eq!(format_duration(60_000), "1m");
    assert_eq!(format_duration(74_000), "1m 14s");
    assert_eq!(format_duration(3_600_000), "1h 0m");
    assert_eq!(format_duration(5_400_000), "1h 30m");
    assert_eq!(format_duration(90_000_000), "1d 1h");
}

#[test]
fn truncate_detail_keeps_start_and_last_14_chars() {
    assert_eq!(truncate_detail("short.ts", 22), "short.ts");
    let full = "src/checkout/components/RetryWrapper.tsx:1284";
    let trunc = truncate_detail(full, 22);
    assert_eq!(trunc.chars().count(), 22);
    assert!(trunc.starts_with("src/che…"));
    assert!(trunc.ends_with("apper.tsx:1284"));
}

#[test]
fn substep_window_folds_around_running_or_last_five() {
    let make_subs = |running_idx: Option<usize>| -> Vec<TrailSubstep> {
        (0..8)
            .map(|i| {
                let state = match running_idx {
                    Some(r) if i < r => TrailSubstepState::Done,
                    Some(r) if i == r => TrailSubstepState::Running,
                    Some(_) => TrailSubstepState::Pending,
                    None => TrailSubstepState::Done,
                };
                TrailSubstep::new(format!("Sub {i}")).state(state)
            })
            .collect()
    };

    let subs_mid = make_subs(Some(4));
    assert_eq!(substep_window(&subs_mid, false), (2, 7));
    assert_eq!(substep_window(&subs_mid, true), (0, 8));

    let subs_none = make_subs(None);
    assert_eq!(substep_window(&subs_none, false), (3, 8));
}

#[gpui_kit::test]
fn toggles_substeps_folding_and_approval_gate(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let expanded_log: Rc<RefCell<Vec<Vec<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let approved_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let declined_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        expanded_log: Rc<RefCell<Vec<Vec<String>>>>,
        approved_log: Rc<RefCell<Vec<String>>>,
        declined_log: Rc<RefCell<Vec<String>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let exp_log = self.expanded_log.clone();
            let ap_log = self.approved_log.clone();
            let dc_log = self.declined_log.clone();

            let subs = (1..=8).map(|i| {
                let st = if i < 5 {
                    TrailSubstepState::Done
                } else if i == 5 {
                    TrailSubstepState::Running
                } else {
                    TrailSubstepState::Pending
                };
                TrailSubstep::new(format!("Check item {i}")).state(st)
            });

            div().w(px(392.)).p(px(12.)).child(
                AgentTrail::new(
                    "atr-test",
                    [
                        TrailStep::new("s1", "Inspect repo", TrailStepState::Running)
                            .substeps(subs),
                        TrailStep::new("s2", "Run migration", TrailStepState::Waiting)
                            .gate(true)
                            .ask("Apply schema v12 to production?"),
                    ],
                )
                .title("Deploy pipeline")
                .pin(AgentTrailPin {
                    freeze: Some(Duration::from_millis(300)),
                    ..Default::default()
                })
                .on_expanded_change(move |ids, _, _| {
                    exp_log
                        .borrow_mut()
                        .push(ids.iter().map(|s| s.to_string()).collect());
                })
                .on_approve(move |id, _, _| ap_log.borrow_mut().push(id.to_owned()))
                .on_decline(move |id, _, _| dc_log.borrow_mut().push(id.to_owned())),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        expanded_log: expanded_log.clone(),
        approved_log: approved_log.clone(),
        declined_log: declined_log.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Folded substeps show "+2 earlier" and "+1 more"; clicking "+2 earlier" unfolds to "Show fewer"
    let earlier_b = vcx.update(|w, _| w.find_by_label("+2 earlier").bounds());
    vcx.simulate_click(earlier_b.center(), Modifiers::none());
    vcx.refresh().expect("after unfold");
    let fewer_b = vcx.update(|w, _| w.find_by_label("Show fewer").bounds());
    vcx.simulate_click(fewer_b.center(), Modifiers::none());
    vcx.refresh().expect("after fold");
    assert!(!vcx.update(|w, _| w.find_all_by_label("+2 earlier").is_empty()));

    // 2. Collapse and re-expand the running step's substeps branch
    let step_b = vcx.update(|w, _| w.find_by_label("Inspect repo").bounds());
    vcx.simulate_click(step_b.center(), Modifiers::none());
    vcx.refresh().expect("after collapse");
    assert_eq!(expanded_log.borrow().last().cloned(), Some(vec![]));

    // 3. Click "Needs you" badge to open ask panel, then click "Approve"
    let wait_b = vcx.update(|w, _| w.find_by_label("Needs you").bounds());
    vcx.simulate_click(wait_b.center(), Modifiers::none());
    vcx.refresh().expect("after open ask");
    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");
    assert_eq!(*approved_log.borrow(), vec!["s2"]);
    assert!(declined_log.borrow().is_empty());
}

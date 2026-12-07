use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _, Window,
    div, px,
};

use super::*;

#[test]
fn format_cost_matches_upstream_rules() {
    assert_eq!(format_cost(0.0), "$0");
    assert_eq!(format_cost(0.0004), "<$0.001");
    assert_eq!(format_cost(0.0042), "$0.004");
    assert_eq!(format_cost(0.14), "$0.14");
    assert_eq!(format_cost(9.99), "$9.99");
    assert_eq!(format_cost(1234.4), "$1,234");
    assert_eq!(format_cost(-0.009), "\u{2212}$0.009");
}

#[test]
fn format_tokens_and_duration_match_upstream_rules() {
    assert_eq!(format_tokens(0), "0");
    assert_eq!(format_tokens(950), "950");
    assert_eq!(format_tokens(1_250), "1.2k");
    assert_eq!(format_tokens(123_400), "123k");
    assert_eq!(format_tokens(1_240_000), "1.2M");

    assert_eq!(format_duration(420), "420ms");
    assert_eq!(format_duration(1_450), "1.4s");
    assert_eq!(format_duration(24_000), "24s");
    assert_eq!(format_duration(125_000), "2m 05s");
    assert_eq!(format_duration(3_900_000), "1h 05m");
    assert_eq!(format_duration(90_000_000), "1d 1h");
}

#[test]
fn nice_ceiling_and_rollups_sum_children_and_find_top_leaf() {
    assert!((nice_ceiling(0.05, WaterfallMode::Cost) - 0.1).abs() < 1e-6);
    assert!((nice_ceiling(0.14, WaterfallMode::Cost) - 0.2).abs() < 1e-6);
    assert!((nice_ceiling(20_000.0, WaterfallMode::Tokens) - 25_000.0).abs() < 1e-3);

    let layout = compute_waterfall(&default_steps(), WaterfallMode::Cost);
    assert_eq!(layout.top_id.as_deref(), Some("read-diff"));
    assert!(layout.show_top_badge);
    assert_eq!(layout.derived_status, StepStatus::Done);
    let mut failed_tail = default_steps();
    failed_tail.last_mut().unwrap().status = StepStatus::Failed;
    assert_eq!(
        compute_waterfall(&failed_tail, WaterfallMode::Cost).derived_status,
        StepStatus::Failed
    );
    let research = layout
        .rows
        .iter()
        .find(|r| r.step.id == "research")
        .expect("research agent");
    assert_eq!(research.descendant_count, 4);
    assert!((research.total_cost - 0.081).abs() < 1e-6);
}

#[gpui_kit::test]
fn mode_switch_fold_and_most_expensive_interaction(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let modes: Rc<RefCell<Vec<WaterfallMode>>> = Rc::new(RefCell::new(Vec::new()));
    let opens: Rc<RefCell<Vec<Option<SharedString>>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        modes: Rc<RefCell<Vec<WaterfallMode>>>,
        opens: Rc<RefCell<Vec<Option<SharedString>>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let m = self.modes.clone();
            let o = self.opens.clone();
            div().w(px(820.)).child(
                CostWaterfall::new("cwf-test", default_steps())
                    .task("Refactor checkout tax fallback")
                    .on_mode_change(move |mode, _, _| m.borrow_mut().push(mode))
                    .on_open_change(move |id, _, _| o.borrow_mut().push(id)),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        modes: modes.clone(),
        opens: opens.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Switch to Tokens mode
    let tok_b = vcx.update(|w, _| w.find_by_label("Tokens").bounds());
    vcx.simulate_click(tok_b.center(), Modifiers::none());
    vcx.refresh().expect("after mode switch");
    assert_eq!(*modes.borrow(), vec![WaterfallMode::Tokens]);

    // 2. Fold sub-agent
    let fold_b = vcx.update(|w, _| w.find_by_label("Collapse Codebase researcher").bounds());
    vcx.simulate_click(fold_b.center(), Modifiers::none());
    vcx.refresh().expect("after fold");

    // 3. Click Most expensive card -> unfolds ancestor & opens top leaf
    let top_b = vcx.update(|w, _| w.find_by_label("Most expensive: Analyze callers").bounds());
    vcx.simulate_click(top_b.center(), Modifiers::none());
    vcx.refresh().expect("after jump to top");
    assert_eq!(*opens.borrow(), vec![Some(SharedString::from("read-diff"))]);
}

#[gpui_kit::test]
fn empty_waterfall_renders_cleanly(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(820.))
                .child(CostWaterfall::new("cwf-empty", Vec::<WaterfallStep>::new()))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("empty draw");
}

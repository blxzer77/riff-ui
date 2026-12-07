use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, PathBuilder, Render, Styled as _, Window,
    div, px,
};

use super::*;

#[test]
fn resolved_initial_uses_first_alphanumeric_or_ai() {
    let d = TreeDecision::new("1", "Release agent", "Ship?", []);
    assert_eq!(d.resolved_initial(), "R");

    let empty = TreeDecision::new("2", "   ", "Ship?", []);
    assert_eq!(empty.resolved_initial(), "AI");

    let custom = TreeDecision::new("3", "Bot", "Ship?", []).avatar_text("OP");
    assert_eq!(custom.resolved_initial(), "OP");
}

#[test]
fn risk_pill_labels_match_spec() {
    assert_eq!(DecisionRisk::Low.pill_label(), None);
    assert_eq!(DecisionRisk::Medium.pill_label(), Some("Medium risk"));
    assert_eq!(DecisionRisk::High.pill_label(), Some("High risk"));
    assert_eq!(DecisionRisk::from_name("high"), Some(DecisionRisk::High));
    assert_eq!(DecisionRisk::from_name("unknown"), None);
}

#[test]
fn elbow_builders_produce_valid_paths() {
    let mut wide_flat = PathBuilder::stroke(px(1.5));
    add_wide_elbow(&mut wide_flat, 0.0, 50.0, 44.0, 50.0, 8.0);
    assert!(wide_flat.build().is_ok());

    let mut wide_bent = PathBuilder::stroke(px(1.5));
    add_wide_elbow(&mut wide_bent, 0.0, 50.0, 44.0, 120.0, 8.0);
    assert!(wide_bent.build().is_ok());

    let mut narrow_bent = PathBuilder::stroke(px(1.5));
    add_narrow_elbow(&mut narrow_bent, 18.0, 100.0, 34.0, 160.0, 8.0);
    assert!(narrow_bent.build().is_ok());
}

#[gpui_kit::test]
fn clicking_option_fires_on_choose_and_shows_outcome(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let log: Rc<RefCell<Vec<DecisionChoice>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        log: Rc<RefCell<Vec<DecisionChoice>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            div()
                .w(px(880.))
                .child(DecisionTree::new("dt-test", default_decisions()).on_choose(
                    move |choice, _, _| {
                        log.borrow_mut().push(choice);
                    },
                ))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log: log.clone() });
    vcx.refresh().expect("initial draw");

    let pick_b = vcx.update(|w, _| w.find_by_label("Roll back to v2.18.3").bounds());
    vcx.simulate_click(pick_b.center(), Modifiers::none());
    vcx.refresh().expect("after pick");

    assert_eq!(
        *log.borrow(),
        vec![DecisionChoice::Option {
            decision_id: "checkout-rollback".into(),
            option_id: "rollback".into(),
            label: "Roll back to v2.18.3".into(),
        }]
    );
}

#[gpui_kit::test]
fn pager_switches_decisions_and_other_opens_composer(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(880.))
                .child(DecisionTree::new("dt-pager", default_decisions()))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("initial draw");

    // Switch to decision 2 via pager dot
    let dot2 = vcx.update(|w, _| w.find_by_label("Decision 2").bounds());
    vcx.simulate_click(dot2.center(), Modifiers::none());
    vcx.refresh().expect("after page switch");

    // Decision 2's option is visible
    let retry_b = vcx.update(|w, _| w.find_by_label("Retry with idempotency keys").bounds());
    assert!(retry_b.size.width > px(0.));

    // Open Other composer
    let other_b = vcx.update(|w, _| w.find_by_label("Other…").bounds());
    vcx.simulate_click(other_b.center(), Modifiers::none());
    vcx.refresh().expect("after other open");

    let send_b = vcx.update(|w, _| w.find_by_label("Send").bounds());
    assert!(send_b.size.width > px(0.));
}

#[gpui_kit::test]
fn empty_decisions_renders_cleanly(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(880.))
                .child(DecisionTree::new("dt-empty", Vec::<TreeDecision>::new()))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("empty draw");
}

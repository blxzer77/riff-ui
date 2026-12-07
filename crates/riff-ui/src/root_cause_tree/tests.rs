use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{
    EvidenceBlock, GateKind, HypothesisStatus, RootCauseAction, RootCauseNode, RootCauseTree,
    RootCauseTreePin, compute_layout, default_active_index, format_time,
};

fn sample_tree() -> RootCauseNode {
    RootCauseNode::new("fail", "Checkout 502 spike")
        .detail("18% error rate")
        .gate(GateKind::Or)
        .children([
            RootCauseNode::new("tls", "Expired TLS cert")
                .status(HypothesisStatus::RuledOut)
                .files(["infra/tls/edge.pem"])
                .verdict("Edge certificate expires in 64 days."),
            RootCauseNode::new("pool", "DB pool exhausted")
                .status(HypothesisStatus::Confirmed)
                .gate(GateKind::And)
                .files(["api/db/pool.ts"])
                .children([
                    RootCauseNode::new("idle", "Idle timeout dropped")
                        .status(HypothesisStatus::RuledOut)
                        .files(["api/db/config.ts"])
                        .verdict("Idle timeout unchanged at 30s."),
                    RootCauseNode::new("retry", "Unbounded retry loop")
                        .status(HypothesisStatus::Confirmed)
                        .files(["api/payments/charge.ts", "api/db/pool.ts"])
                        .at_secs(169)
                        .verdict("Retries re-enter the pool without backoff or cap.")
                        .evidence(
                            EvidenceBlock::new(
                                "diff",
                                "-  if (attempt > 3) throw err;\n+  return charge(ctx, attempt + 1);",
                            )
                            .source("api/payments/charge.ts:48"),
                        ),
                ]),
        ])
}

#[test]
fn format_time_formats_minutes_and_seconds() {
    assert_eq!(format_time(0), "0:00");
    assert_eq!(format_time(9), "0:09");
    assert_eq!(format_time(169), "2:49");
}

#[test]
fn layout_marks_confirmed_path_root_cause_and_narrow_trigger() {
    let tree = sample_tree();
    let widths = HashMap::new();
    let wide = compute_layout(&tree, &widths, 720.);
    assert!(!wide.narrow);
    assert_eq!(wide.gates.len(), 2);

    let active = default_active_index(&wide.flat);
    assert_eq!(wide.flat[active].node.id.as_ref(), "retry");
    assert!(wide.flat[active].is_root_cause);
    assert!(wide.flat[0].on_path);

    let narrow = compute_layout(&tree, &widths, 300.);
    assert!(narrow.narrow);
}

struct Host {
    selected: Rc<RefCell<Vec<String>>>,
    actions: Rc<RefCell<Vec<(String, RootCauseAction)>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected.clone();
        let actions = self.actions.clone();
        div().p(px(16.)).child(
            RootCauseTree::new("rct-test", sample_tree())
                .w(px(640.))
                .pin(RootCauseTreePin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_select(move |node, _, _| {
                    selected.borrow_mut().push(node.id.to_string());
                })
                .on_action(move |node, action, _, _| {
                    actions.borrow_mut().push((node.id.to_string(), action));
                }),
        )
    }
}

#[gpui_kit::test]
fn clicking_actions_and_nodes_fires_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let selected = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(RefCell::new(Vec::new()));

    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        selected: selected.clone(),
        actions: actions.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Default active node is confirmed leaf root cause ("retry"), so actions are visible.
    let fix_b = vcx.update(|w, _| w.find_by_label("Fix it").bounds());
    vcx.simulate_click(fix_b.center(), Modifiers::none());
    vcx.refresh().expect("after fix");

    let retry_b = vcx.update(|w, _| w.find_by_label("Retry from here").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry");

    assert_eq!(
        actions.borrow().as_slice(),
        &[
            ("retry".to_owned(), RootCauseAction::Fix),
            ("retry".to_owned(), RootCauseAction::Retry),
        ]
    );

    // Selecting another node updates active selection and calls on_select.
    let tls_b = vcx.update(|w, _| w.find_by_label("Expired TLS cert").bounds());
    vcx.simulate_click(tls_b.center(), Modifiers::none());
    vcx.refresh().expect("after select");

    assert_eq!(selected.borrow().as_slice(), &["tls".to_owned()]);
}

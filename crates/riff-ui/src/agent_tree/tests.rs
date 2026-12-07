use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, px,
};

use super::*;

fn sample_tree() -> AgentNode {
    AgentNode::new("lead", "Orchestrator")
        .model("opus-4.5")
        .status(AgentStatus::Running)
        .task("Coordinate Q4 pricing launch across research, engineering and QA")
        .cost(0.18)
        .started(1_700_000_000_000)
        .children([
            AgentNode::new("research", "Researcher")
                .model("sonnet-4.5")
                .status(AgentStatus::Done)
                .task("Compare competitor tier pricing and usage caps")
                .cost(0.12)
                .started(1_700_000_005_000)
                .ended(1_700_000_090_000)
                .children([
                    AgentNode::new("docs", "Docs Crawler")
                        .model("haiku-4.5")
                        .status(AgentStatus::Done)
                        .task("Extract pricing tables from 14 vendor pages")
                        .cost(0.04)
                        .started(1_700_000_008_000)
                        .ended(1_700_000_053_000),
                    AgentNode::new("bench", "Benchmark")
                        .model("haiku-4.5")
                        .status(AgentStatus::Done)
                        .task("Normalize seats and API overage tiers")
                        .cost(0.03)
                        .started(1_700_000_053_000)
                        .ended(1_700_000_088_000),
                ]),
            AgentNode::new("coder", "Engineer")
                .model("opus-4.5")
                .status(AgentStatus::Waiting)
                .task("Apply billing migration and update checkout API")
                .ask("Run schema migration 042 on staging database?")
                .cost(0.24)
                .started(1_700_000_040_000)
                .tools([
                    AgentToolBadge::new("GitHub"),
                    AgentToolBadge::new("SQL"),
                    AgentToolBadge::new("Linear"),
                    AgentToolBadge::new("Docker"),
                    AgentToolBadge::new("Sentry"),
                ])
                .children([AgentNode::new("tests", "Test Runner")
                    .model("haiku-4.5")
                    .status(AgentStatus::Running)
                    .task("Verify checkout unit and webhook suites")
                    .cost(0.05)
                    .started(1_700_000_110_000)]),
            AgentNode::new("reviewer", "QA Auditor")
                .model("haiku-4.5")
                .status(AgentStatus::Failed)
                .task("Run staging smoke suite against preview build")
                .error("Timeout reaching preview server after 30s")
                .cost(0.06)
                .started(1_700_000_095_000)
                .ended(1_700_000_125_000),
        ])
}

#[test]
fn formats_cost_elapsed_initials_and_rollups() {
    assert_eq!(format_agent_cost(0.0), "$0.00");
    assert_eq!(format_agent_cost(0.002), "<$0.01");
    assert_eq!(format_agent_cost(0.42), "$0.42");
    assert_eq!(format_agent_cost(12.4), "$12");

    assert_eq!(format_agent_elapsed(45_000), "45s");
    assert_eq!(format_agent_elapsed(80_000), "1m 20s");
    assert_eq!(format_agent_elapsed(3_900_000), "1h 05m");
    assert_eq!(format_agent_elapsed(97_200_000), "1d 3h");

    assert_eq!(agent_initials("QA Auditor"), "QA");
    assert_eq!(agent_initials("Orchestrator"), "O");

    let root = sample_tree();
    assert!((branch_cost(&root) - 0.72).abs() < 1e-6);
    assert_eq!(descendant_count(&root), 6);

    let summary = collect_summary(&root, None);
    assert_eq!(summary.total, 7);
    assert_eq!(summary.running, 2);
    assert_eq!(summary.waiting.len(), 1);
    assert_eq!(summary.failed.len(), 1);
}

#[test]
fn responsive_mode_and_narrow_indent_match_spec() {
    let root = sample_tree();
    let none = HashSet::new();
    // 3 columns: (222+24) + (222+24) + 222 + 16 = 730
    assert!((sum_of_columns(&root, &none) - 730.0).abs() < 0.5);
    assert!(is_wide_layout(760.0, &root, None, &none));
    assert!(!is_wide_layout(700.0, &root, None, &none));
    assert!(!is_wide_layout(440.0, &root, None, &none));

    assert_eq!(narrow_indent_step(440.0, 2), 24.0);
    assert_eq!(narrow_indent_step(220.0, 4), 12.0);
}

#[gpui_kit::test]
fn fold_select_and_resolve_popover_actions_fire(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    let collapsed_log: Rc<RefCell<Vec<Vec<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let selected_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let resolved_log: Rc<RefCell<Vec<(String, AgentResolveAction)>>> =
        Rc::new(RefCell::new(Vec::new()));

    struct Host {
        collapsed: Rc<RefCell<Vec<Vec<String>>>>,
        selected: Rc<RefCell<Vec<String>>>,
        resolved: Rc<RefCell<Vec<(String, AgentResolveAction)>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let c_log = self.collapsed.clone();
            let s_log = self.selected.clone();
            let r_log = self.resolved.clone();
            div().w(px(760.)).p(px(12.)).child(
                AgentTree::new("agt-test", sample_tree())
                    .width(px(760.))
                    .now(1_700_000_180_000)
                    .pin(AgentTreePin {
                        open_dialog: None,
                        freeze: Some(Duration::ZERO),
                    })
                    .on_collapsed_change(move |ids, _, _| {
                        c_log
                            .borrow_mut()
                            .push(ids.iter().map(|s| s.to_string()).collect());
                    })
                    .on_select(move |node, _, _| {
                        s_log.borrow_mut().push(node.id.to_string());
                    })
                    .on_resolve(move |node, action, _, _| {
                        r_log.borrow_mut().push((node.id.to_string(), action));
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        collapsed: collapsed_log.clone(),
        selected: selected_log.clone(),
        resolved: resolved_log.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Fold Researcher branch
    let fold_b = vcx.update(|w, _| w.find_by_label("Collapse Researcher").bounds());
    vcx.simulate_click(fold_b.center(), Modifiers::none());
    vcx.refresh().expect("after fold");
    assert_eq!(
        collapsed_log.borrow().last().unwrap(),
        &vec!["research".to_owned()]
    );

    // 2. Select QA Auditor card
    let qa_b = vcx.update(|w, _| w.find_by_label("QA Auditor").bounds());
    vcx.simulate_click(qa_b.center(), Modifiers::none());
    vcx.refresh().expect("after select");
    assert_eq!(selected_log.borrow().as_slice(), &["reviewer"]);

    // 3. Open "1 needs you" dialog and click Approve
    let wait_b = vcx.update(|w, _| w.find_by_label("1 needs you").bounds());
    vcx.simulate_click(wait_b.center(), Modifiers::none());
    vcx.refresh().expect("after open waiting dialog");

    let approve_b = vcx.update(|w, _| w.find_by_label("Approve Engineer").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");
    assert_eq!(
        resolved_log.borrow().as_slice(),
        &[("coder".to_owned(), AgentResolveAction::Approve)]
    );
}

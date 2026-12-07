use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px,
};

use super::style::{format_step_took, initials, wide_threshold};
use super::*;

#[test]
fn cost_and_elapsed_formatting_matches_spec() {
    assert_eq!(format_cost(0.0), "$0.00");
    assert_eq!(format_cost(0.002), "<$0.01");
    assert_eq!(format_cost(0.42), "$0.42");
    assert_eq!(format_cost(9.95), "$9.95");
    assert_eq!(format_cost(10.0), "$10");
    assert_eq!(format_cost(1234.4), "$1,234");
    assert_eq!(format_cost(-0.42), "-$0.42");
    assert_eq!(format_cost(-0.001), "-<$0.01");

    assert_eq!(format_elapsed(0), "0s");
    assert_eq!(format_elapsed(45_000), "45s");
    assert_eq!(format_elapsed(65_000), "1m 05s");
    assert_eq!(format_elapsed(7_440_000), "2h 04m");
    assert_eq!(format_elapsed(97_200_000), "1d 3h");

    assert_eq!(format_step_took(420), "420ms");
    assert_eq!(format_step_took(4000), "4s");
    assert_eq!(format_step_took(1500), "1.5s");
    assert_eq!(format_step_took(65_000), "1m 05s");
}

#[test]
fn subtree_cost_depth_and_highlight_paths_work() {
    let tree = vec![
        FleetAgent::new("a", "Planner", "Coordinate rollout", FleetStatus::Running)
            .cost(0.10)
            .children([
                FleetAgent::new("a1", "Schema Guard", "Validate SQL", FleetStatus::Waiting)
                    .cost(0.15)
                    .children([FleetAgent::new(
                        "a1a",
                        "Diff Runner",
                        "Check indexes",
                        FleetStatus::Done,
                    )
                    .cost(0.05)]),
                FleetAgent::new("a2", "Test Bot", "Run smoke suite", FleetStatus::Running)
                    .cost(0.20),
            ]),
    ];

    assert!((subtree_cost(&tree[0]) - 0.50).abs() < 1e-6);
    assert_eq!(wide_threshold(1), 608.0);
    assert_eq!(wide_threshold(2), 640.0);
    assert_eq!(initials("Schema Guard"), "SG");
    assert_eq!(initials("Atlas"), "A");

    let path = find_ancestor_path(&tree, "a1a").expect("path exists");
    assert_eq!(
        path.iter().map(|s| s.as_ref()).collect::<Vec<_>>(),
        vec!["a", "a1", "a1a"]
    );
    assert!(find_ancestor_path(&tree, "missing").is_none());
}

fn sample_fleet() -> Vec<FleetAgent> {
    let now = 1_700_000_300_000i64;
    vec![
        FleetAgent::new(
            "ship",
            "Release Lead",
            "Ship v4.2 billing patch",
            FleetStatus::Running,
        )
        .model("Claude Sonnet 4.5")
        .cost(0.12)
        .started(now - 220_000)
        .children([
            FleetAgent::new(
                "guard",
                "Schema Guard",
                "Review drop-column migration",
                FleetStatus::Waiting,
            )
            .model("Claude Opus 4.5")
            .cost(0.31)
            .started(now - 95_000)
            .ask("Drop unused column legacy_tier on prod?")
            .steps([
                FleetStep::new("Inspect migration plan").took(4000),
                FleetStep::new("Verify zero live readers").status(FleetStatus::Waiting),
            ]),
            FleetAgent::new(
                "tests",
                "Smoke Runner",
                "Execute checkout integration tests",
                FleetStatus::Running,
            )
            .cost(0.18)
            .started(now - 60_000)
            .steps([
                FleetStep::new("Boot staging db").took(8000),
                FleetStep::new("Run checkout suite").status(FleetStatus::Running),
            ]),
        ]),
        FleetAgent::new(
            "docs",
            "Docs Writer",
            "Update API changelog",
            FleetStatus::Done,
        )
        .model("GPT-5 mini")
        .cost(0.04)
        .started(now - 180_000)
        .ended(now - 130_000),
    ]
}

#[gpui_kit::test]
fn interactive_open_switch_and_resolve_popover(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let opened_log: Rc<RefCell<Vec<Option<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let resolved_log: Rc<RefCell<Vec<(String, FleetResolveAction)>>> =
        Rc::new(RefCell::new(Vec::new()));

    struct Host {
        opened: Rc<RefCell<Vec<Option<String>>>>,
        resolved: Rc<RefCell<Vec<(String, FleetResolveAction)>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let opened = self.opened.clone();
            let resolved = self.resolved.clone();
            div().w(px(720.)).p(px(16.)).child(
                AgentFleet::new("fleet-test", sample_fleet())
                    .width(px(680.))
                    .now(1_700_000_300_000)
                    .pin(AgentFleetPin {
                        freeze: Some(Duration::from_millis(200)),
                        ..Default::default()
                    })
                    .on_open_change(move |id, _, _| {
                        opened.borrow_mut().push(id.map(str::to_owned));
                    })
                    .on_resolve(move |agent, action, _, _| {
                        resolved.borrow_mut().push((agent.id.to_string(), action));
                    }),
            )
        }
    }

    let opened_c = opened_log.clone();
    let resolved_c = resolved_log.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        opened: opened_c,
        resolved: resolved_c,
    });

    vcx.refresh().expect("initial draw");

    // Click "Answer Schema Guard" review pill to open its popover
    let answer_bounds = vcx.update(|w, _| w.find_by_label("Answer Schema Guard").bounds());
    vcx.simulate_click(answer_bounds.center(), Modifiers::none());
    vcx.refresh().expect("popover open");

    // Click Approve inside the popover
    let approve_bounds = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after approve");

    assert_eq!(
        *resolved_log.borrow(),
        vec![("guard".to_owned(), FleetResolveAction::Approve)]
    );

    // Click second main agent to switch open branch
    let docs_bounds = vcx.update(|w, _| w.find_by_label("Docs Writer").bounds());
    vcx.simulate_click(docs_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after switch");

    // Click again to fold all
    let docs_bounds_2 = vcx.update(|w, _| w.find_by_label("Docs Writer").bounds());
    vcx.simulate_click(docs_bounds_2.center(), Modifiers::none());
    vcx.refresh().expect("after fold");

    assert_eq!(*opened_log.borrow(), vec![Some("docs".to_owned()), None]);
}

#[gpui_kit::test]
fn narrow_and_empty_fleets_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .p(px(16.))
                .child(
                    AgentFleet::new("fleet-narrow", sample_fleet())
                        .width(px(420.))
                        .now(1_700_000_300_000)
                        .pin(AgentFleetPin {
                            freeze: Some(Duration::ZERO),
                            ..Default::default()
                        }),
                )
                .child(
                    AgentFleet::new("fleet-empty", Vec::<FleetAgent>::new())
                        .width(px(420.))
                        .title("Idle Fleet"),
                )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw narrow and empty");

    let empty_region = vcx.update(|w, _| w.find_by_label("Idle Fleet").bounds());
    assert!((empty_region.size.width.as_f32() - 420.0).abs() < 1.0);
}

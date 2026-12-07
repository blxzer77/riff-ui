use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{
    AgentHandoff, AgentHandoffPin, Handoff, HandoffAgent, HandoffItem, HandoffItemKind,
    HandoffTask, HandoffTaskStatus, HandoffTool, format_cost, handoffs_between, partition_items,
};

#[test]
fn format_cost_matches_upstream() {
    assert_eq!(format_cost(0.0), "$0.000");
    assert_eq!(format_cost(0.0003), "<$0.001");
    assert_eq!(format_cost(0.004), "$0.004");
    assert_eq!(format_cost(1.24), "$1.24");
}

#[test]
fn handoffs_between_filters_and_reverses_newest_first() {
    let list = vec![
        Handoff::new("h1", "a", "b", "t1"),
        Handoff::new("h2", "b", "c", "t2"),
        Handoff::new("h3", "a", "b", "t3"),
    ];
    let ab = handoffs_between(&list, "a", "b");
    let ids: Vec<&str> = ab.iter().map(|h| h.id.as_ref()).collect();
    assert_eq!(ids, vec!["h3", "h1"]);
}

#[test]
fn partition_items_places_kept_before_lost() {
    let items = vec![
        HandoffItem::new("1", "Dropped").lost(true),
        HandoffItem::new("2", "Kept"),
        HandoffItem::new("3", "Also lost").lost(true),
    ];
    let (kept, lost) = partition_items(&items);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].id.as_ref(), "2");
    assert_eq!(lost.len(), 2);
}

struct Host {
    width: f32,
    assigned: Rc<RefCell<Vec<(String, String)>>>,
    restored: Rc<RefCell<Vec<(String, String)>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let assigned = self.assigned.clone();
        let restored = self.restored.clone();

        let agents = vec![
            HandoffAgent::new("researcher", "Researcher")
                .model("claude-sonnet-4")
                .description("Collects benchmarks and workspace quotes.")
                .cost(0.018),
            HandoffAgent::new("writer", "Writer")
                .model("claude-sonnet-4")
                .description("Drafts launch posts and docs from sourced facts.")
                .cost(0.042),
        ];

        let tasks = vec![
            HandoffTask::new("t1", "Launch post")
                .status(HandoffTaskStatus::Working)
                .agent("writer")
                .note("Drafting section 3")
                .description("Announce streaming workflows with latency numbers.")
                .tool(HandoffTool::new("tl1", "Docs").detail("12 files")),
            HandoffTask::new("t2", "Pricing copy")
                .status(HandoffTaskStatus::Todo)
                .description("Refresh tier comparison table."),
        ];

        let handoffs = vec![
            Handoff::new("h1", "researcher", "writer", "t1").items([
                HandoffItem::new("i1", "benchmarks.md").kind(HandoffItemKind::File),
                HandoffItem::new("i2", "Enterprise caveat")
                    .kind(HandoffItemKind::Note)
                    .lost(true)
                    .why("Trimmed during context compaction"),
            ]),
        ];

        div().p(px(16.)).child(
            AgentHandoff::new("ah-test", agents, handoffs)
                .tasks(tasks)
                .w(px(self.width))
                .pin(AgentHandoffPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_assign(move |task, agent, _, _| {
                    assigned
                        .borrow_mut()
                        .push((task.id.to_string(), agent.id.to_string()));
                })
                .on_restore(move |handoff, item, _, _| {
                    restored
                        .borrow_mut()
                        .push((handoff.id.to_string(), item.id.to_string()));
                }),
        )
    }
}

#[gpui_kit::test]
fn expand_handoff_inspect_lost_item_and_restore_fires(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let restored = Rc::new(RefCell::new(Vec::new()));
    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        width: 720.0,
        assigned: Rc::new(RefCell::new(Vec::new())),
        restored: restored.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Expand handoff card
    let card_b = vcx.update(|w, _| w.find_by_label("Inspect handoff Launch post").bounds());
    vcx.simulate_click(card_b.center(), Modifiers::none());
    vcx.refresh().expect("expanded handoff");

    // Open lost item why tooltip
    let lost_b = vcx.update(|w, _| {
        w.find_by_label("Inspect lost item Enterprise caveat")
            .bounds()
    });
    vcx.simulate_click(lost_b.center(), Modifiers::none());
    vcx.refresh().expect("lost item why open");

    // Click Add back -> fires on_restore
    let add_b = vcx.update(|w, _| w.find_by_label("Add back").bounds());
    vcx.simulate_click(add_b.center(), Modifiers::none());
    vcx.refresh().expect("after restore");

    assert_eq!(
        restored.borrow().as_slice(),
        &[("h1".to_owned(), "i2".to_owned())]
    );
}

#[gpui_kit::test]
fn agent_peek_opens_and_assign_fires(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let assigned = Rc::new(RefCell::new(Vec::new()));
    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        width: 720.0,
        assigned: assigned.clone(),
        restored: Rc::new(RefCell::new(Vec::new())),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Click Researcher card (has "Up next" todo task Pricing copy)
    let agent_b = vcx.update(|w, _| w.find_by_label("Inspect Researcher").bounds());
    vcx.simulate_click(agent_b.center(), Modifiers::none());
    vcx.refresh().expect("peek popover open");

    let assign_b = vcx.update(|w, _| w.find_by_label("Assign").bounds());
    vcx.simulate_click(assign_b.center(), Modifiers::none());
    vcx.refresh().expect("after assign");

    assert_eq!(
        assigned.borrow().as_slice(),
        &[("t2".to_owned(), "researcher".to_owned())]
    );
}

#[gpui_kit::test]
fn narrow_layout_renders_and_expands(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_view, vcx) = cx.add_window_view(|_, _| Host {
        width: 420.0,
        assigned: Rc::new(RefCell::new(Vec::new())),
        restored: Rc::new(RefCell::new(Vec::new())),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("narrow draw");

    let card_b = vcx.update(|w, _| w.find_by_label("Inspect handoff Launch post").bounds());
    vcx.simulate_click(card_b.center(), Modifiers::none());
    vcx.refresh().expect("narrow expanded");

    let _ = vcx.update(|w, _| {
        w.find_by_label("Inspect lost item Enterprise caveat")
            .bounds()
    });
}

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};

use super::style::{ArtifactVisual, detect_artifact_visual};
use super::*;

const FIXED_NOW: i64 = 1_731_614_400_000; // 2024-11-14 20:00:00 UTC (12:00 PST)

fn sample_memories() -> Vec<MemoryItem> {
    vec![
        MemoryItem::new("m1", "Uses tiered seats with 20% annual discount")
            .source("Q4 Pricing deck")
            .tag("Pricing")
            .via("notion")
            .artifact(MemoryArtifact::new("pricing-2025.xlsx"))
            .learned(FIXED_NOW - 5 * 86_400_000)
            .used(FIXED_NOW - 3 * 3_600_000)
            .related(["m2"]),
        MemoryItem::new("m2", "Checkout API requires idempotency keys")
            .source("GitHub PR #418")
            .tag("Engineering")
            .via("github")
            .artifact(MemoryArtifact::new("checkout-spec.md"))
            .learned(FIXED_NOW - 2 * 86_400_000)
            .used(FIXED_NOW - 12 * 60_000)
            .related(["m1"]),
        MemoryItem::new("m3", "Brand uses Inter Medium on headings")
            .source("Design tokens")
            .tag("Design")
            .via("figma")
            .artifact(MemoryArtifact::new("tokens.fig"))
            .learned(FIXED_NOW - 9 * 86_400_000)
            .used(FIXED_NOW - 86_400_000),
    ]
}

fn sample_tools() -> Vec<MemoryTool> {
    vec![
        MemoryTool::brand("github", "GitHub", "github")
            .access("Read & write")
            .scope("riff-org/*")
            .calls(42)
            .used(FIXED_NOW - 12 * 60_000),
        MemoryTool::brand("notion", "Notion", "notion")
            .access("Read only")
            .scope("Product wiki")
            .calls(19)
            .used(FIXED_NOW - 3 * 3_600_000),
        MemoryTool::brand("figma", "Figma", "figma")
            .access("Read only")
            .scope("Design system")
            .calls(7)
            .used(FIXED_NOW - 86_400_000),
    ]
}

fn sample_catalog() -> Vec<MemoryCatalogTool> {
    vec![
        MemoryCatalogTool::brand("stripe", "Stripe", "stripe")
            .access("Read only")
            .note("Inspect invoices and subscriptions"),
        MemoryCatalogTool::brand("slack", "Slack", "slack")
            .access("Post messages")
            .note("Send summaries to channels"),
    ]
}

#[test]
fn wide_geometry_fill_order_overflow_and_anchors_match_spec() {
    let geom = compute_wide_stage(760.0, true);
    assert_eq!(geom.card_w, 208.0);
    assert_eq!(geom.agent.w, 224.0);
    assert_eq!(geom.agent.h, 100.0);
    assert_eq!(geom.stage_h, 592.0);
    // Symmetric X positions around center
    assert!((geom.left_slots[2].cx() + geom.right_slots[2].cx() - 760.0).abs() <= 1.0);

    // Fill order middle-out: [2, 3, 1, 4, 0, 5]
    let four = assign_ring_slots(4);
    assert_eq!(
        four.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
        vec![2, 3, 1, 4]
    );

    // Overflow (>6): first 5 items in [2, 3, 1, 4, 0], slot 5 holds remaining [5, 6, 7]
    let eight = assign_ring_slots(8);
    assert_eq!(eight.len(), 6);
    assert_eq!(eight[5], (5, RingSlotEntry::More(vec![5, 6, 7])));

    // Anchors for full 6-slot left + 6-slot right ring
    let mut placed = Vec::new();
    for s in 0..SLOTS {
        placed.push((s, geom.left_slots[s]));
        placed.push((SLOTS + s, geom.right_slots[s]));
    }
    let conns = compute_wide_connectors(geom.agent, &placed);
    assert_eq!(conns.len(), 12);
    // Slot 2 (80°) sits strictly left of agent -> anchors on agent.x
    assert_eq!(conns[&2].0.0, geom.agent.x);
    // Slot 0 (30°) overlaps agent horizontally -> anchors on agent top edge
    assert_eq!(conns[&0].0.1, geom.agent.y);
    // Slot 5 (150°) overlaps agent horizontally -> anchors on agent bottom edge
    assert_eq!(conns[&5].0.1, geom.agent.bottom());
}

#[test]
fn narrow_layout_lists_all_items_and_computes_elbows() {
    let layout = compute_narrow_layout(480.0, 8, 4);
    assert_eq!(layout.agent.w, 264.0);
    assert_eq!(layout.agent.h, 100.0);
    assert!(layout.mem_header_y.is_some());
    assert!(layout.tool_header_y.is_some());
    // Narrow mode renders ALL items without "+N more" truncation
    assert_eq!(layout.mem_rects.len(), 8);
    assert_eq!(layout.tool_rects.len(), 4);
    assert_eq!(layout.mem_rects[0].x, 28.0);
    assert_eq!(layout.mem_rects[0].w, 452.0);
    assert_eq!(layout.mem_rects[1].y - layout.mem_rects[0].y, 82.0);

    let elbow = l_elbow_polyline((18.0, 100.0), (28.0, 173.0), CORNER_R);
    assert_eq!(elbow.first(), Some(&(18.0, 100.0)));
    assert_eq!(elbow.last(), Some(&(28.0, 173.0)));
}

#[test]
fn formatters_status_priority_pixel_pattern_and_artifact_detection() {
    assert_eq!(format_relative_time(10_000), "Just now");
    assert_eq!(format_relative_time(12 * 60_000), "12m ago");
    assert_eq!(format_relative_time(3 * 3_600_000), "3h ago");
    assert_eq!(format_relative_time(2 * 86_400_000), "2d ago");
    assert_eq!(format_relative_time(65 * 86_400_000), "2mo ago");
    assert_eq!(format_short_date(FIXED_NOW - 2 * 86_400_000), "Nov 12");

    assert_eq!(memory_count_label(0), "Nothing remembered yet");
    assert_eq!(memory_count_label(1), "1 memory");
    assert_eq!(memory_count_label(6), "6 memories");
    assert_eq!(tool_count_label(1), "1 tool");
    assert_eq!(tool_count_label(4), "4 tools");

    let ag = MemoryAgent::new("a1", "Atlas").subtitle("Product strategist");
    assert_eq!(
        agent_status_text(&ag, &["GitHub".into(), "Notion".into()], 2, true, 6),
        ("Using GitHub, Notion".to_owned(), true)
    );
    assert_eq!(
        agent_status_text(&ag, &[], 2, true, 6),
        ("Recalling 2 memories".to_owned(), true)
    );
    assert_eq!(
        agent_status_text(&ag, &[], 0, true, 6),
        ("Learning…".to_owned(), true)
    );
    assert_eq!(
        agent_status_text(&ag, &[], 0, false, 6),
        ("Product strategist".to_owned(), false)
    );

    // Pixel pattern symmetry & density
    let grid = pixel_pattern("atlas-agent");
    assert_eq!(grid, pixel_pattern("atlas-agent"));
    for r in 0..3 {
        assert_eq!(grid[r * 3], grid[r * 3 + 2]);
    }
    assert!(grid.iter().filter(|&&b| b).count() >= 5);

    // Artifact extension & kind detection
    assert_eq!(
        detect_artifact_visual("budget.xlsx", None),
        ArtifactVisual::Excel
    );
    assert_eq!(
        detect_artifact_visual("export.csv", None),
        ArtifactVisual::Sheets
    );
    assert_eq!(
        detect_artifact_visual("brief.docx", None),
        ArtifactVisual::Word
    );
    assert_eq!(
        detect_artifact_visual("spec.md", None),
        ArtifactVisual::Markdown
    );
    assert_eq!(
        detect_artifact_visual("contract.pdf", None),
        ArtifactVisual::Pdf
    );
    assert_eq!(
        detect_artifact_visual("ui.fig", None),
        ArtifactVisual::Figma
    );
    assert_eq!(
        detect_artifact_visual("Standup", Some("calendar")),
        ArtifactVisual::Calendar
    );
    assert_eq!(
        detect_artifact_visual("Thread", Some("mail")),
        ArtifactVisual::Mail
    );
    assert_eq!(
        detect_artifact_visual("Notes", Some("chat")),
        ArtifactVisual::Chat
    );
    assert_eq!(
        detect_artifact_visual("Docs", Some("link")),
        ArtifactVisual::Link
    );
    assert_eq!(
        detect_artifact_visual("Hero", Some("image")),
        ArtifactVisual::Image
    );
    assert_eq!(
        detect_artifact_visual("Assets", Some("folder")),
        ArtifactVisual::Folder
    );
    assert_eq!(
        detect_artifact_visual("main.rs", Some("code")),
        ArtifactVisual::Code
    );
    assert_eq!(
        detect_artifact_visual("notes.txt", None),
        ArtifactVisual::File
    );
}

type ToggleLog = Rc<RefCell<Vec<(String, bool)>>>;
type IdLog = Rc<RefCell<Vec<String>>>;

struct GraphHost {
    memories: Vec<MemoryItem>,
    tools: Vec<MemoryTool>,
    catalog: Vec<MemoryCatalogTool>,
    mem_toggles: ToggleLog,
    forgets: IdLog,
    tool_toggles: ToggleLog,
    added_tools: IdLog,
    added_files: Rc<Cell<usize>>,
}

impl Render for GraphHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mt = self.mem_toggles.clone();
        let fg = self.forgets.clone();
        let tt = self.tool_toggles.clone();
        let at = self.added_tools.clone();
        let af = self.added_files.clone();

        div().size_full().p(px(16.)).child(
            MemoryGraph::new("mg-test", MemoryAgent::new("atlas", "Atlas"))
                .title("Workspace memory")
                .memories(self.memories.clone())
                .tools(self.tools.clone())
                .catalog(self.catalog.clone())
                .now(FIXED_NOW)
                .width(px(760.))
                .pin(MemoryGraphPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_toggle_memory(move |id, enabled, _, _| {
                    mt.borrow_mut().push((id.to_owned(), enabled));
                })
                .on_forget(move |id, _, _| {
                    fg.borrow_mut().push(id.to_owned());
                })
                .on_toggle_tool(move |id, enabled, _, _| {
                    tt.borrow_mut().push((id.to_owned(), enabled));
                })
                .on_add_tool(move |tool, _, _| {
                    at.borrow_mut().push(tool.id.to_string());
                })
                .on_add_files(move |_, _| {
                    af.set(af.get() + 1);
                }),
        )
    }
}

struct TestLogs {
    mem_toggles: ToggleLog,
    forgets: IdLog,
    tool_toggles: ToggleLog,
    added_tools: IdLog,
    added_files: Rc<Cell<usize>>,
}

fn mount_graph(
    cx: &mut TestAppContext,
    memories: Vec<MemoryItem>,
    tools: Vec<MemoryTool>,
    catalog: Vec<MemoryCatalogTool>,
) -> (TestLogs, &mut VisualTestContext) {
    cx.update(crate::init);
    let logs = TestLogs {
        mem_toggles: Rc::new(RefCell::new(Vec::new())),
        forgets: Rc::new(RefCell::new(Vec::new())),
        tool_toggles: Rc::new(RefCell::new(Vec::new())),
        added_tools: Rc::new(RefCell::new(Vec::new())),
        added_files: Rc::new(Cell::new(0)),
    };
    let host_data = (
        logs.mem_toggles.clone(),
        logs.forgets.clone(),
        logs.tool_toggles.clone(),
        logs.added_tools.clone(),
        logs.added_files.clone(),
    );
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| GraphHost {
            memories,
            tools,
            catalog,
            mem_toggles: host_data.0,
            forgets: host_data.1,
            tool_toggles: host_data.2,
            added_tools: host_data.3,
            added_files: host_data.4,
        });
        Root::new(view, window, cx)
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial draw");
    (logs, vcx)
}

#[gpui_kit::test]
fn clicking_memory_opens_details_toggles_and_forgets(cx: &mut TestAppContext) {
    let (logs, vcx) = mount_graph(cx, sample_memories(), sample_tools(), vec![]);

    let mem_b = vcx.update(|w, _| {
        w.find_by_label("Checkout API requires idempotency keys")
            .bounds()
    });
    vcx.simulate_click(mem_b.center(), Modifiers::none());
    vcx.refresh().expect("open memory dialog");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 1);

    let sw_b = vcx.update(|w, _| w.find_by_label("Use this memory").bounds());
    vcx.simulate_click(sw_b.center(), Modifiers::none());
    vcx.refresh().expect("after toggle memory");
    assert_eq!(
        logs.mem_toggles.borrow().as_slice(),
        &[("m2".to_owned(), false)]
    );

    let forget_b = vcx.update(|w, _| w.find_by_label("Forget memory").bounds());
    vcx.simulate_click(forget_b.center(), Modifiers::none());
    vcx.refresh().expect("after forget memory");
    assert_eq!(logs.forgets.borrow().as_slice(), &["m2"]);
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 0);
}

#[gpui_kit::test]
fn clicking_tool_opens_details_toggles_and_jumps_to_taught_memory(cx: &mut TestAppContext) {
    let (logs, vcx) = mount_graph(cx, sample_memories(), sample_tools(), vec![]);

    let tool_b = vcx.update(|w, _| w.find_by_label("GitHub").bounds());
    vcx.simulate_click(tool_b.center(), Modifiers::none());
    vcx.refresh().expect("open tool dialog");
    let _ = vcx.update(|w, _| w.find_by_label("Tool: GitHub").bounds());

    let allow_b = vcx.update(|w, _| w.find_by_label("Allow access").bounds());
    vcx.simulate_click(allow_b.center(), Modifiers::none());
    vcx.refresh().expect("after toggle tool");
    assert_eq!(
        logs.tool_toggles.borrow().as_slice(),
        &[("github".to_owned(), false)]
    );

    // Jump from taught memory link straight into that memory's popover
    let taught_b = vcx.update(|w, _| {
        let matches = w.find_all_by_label("Checkout API requires idempotency keys");
        assert_eq!(
            matches.len(),
            2,
            "expected canvas card + tool dialog taught link"
        );
        matches[1].bounds()
    });
    vcx.simulate_click(taught_b.center(), Modifiers::none());
    vcx.refresh().expect("after jump to taught memory");
    let _ = vcx.update(|w, _| {
        w.find_by_label("Memory: Checkout API requires idempotency keys")
            .bounds()
    });
}

#[gpui_kit::test]
fn overflow_more_card_opens_list_and_selects_item(cx: &mut TestAppContext) {
    let mut mems = sample_memories();
    for i in 4..=8 {
        mems.push(MemoryItem::new(
            format!("m{i}"),
            format!("Overflow memory rule #{i}"),
        ));
    }
    let (_logs, vcx) = mount_graph(cx, mems, sample_tools(), vec![]);

    let more_b = vcx.update(|w, _| w.find_by_label("+3 more memories").bounds());
    vcx.simulate_click(more_b.center(), Modifiers::none());
    vcx.refresh().expect("open more memories");
    let _ = vcx.update(|w, _| w.find_by_label("More memories").bounds());

    let item_b = vcx.update(|w, _| w.find_by_label("Open Overflow memory rule #7").bounds());
    vcx.simulate_click(item_b.center(), Modifiers::none());
    vcx.refresh().expect("select overflow memory");
    let _ = vcx.update(|w, _| w.find_by_label("Memory: Overflow memory rule #7").bounds());
}

#[gpui_kit::test]
fn clicking_agent_opens_add_pill_expands_panel_and_adds_tool_and_files(cx: &mut TestAppContext) {
    let (logs, vcx) = mount_graph(cx, sample_memories(), sample_tools(), sample_catalog());

    // 1. Click center Agent card -> opens "Add" pill
    let agent_b = vcx.update(|w, _| w.find_by_label("Atlas").bounds());
    vcx.simulate_click(agent_b.center(), Modifiers::none());
    vcx.refresh().expect("open add pill");

    // 2. Click "Add" pill -> expands into "Add to Atlas" dialog
    let pill_b = vcx.update(|w, _| w.find_by_label("Add").bounds());
    vcx.simulate_click(pill_b.center(), Modifiers::none());
    vcx.refresh().expect("open add panel");
    let _ = vcx.update(|w, _| w.find_by_label("Add to Atlas").bounds());

    // 3. Click "Add files" dropzone
    let files_b = vcx.update(|w, _| w.find_by_label("Add files").bounds());
    vcx.simulate_click(files_b.center(), Modifiers::none());
    vcx.refresh().expect("after add files");
    assert_eq!(logs.added_files.get(), 1);

    // 4. Reopen and connect catalog tool Stripe
    let agent_b = vcx.update(|w, _| w.find_by_label("Atlas").bounds());
    vcx.simulate_click(agent_b.center(), Modifiers::none());
    vcx.refresh().expect("reopen add pill");
    let pill_b = vcx.update(|w, _| w.find_by_label("Add").bounds());
    vcx.simulate_click(pill_b.center(), Modifiers::none());
    vcx.refresh().expect("reopen add panel");

    let stripe_b = vcx.update(|w, _| w.find_by_label("Add tool Stripe").bounds());
    vcx.simulate_click(stripe_b.center(), Modifiers::none());
    vcx.refresh().expect("after connect stripe");
    assert_eq!(logs.added_tools.borrow().as_slice(), &["stripe"]);
}

#[gpui_kit::test]
fn escape_and_outside_click_close_open_popover(cx: &mut TestAppContext) {
    let (_logs, vcx) = mount_graph(cx, sample_memories(), sample_tools(), vec![]);

    // Open memory details -> Escape closes it
    let mem_b = vcx.update(|w, _| {
        w.find_by_label("Checkout API requires idempotency keys")
            .bounds()
    });
    vcx.simulate_click(mem_b.center(), Modifiers::none());
    vcx.refresh().expect("open memory");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 1);

    vcx.simulate_keystrokes("escape");
    vcx.refresh().expect("after escape");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 0);

    // Reopen -> click blank middle of header bar inside root closes it
    vcx.simulate_click(mem_b.center(), Modifiers::none());
    vcx.refresh().expect("reopen memory");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 1);

    vcx.simulate_click(point(px(400.), px(24.)), Modifiers::none());
    vcx.refresh().expect("after outside click");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 0);
}

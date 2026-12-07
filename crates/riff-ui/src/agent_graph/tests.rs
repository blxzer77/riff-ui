use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::style::Look;
use super::{
    AgentGraph, AgentGraphPin, GraphCall, GraphCallStatus, GraphEdge, GraphNode, GraphNodeIcon,
    GraphNodeKind, GraphNodeStatus, collect_edge_keys, default_stage_height, edge_stroke_width,
    format_cost, node_size, place_two_orbit, route_edges,
};
use crate::paint::hex;
use crate::theme::{RiffTheme, ThemeMode};

const FIXED_NOW: i64 = 1_700_000_000_000;

#[test]
fn node_sizes_and_default_stage_height_match_spec() {
    assert_eq!(node_size(GraphNodeKind::Agent, true, false), 56.0);
    assert_eq!(node_size(GraphNodeKind::Agent, false, false), 46.0);
    assert_eq!(node_size(GraphNodeKind::Tool, false, false), 34.0);
    assert_eq!(node_size(GraphNodeKind::User, false, false), 34.0);

    assert_eq!(node_size(GraphNodeKind::Agent, true, true), 42.0);
    assert_eq!(node_size(GraphNodeKind::Agent, false, true), 34.0);
    assert_eq!(node_size(GraphNodeKind::Tool, false, true), 28.0);
    assert_eq!(node_size(GraphNodeKind::User, false, true), 28.0);

    // Wide: clamp(720 * 0.6 = 432, 360, 520) + 32 = 464
    assert_eq!(default_stage_height(720.0), 464.0);
    // Narrow: clamp(400 * 1.7 = 680, 380, 640) + 32 = 672
    assert_eq!(default_stage_height(400.0), 672.0);
}

#[test]
fn two_orbit_placement_centers_lead_and_routes_edges() {
    let nodes = vec![
        GraphNode::agent("lead", "Orchestrator").lead(true),
        GraphNode::agent("res", "Researcher"),
        GraphNode::agent("code", "Coder"),
        GraphNode::tool("gh", "GitHub"),
        GraphNode::tool("docs", "Notion"),
        GraphNode::user("you", "You"),
    ];
    let edges = vec![
        GraphEdge::new("lead", "res"),
        GraphEdge::new("lead", "code"),
        GraphEdge::new("res", "docs"),
        GraphEdge::new("code", "gh"),
        GraphEdge::new("lead", "you"),
    ];
    let keys = collect_edge_keys(&nodes, &edges, &[]);
    let layout = place_two_orbit(&nodes, &keys, 712.0, 440.0);

    let lead = &layout.nodes["lead"];
    assert_eq!(lead.ring, 0);
    assert!((lead.x - 356.0).abs() < 0.01);
    assert!((lead.y - 220.0).abs() < 0.01);

    assert_eq!(layout.nodes["res"].ring, 1);
    assert_eq!(layout.nodes["code"].ring, 1);
    assert_eq!(layout.nodes["gh"].ring, 2);
    assert_eq!(layout.nodes["docs"].ring, 2);
    assert_eq!(layout.nodes["you"].ring, 2);

    let routed = route_edges(&keys, &layout, 8.0);
    assert_eq!(routed.len(), 5);
    for re in &routed {
        assert!(re.start.0.is_finite() && re.start.1.is_finite());
        assert!(re.end.0.is_finite() && re.end.1.is_finite());
    }
}

#[test]
fn edge_heat_width_and_cost_formatting_match_spec() {
    assert!((edge_stroke_width(0, 4) - 1.25).abs() < 1e-4);
    assert!((edge_stroke_width(4, 4) - 4.0).abs() < 1e-4);
    assert!((edge_stroke_width(1, 4) - (1.25 + 2.75 * 0.5)).abs() < 1e-4);

    assert_eq!(format_cost(0.0), "$0.00");
    assert_eq!(format_cost(0.003), "<$0.01");
    assert_eq!(format_cost(0.38), "$0.38");
}

#[test]
fn light_and_dark_tokens_match_spec() {
    let light = Look::resolve(&RiffTheme::new(ThemeMode::Light));
    assert_eq!(light.card, hex(0xffffff));
    assert_eq!(light.link, hex(0x83c7fe));
    assert_eq!(light.user_bg, hex(0x171717));
    assert_eq!(light.user_fg, hex(0xffffff));
    assert_eq!(light.warn, hex(0xe8b000));
    assert_eq!(light.danger, hex(0xf04438));

    let dark = Look::resolve(&RiffTheme::new(ThemeMode::Dark));
    assert_eq!(dark.card, hex(0x2a2a2e));
    assert_eq!(dark.user_bg, hex(0xededed));
    assert_eq!(dark.user_fg, hex(0x141416));
    assert_eq!(dark.warn, hex(0xe6c24d));
    assert_eq!(dark.danger, hex(0xff6b5f));
}

struct InteractiveHost {
    selected_log: Rc<RefCell<Vec<Option<String>>>>,
}

impl Render for InteractiveHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.selected_log.clone();
        let nodes = vec![
            GraphNode::agent("orch", "Orchestrator")
                .lead(true)
                .status(GraphNodeStatus::Working)
                .detail("Claude Sonnet")
                .doing("Coordinating release checks")
                .icon(GraphNodeIcon::Claude)
                .cost(0.14),
            GraphNode::agent("writer", "Writer")
                .status(GraphNodeStatus::Waiting)
                .detail("Needs approval")
                .doing("Waiting for launch copy sign-off")
                .icon(GraphNodeIcon::Gemini)
                .cost(0.06),
            GraphNode::agent("coder", "Coder")
                .status(GraphNodeStatus::Error)
                .detail("Webhook test")
                .icon(GraphNodeIcon::OpenAi)
                .cost(0.09),
            GraphNode::tool("gh", "GitHub").icon(GraphNodeIcon::GitHub),
            GraphNode::tool("notion", "Notion").icon(GraphNodeIcon::Notion),
            GraphNode::user("you", "You"),
        ];
        let edges = vec![
            GraphEdge::new("orch", "writer"),
            GraphEdge::new("orch", "coder"),
            GraphEdge::new("writer", "notion"),
            GraphEdge::new("writer", "you"),
            GraphEdge::new("coder", "gh"),
        ];
        let calls = vec![
            GraphCall::new(
                "c1",
                "orch",
                "writer",
                "draft_release_notes",
                FIXED_NOW - 2_000,
            )
            .duration_ms(840),
            GraphCall::new("c2", "writer", "notion", "fetch_brief", FIXED_NOW - 4_000)
                .duration_ms(320),
            GraphCall::new("c3", "writer", "you", "request_approval", FIXED_NOW - 1_500)
                .status(GraphCallStatus::Running),
            GraphCall::new("c4", "coder", "gh", "run_ci_checks", FIXED_NOW - 3_000)
                .status(GraphCallStatus::Error),
        ];

        div().p(px(16.)).child(
            AgentGraph::new("agg-test", nodes)
                .title("Release network")
                .edges(edges)
                .calls(calls)
                .now_ms(FIXED_NOW)
                .w(px(720.))
                .height(px(420.))
                .pin(AgentGraphPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_select(move |node, _, _| {
                    log.borrow_mut().push(node.map(|n| n.id.to_string()));
                }),
        )
    }
}

#[gpui_kit::test]
fn node_click_alert_chip_escape_and_close_button_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let selected_log = Rc::new(RefCell::new(Vec::new()));
    let log_cl = selected_log.clone();

    let (_view, vcx) = cx.add_window_view(move |_, _| InteractiveHost {
        selected_log: log_cl,
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // 1. Click Orchestrator node -> opens detail dialog
    let orch_b = vcx.update(|w, _| w.find_by_label("Orchestrator").bounds());
    vcx.simulate_click(orch_b.center(), Modifiers::none());
    vcx.refresh().expect("after node click");
    assert_eq!(selected_log.borrow().as_slice(), &[Some("orch".to_owned())]);
    let _dialog_b = vcx.update(|w, _| w.find_by_label("Orchestrator details").bounds());

    // 2. Click close button -> dismisses detail dialog
    let close_b = vcx.update(|w, _| w.find_by_label("Close details").bounds());
    vcx.simulate_click(close_b.center(), Modifiers::none());
    vcx.refresh().expect("after close click");
    assert_eq!(
        selected_log.borrow().as_slice(),
        &[Some("orch".to_owned()), None]
    );

    // 3. Click header alert chip ("Writer needs you") -> opens Writer details
    let chip_b = vcx.update(|w, _| w.find_by_label("Writer needs you").bounds());
    vcx.simulate_click(chip_b.center(), Modifiers::none());
    vcx.refresh().expect("after chip click");
    assert_eq!(
        selected_log.borrow().as_slice(),
        &[Some("orch".to_owned()), None, Some("writer".to_owned())]
    );
    let _writer_dialog = vcx.update(|w, _| w.find_by_label("Writer details").bounds());

    // 4. Escape closes detail dialog
    vcx.simulate_keystrokes("escape");
    vcx.refresh().expect("after escape");
    assert_eq!(
        selected_log.borrow().as_slice(),
        &[
            Some("orch".to_owned()),
            None,
            Some("writer".to_owned()),
            None
        ]
    );
}

#[gpui_kit::test]
fn outside_click_on_stage_dismisses_detail_dialog(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let selected_log = Rc::new(RefCell::new(Vec::new()));
    let log_cl = selected_log.clone();

    let (_view, vcx) = cx.add_window_view(move |_, _| InteractiveHost {
        selected_log: log_cl,
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Open Coder via its error alert chip
    let chip_b = vcx.update(|w, _| w.find_by_label("Coder failed").bounds());
    vcx.simulate_click(chip_b.center(), Modifiers::none());
    vcx.refresh().expect("after chip click");
    assert_eq!(
        selected_log.borrow().as_slice(),
        &[Some("coder".to_owned())]
    );

    // Click empty corner of stage backdrop guaranteed outside the open detail card
    let (root_b, detail_b) = vcx.update(|w, _| {
        (
            w.find_by_label("Release network").bounds(),
            w.find_by_label("Coder details").bounds(),
        )
    });
    let empty_pt = if detail_b.left() > root_b.left() + px(80.) {
        point(root_b.left() + px(16.), root_b.bottom() - px(60.))
    } else {
        point(root_b.right() - px(16.), root_b.bottom() - px(60.))
    };
    assert!(
        !detail_b.contains(&empty_pt),
        "test point {empty_pt:?} should lie outside detail card {detail_b:?}"
    );
    vcx.simulate_click(empty_pt, Modifiers::none());
    vcx.refresh().expect("after outside click");
    assert_eq!(
        selected_log.borrow().as_slice(),
        &[Some("coder".to_owned()), None]
    );
}

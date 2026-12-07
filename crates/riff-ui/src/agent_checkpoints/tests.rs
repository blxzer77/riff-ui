use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, SharedString, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    test::TestQueryExt as _,
};

use super::style::tool_icon_image;
use super::{
    AgentCheckpoints, Checkpoint, CheckpointStatus, CheckpointToolIcon, compute_live_rows,
    format_cost, format_time, gutter_width, layout_lanes, plural,
};

#[test]
fn layout_lanes_assigns_branches_and_attempts_and_reuses_free_lanes() {
    let cps = vec![
        Checkpoint::new("c1", "Step 1"),
        Checkpoint::new("c2", "Step 2").parent("c1"),
        Checkpoint::new("c3", "Failed branch")
            .parent("c2")
            .status(CheckpointStatus::Failed),
        Checkpoint::new("c4", "Retry from c2").parent("c2"),
        Checkpoint::new("c5", "Continue retry").parent("c4"),
        Checkpoint::new("c6", "Second branch from c4").parent("c4"),
    ];

    let layout = layout_lanes(&cps);
    assert_eq!(layout.num_lanes, 2);
    assert_eq!(layout.attempts, 3);
    assert_eq!(layout.nodes[0].lane, 0);
    assert_eq!(layout.nodes[0].attempt, None);
    assert_eq!(layout.nodes[1].lane, 0);
    assert_eq!(layout.nodes[2].lane, 0);
    assert_eq!(layout.nodes[2].from, Some(1));
    // c4 branches from c2 while lane 0 is busy through row 2 -> lane 1, Attempt 2
    assert_eq!(layout.nodes[3].lane, 1);
    assert_eq!(layout.nodes[3].from, Some(1));
    assert_eq!(layout.nodes[3].from_lane, Some(0));
    assert_eq!(layout.nodes[3].attempt, Some(2));
    // c5 continues c4 on lane 1
    assert_eq!(layout.nodes[4].lane, 1);
    assert_eq!(layout.nodes[4].attempt, None);
    // c6 branches from c4 (row 3): lane 0 ended at row 2 < 3, so lane 0 is reused!
    assert_eq!(layout.nodes[5].lane, 0);
    assert_eq!(layout.nodes[5].from, Some(3));
    assert_eq!(layout.nodes[5].from_lane, Some(1));
    assert_eq!(layout.nodes[5].attempt, Some(3));

    assert_eq!(gutter_width(1), 38.0);
    assert_eq!(gutter_width(2), 52.0);
}

#[test]
fn live_rows_walks_back_from_head() {
    let cps = vec![
        Checkpoint::new("c1", "Root"),
        Checkpoint::new("c2", "Branch point").parent("c1"),
        Checkpoint::new("c3", "Dead end").parent("c2"),
        Checkpoint::new("c4", "Live branch").parent("c2"),
        Checkpoint::new("c5", "Head").parent("c4"),
    ];
    let layout = layout_lanes(&cps);
    let (head, live) = compute_live_rows(&layout.nodes, None);
    assert_eq!(head, Some(4));
    assert!(live.contains(&0));
    assert!(live.contains(&1));
    assert!(!live.contains(&2));
    assert!(live.contains(&3));
    assert!(live.contains(&4));

    let explicit = SharedString::from("c3");
    let (head2, live2) = compute_live_rows(&layout.nodes, Some(&explicit));
    assert_eq!(head2, Some(2));
    assert!(live2.contains(&0));
    assert!(live2.contains(&1));
    assert!(live2.contains(&2));
    assert!(!live2.contains(&3));
}

#[test]
fn format_time_cost_and_plural_match_spec() {
    assert_eq!(format_time(0.0), "0:00");
    assert_eq!(format_time(-5000.0), "0:00");
    assert_eq!(format_time(65_400.0), "1:05");
    assert_eq!(format_time(3_661_000.0), "1:01:01");

    assert_eq!(format_cost(0.0), "$0.00");
    assert_eq!(format_cost(0.002), "<$0.01");
    assert_eq!(format_cost(-0.002), "-<$0.01");
    assert_eq!(format_cost(0.14), "$0.14");
    assert_eq!(format_cost(1234.5), "$1,234.50");

    assert_eq!(plural(0, "checkpoint"), "0 checkpoints");
    assert_eq!(plural(1, "checkpoint"), "1 checkpoint");
    assert_eq!(plural(3, "file"), "3 files");
}

#[test]
fn tool_icon_images_rasterize() {
    for icon in [
        CheckpointToolIcon::Slack,
        CheckpointToolIcon::GitHub,
        CheckpointToolIcon::Notion,
        CheckpointToolIcon::Figma,
        CheckpointToolIcon::Stripe,
    ] {
        for dark in [false, true] {
            let img = tool_icon_image(icon, dark);
            assert_eq!(img.frame_count(), 1);
        }
    }
}

fn press_key(vcx: &mut VisualTestContext, key: &str) {
    let ks = vcx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    vcx.simulate_event(KeyDownEvent {
        keystroke: ks.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke: ks });
    vcx.refresh().expect("redraw after key");
}

struct Host {
    rewound: Rc<RefCell<Vec<SharedString>>>,
    width: f32,
    empty: bool,
    pin_hover: Option<usize>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.rewound.clone();
        let cps = if self.empty {
            Vec::new()
        } else {
            vec![
                Checkpoint::new("c1", "Read Slack brief")
                    .icon(CheckpointToolIcon::Slack)
                    .at(0.0)
                    .files(1)
                    .cost(0.02),
                Checkpoint::new("c2", "Inspect auth module")
                    .icon(CheckpointToolIcon::GitHub)
                    .parent("c1")
                    .at(18_000.0)
                    .files(4)
                    .cost(0.05),
                Checkpoint::new("c3", "Patch token refresh")
                    .icon(CheckpointToolIcon::GitHub)
                    .parent("c2")
                    .status(CheckpointStatus::Failed)
                    .at(52_000.0)
                    .files(2)
                    .cost(0.09),
                Checkpoint::new("c4", "Verify Stripe webhook")
                    .icon(CheckpointToolIcon::Stripe)
                    .parent("c2")
                    .status(CheckpointStatus::Running)
                    .at(96_000.0)
                    .files(2)
                    .cost(0.08),
            ]
        };
        let mut ack = AgentCheckpoints::new("ack-test", cps)
            .task("Fix OAuth refresh")
            .width(px(self.width))
            .freeze_motion_at(Duration::ZERO)
            .on_rewind(move |cp, _, _| {
                log.borrow_mut().push(cp.id.clone());
            });
        if let Some(row) = self.pin_hover {
            ack = ack.pin_hover_row(row);
        }
        div().w(px(self.width)).p(px(8.)).child(ack)
    }
}

#[gpui_kit::test]
fn rewind_button_and_keyboard_navigation_trigger_on_rewind(cx: &mut TestAppContext) {
    let rewound: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let log = rewound.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        rewound: log,
        width: 580.0,
        empty: false,
        pin_hover: Some(1),
    });

    vcx.refresh().expect("initial draw");
    let btn_bounds = vcx.update(|w, _| w.find_by_label("Rewind to Inspect auth module").bounds());
    vcx.simulate_click(btn_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after rewind click");
    assert_eq!(rewound.borrow().as_slice(), &[SharedString::from("c2")]);

    // Click row 0 to focus it, then press Down -> focuses row 1 -> Enter rewinds c2,
    // then Home -> focuses row 0 -> Space rewinds c1.
    let row0 = vcx.update(|w, _| w.find_by_label("Read Slack brief").bounds());
    vcx.simulate_click(row0.center(), Modifiers::none());
    vcx.refresh().expect("focused row 0");
    press_key(vcx, "down");
    press_key(vcx, "enter");
    assert_eq!(
        rewound.borrow().as_slice(),
        &[SharedString::from("c2"), SharedString::from("c2")]
    );

    press_key(vcx, "home");
    press_key(vcx, "space");
    assert_eq!(
        rewound.borrow().as_slice(),
        &[
            SharedString::from("c2"),
            SharedString::from("c2"),
            SharedString::from("c1")
        ]
    );
}

#[gpui_kit::test]
fn empty_and_narrow_variants_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx_empty) = cx.add_window_view(|_, _| Host {
        rewound: Rc::new(RefCell::new(Vec::new())),
        width: 580.0,
        empty: true,
        pin_hover: None,
    });
    vcx_empty.refresh().expect("empty draws");

    let (_, vcx_narrow) = cx.add_window_view(|_, _| Host {
        rewound: Rc::new(RefCell::new(Vec::new())),
        width: 380.0,
        empty: false,
        pin_hover: None,
    });
    vcx_narrow.refresh().expect("narrow draws");
}

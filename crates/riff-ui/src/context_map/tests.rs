use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px,
};

use super::style::{Rect, layout_treemap};
use super::*;

#[test]
fn token_formatting_and_fill_levels_match_spec() {
    assert_eq!(format_tokens(0.0), "0");
    assert_eq!(format_tokens(420.0), "420");
    assert_eq!(format_tokens(1_000.0), "1k");
    assert_eq!(format_tokens(1_240.0), "1.2k");
    assert_eq!(format_tokens(18_400.0), "18.4k");
    assert_eq!(format_tokens(100_000.0), "100k");
    assert_eq!(format_tokens(128_000.0), "128k");
    assert_eq!(format_tokens(999_500.0), "1M");
    assert_eq!(format_tokens(1_200_000.0), "1.2M");
    assert_eq!(format_tokens(10_000_000.0), "10M");

    assert_eq!(classify_fill(0.50), FillLevel::Normal);
    assert_eq!(classify_fill(0.80), FillLevel::High);
    assert_eq!(classify_fill(0.94), FillLevel::High);
    assert_eq!(classify_fill(0.95), FillLevel::Full);
    assert_eq!(classify_fill(1.05), FillLevel::Full);
}

#[test]
fn binary_partition_treemap_preserves_area_and_splits_by_aspect() {
    let items = vec![
        (SharedString::from("a"), 50.0),
        (SharedString::from("b"), 30.0),
        (SharedString::from("c"), 20.0),
    ];
    let outer = Rect {
        x: 3.0,
        y: 3.0,
        w: 600.0,
        h: 274.0,
    };
    let map = layout_treemap(&items, outer);
    assert_eq!(map.len(), 3);

    // Wide container splits horizontally first: "a" takes left 50% (w = 300)
    let ra = map["a"];
    assert!((ra.x - 3.0).abs() < 1e-3);
    assert!((ra.w - 300.0).abs() < 1e-3);
    assert!((ra.h - 274.0).abs() < 1e-3);

    // Remaining right half is 300x274 (still w >= h), so b and c split horizontally
    let rb = map["b"];
    let rc = map["c"];
    assert!((rb.w - 180.0).abs() < 1e-3);
    assert!((rc.w - 120.0).abs() < 1e-3);

    let total_area: f32 = map.values().map(|r| r.w * r.h).sum();
    assert!((total_area - 600.0 * 274.0).abs() < 1e-1);

    // Tall container splits vertically
    let tall = layout_treemap(
        &[
            (SharedString::from("top"), 25.0),
            (SharedString::from("bot"), 75.0),
        ],
        Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 200.0,
        },
    );
    assert!((tall["top"].h - 50.0).abs() < 1e-3);
    assert!((tall["bot"].h - 150.0).abs() < 1e-3);
}

fn sample_after_blocks() -> Vec<ContextBlock> {
    vec![
        ContextBlock::new("sys", "System", ContextKind::System, 8_200.0)
            .detail("Core persona and safety policies"),
        ContextBlock::new("tools", "Tool schemas", ContextKind::Tools, 14_000.0).items([
            ContextBlockItem::new("read_file"),
            ContextBlockItem::new("run_tests"),
        ]),
        ContextBlock::new("sum-1", "Earlier session", ContextKind::Summary, 9_500.0)
            .detail("Compacted 6 prior turns and tool logs"),
        ContextBlock::new("chat", "Recent chat", ContextKind::Chat, 16_800.0),
    ]
}

fn sample_compaction() -> ContextCompaction {
    ContextCompaction::new([
        ContextBlock::new("sys", "System", ContextKind::System, 8_200.0),
        ContextBlock::new("tools", "Tool schemas", ContextKind::Tools, 14_000.0),
        ContextBlock::new("old-chat", "Turns 1–14", ContextKind::Chat, 54_000.0),
        ContextBlock::new("old-res", "Test logs", ContextKind::Result, 42_000.0),
        ContextBlock::new("stale-file", "legacy.sql", ContextKind::File, 28_000.0),
    ])
    .summarized(["old-chat", "old-res"])
    .dropped(["stale-file"])
    .summary("sum-1")
}

#[gpui_kit::test]
fn interactive_view_toggle_and_block_pinning_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let views: Rc<RefCell<Vec<ContextView>>> = Rc::new(RefCell::new(Vec::new()));
    let selected: Rc<RefCell<Vec<Option<String>>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        views: Rc<RefCell<Vec<ContextView>>>,
        selected: Rc<RefCell<Vec<Option<String>>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let views = self.views.clone();
            let selected = self.selected.clone();
            div().w(px(680.)).p(px(16.)).child(
                ContextMap::new("cm-test", sample_after_blocks(), 200_000.0)
                    .width(px(640.))
                    .model("Claude Sonnet 4.5")
                    .compaction(Some(sample_compaction()))
                    .on_view_change(move |v, _, _| {
                        views.borrow_mut().push(v);
                    })
                    .on_select(move |blk, _, _| {
                        selected.borrow_mut().push(blk.map(|b| b.id.to_string()));
                    }),
            )
        }
    }

    let v_c = views.clone();
    let s_c = selected.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        views: v_c,
        selected: s_c,
    });

    vcx.refresh().expect("initial draw");

    // Click block tile "Recent chat (16.8k)" to pin, click again to unpin
    let tile_bounds = vcx.update(|w, _| w.find_by_label("Recent chat (16.8k)").bounds());
    vcx.simulate_click(tile_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after pin");

    let tile_bounds_2 = vcx.update(|w, _| w.find_by_label("Recent chat (16.8k)").bounds());
    vcx.simulate_click(tile_bounds_2.center(), Modifiers::none());
    vcx.refresh().expect("after unpin");

    assert_eq!(*selected.borrow(), vec![Some("chat".to_owned()), None]);

    // Switch to Before view
    let before_btn = vcx.update(|w, _| w.find_by_label("Before").bounds());
    vcx.simulate_click(before_btn.center(), Modifiers::none());
    vcx.refresh().expect("after switching to Before");

    assert_eq!(*views.borrow(), vec![ContextView::Before]);
    // Verify dropped block from Before view is now rendered
    let dropped_bounds = vcx.update(|w, _| w.find_by_label("legacy.sql (28k)").bounds());
    assert!(dropped_bounds.size.width > px(10.));
}

#[gpui_kit::test]
fn interactive_agent_switcher_and_narrow_compacting_render(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let switched: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        switched: Rc<RefCell<Vec<String>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let switched = self.switched.clone();
            div().w(px(500.)).p(px(16.)).child(
                ContextMap::new("cm-ag", sample_after_blocks(), 200_000.0)
                    .width(px(420.))
                    .agents([
                        ContextAgent::new("planner", "Planner")
                            .model("Claude Opus 4.5")
                            .limit(200_000.0),
                        ContextAgent::new("coder", "Code Worker")
                            .model("Claude Sonnet 4.5")
                            .limit(128_000.0),
                    ])
                    .compaction(None)
                    .status("Compacting")
                    .pin(ContextMapPin {
                        freeze: Some(Duration::from_millis(200)),
                        ..Default::default()
                    })
                    .on_agent_change(move |id, _, _| {
                        switched.borrow_mut().push(id.to_owned());
                    }),
            )
        }
    }

    let sw_c = switched.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host { switched: sw_c });

    vcx.refresh().expect("initial draw");

    let trigger = vcx.update(|w, _| w.find_by_label("Switch agent: Planner").bounds());
    vcx.simulate_click(trigger.center(), Modifiers::none());
    vcx.refresh().expect("menu open");

    let opt = vcx.update(|w, _| w.find_by_label("Code Worker").bounds());
    vcx.simulate_click(opt.center(), Modifiers::none());
    vcx.refresh().expect("after pick");

    assert_eq!(*switched.borrow(), vec!["coder".to_owned()]);
}

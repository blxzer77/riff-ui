use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, px,
};

use super::*;

fn sample_trace() -> TraceSpan {
    TraceSpan::new("root", "Release planner", TraceSpanKind::Agent, 0.0)
        .end(14_200.0)
        .input("Prepare Q4 release notes and verify staging API")
        .output("Drafted release notes and flagged 1 preview timeout")
        .children([
            TraceSpan::new("research", "Researcher", TraceSpanKind::Subagent, 400.0)
                .end(6_800.0)
                .detail("3 spans")
                .children([
                    TraceSpan::new("plan-llm", "Plan queries", TraceSpanKind::Llm, 500.0)
                        .end(2_400.0)
                        .model("sonnet-4.5")
                        .cost(0.018)
                        .tokens(1_840, 420),
                    TraceSpan::new("fetch-prs", "GitHub PRs", TraceSpanKind::Tool, 2_500.0)
                        .end(6_600.0)
                        .detail("42 merged")
                        .cost(0.002),
                ]),
            TraceSpan::new(
                "synth-llm",
                "Draft release notes",
                TraceSpanKind::Llm,
                7_000.0,
            )
            .end(12_800.0)
            .model("opus-4.5")
            .cost(0.094)
            .tokens(4_210, 1_360)
            .input("Summarize 42 merged PRs into New, Improved, Fixed")
            .output("Generated structured release notes for v2.14"),
            TraceSpan::new("smoke-tool", "Staging smoke", TraceSpanKind::Tool, 12_900.0)
                .end(14_100.0)
                .detail("POST /health")
                .error("504 Gateway Timeout on preview host"),
        ])
}

#[test]
fn formatters_scale_and_stats_match_spec() {
    assert_eq!(format_trace_cost(0.0), "$0");
    assert_eq!(format_trace_cost(0.0004), "<$0.001");
    assert_eq!(format_trace_cost(0.002), "$0.002");
    assert_eq!(format_trace_cost(0.114), "$0.11");
    assert_eq!(format_trace_cost(14.6), "$15");

    assert_eq!(format_trace_duration(420.0), "420ms");
    assert_eq!(format_trace_duration(2_400.0), "2.4s");
    assert_eq!(format_trace_duration(14_200.0), "14s");
    assert_eq!(format_trace_duration(74_000.0), "1m 14s");

    assert_eq!(format_axis_tick(0.0), "0s");
    assert_eq!(format_axis_tick(5_000.0), "5s");
    assert_eq!(format_axis_tick(60_000.0), "1m");
    assert_eq!(format_axis_tick(90_000.0), "1m 30s");

    assert_eq!(format_compact_tokens(850), "850");
    assert_eq!(format_compact_tokens(7_830), "7.8k");
    assert_eq!(format_compact_tokens(28_400), "28k");
    assert_eq!(format_compact_tokens(1_450_000), "1.5M");

    // 14_200 * 1.2 = 17_040 -> step 5_000, range 20_000
    let (range, step) = compute_timeline_scale(14_200.0, 5_000.0);
    assert_eq!(step, 5_000.0);
    assert_eq!(range, 20_000.0);

    let root = sample_trace();
    let stats = compute_trace_stats(&root, 14_200.0);
    assert_eq!(stats.llm_calls, 2);
    assert_eq!(stats.tool_calls, 2);
    assert_eq!(stats.errors, 1);
    assert_eq!(stats.tokens, 1_840 + 420 + 4_210 + 1_360);
    assert_eq!(stats.slowest_id.as_deref(), Some("synth-llm"));
    assert!(!stats.any_running);

    let marks = collect_folded_marks(&root.children[0], 0.0, 14_200.0);
    assert_eq!(marks.len(), 2);
}

#[gpui_kit::test]
fn fold_and_open_details_popover_work_interactively(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    let collapsed_log: Rc<RefCell<Vec<Vec<String>>>> = Rc::new(RefCell::new(Vec::new()));
    let open_log: Rc<RefCell<Vec<Option<String>>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        collapsed: Rc<RefCell<Vec<Vec<String>>>>,
        opened: Rc<RefCell<Vec<Option<String>>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let c_log = self.collapsed.clone();
            let o_log = self.opened.clone();
            div().w(px(720.)).p(px(12.)).child(
                TraceWaterfall::new("trw-test", sample_trace())
                    .width(px(720.))
                    .pin(TraceWaterfallPin {
                        freeze: Some(Duration::ZERO),
                    })
                    .on_collapsed_change(move |ids, _, _| {
                        c_log
                            .borrow_mut()
                            .push(ids.iter().map(|s| s.to_string()).collect());
                    })
                    .on_open_change(move |id, _, _| {
                        o_log.borrow_mut().push(id.map(|s| s.to_string()));
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        collapsed: collapsed_log.clone(),
        opened: open_log.clone(),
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

    // 2. Click "Draft release notes" row to open details popover
    let row_b = vcx.update(|w, _| w.find_by_label("Draft release notes").bounds());
    vcx.simulate_click(row_b.center(), Modifiers::none());
    vcx.refresh().expect("after open details");
    assert_eq!(
        open_log.borrow().last().unwrap().as_deref(),
        Some("synth-llm")
    );

    // 3. Close popover via close button
    let close_b = vcx.update(|w, _| w.find_by_label("Close details").bounds());
    vcx.simulate_click(close_b.center(), Modifiers::none());
    vcx.refresh().expect("after close details");
    assert_eq!(open_log.borrow().last().unwrap(), &None);
}

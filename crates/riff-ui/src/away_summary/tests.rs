use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px, test::TestQueryExt as _,
};

use super::{
    AwayItem, AwayItemKind, AwaySummary, AwaySummaryLabels, AwayTimeStyle, format_clock,
    format_duration, sort_stable,
};

#[test]
fn format_duration_and_clock_match_spec() {
    assert_eq!(format_duration(-1000), "a moment");
    assert_eq!(format_duration(30_000), "a moment");
    assert_eq!(format_duration(60_000), "1m");
    assert_eq!(format_duration(45 * 60_000), "45m");
    assert_eq!(format_duration(120 * 60_000), "2h");
    assert_eq!(format_duration(8_040_000), "2h 14m");
    assert_eq!(format_duration(24 * 60 * 60_000), "1d");
    assert_eq!(format_duration(27 * 60 * 60_000), "1d 3h");

    // 2025-11-13 09:40:00 UTC -> 9:40 AM
    assert_eq!(format_clock((9 * 60 + 40) * 60_000), "9:40 AM");
    assert_eq!(format_clock(0), "12:00 AM");
    assert_eq!(format_clock(12 * 60 * 60_000), "12:00 PM");
    assert_eq!(format_clock((15 * 60 + 5) * 60_000), "3:05 PM");
}

#[test]
fn stable_ordering_prioritizes_kinds_and_preserves_row_on_update() {
    let mut seen = HashMap::new();
    let mut seq = 0usize;

    let mut items = vec![
        AwayItem::new("d1", "Done item", AwayItemKind::Done),
        AwayItem::new("f1", "Failed item", AwayItemKind::Failed),
        AwayItem::new("n1", "Needs you item", AwayItemKind::NeedsYou),
    ];

    let order1 = sort_stable(&items, &mut seen, &mut seq);
    // Initial sort: NeedsYou (2), Failed (1), Done (0)
    assert_eq!(order1, vec![2, 1, 0]);

    // Update n1 in-place from NeedsYou -> Done: row order stays unchanged!
    items[2].kind = AwayItemKind::Done;
    let order2 = sort_stable(&items, &mut seen, &mut seq);
    assert_eq!(order2, vec![2, 1, 0]);
}

#[test]
fn default_labels_pluralization_matches_verbatim() {
    let l = AwaySummaryLabels::default();
    assert_eq!(l.title.as_ref(), "While you were away");
    assert_eq!(l.format_since("9:40 AM"), "since 9:40 AM");
    assert_eq!(l.format_needs_you(1), "1 needs you");
    assert_eq!(l.format_needs_you(2), "2 need you");
    assert_eq!(l.format_failed(1), "1 failed");
    assert_eq!(l.format_done(5), "5 done");
    assert_eq!(l.format_show_more(3), "Show 3 more");
    assert_eq!(l.show_less.as_ref(), "Show less");
    assert_eq!(l.got_it.as_ref(), "Got it");
    assert_eq!(
        l.format_collapsed("2h 14m", 1),
        "You were away 2h 14m · 1 update"
    );
    assert_eq!(
        l.format_collapsed("2h 14m", 8),
        "You were away 2h 14m · 8 updates"
    );
    assert_eq!(l.empty.as_ref(), "Nothing happened while you were away");
}

const NOW: i64 = 1_763_038_800_000;
const SINCE: i64 = NOW - 8_040_000;

struct Host {
    actions_log: Rc<RefCell<Vec<SharedString>>>,
    dismiss_count: Rc<RefCell<usize>>,
    collapsed_log: Rc<RefCell<Vec<bool>>>,
    width: f32,
    empty: bool,
    time_style: AwayTimeStyle,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let act_log = self.actions_log.clone();
        let dis_log = self.dismiss_count.clone();
        let col_log = self.collapsed_log.clone();
        let items = if self.empty {
            Vec::new()
        } else {
            vec![
                AwayItem::new("a1", "Approve vendor payout", AwayItemKind::NeedsYou)
                    .detail("$4,200 to Linear GmbH"),
                AwayItem::new("a2", "Confirm Q4 budget shift", AwayItemKind::NeedsYou)
                    .detail("Moves $8k to cloud spend"),
                AwayItem::new("a3", "Stripe webhook sync", AwayItemKind::Failed)
                    .detail("Timed out after 3 retries"),
                AwayItem::new("a4", "Published release notes", AwayItemKind::Done)
                    .detail("v2.14 sent to #releases"),
                AwayItem::new("a5", "Triaged 14 support tickets", AwayItemKind::Done),
                AwayItem::new("a6", "Updated CRM deal stages", AwayItemKind::Done),
                AwayItem::new("a7", "Archived stale feature flags", AwayItemKind::Done),
            ]
        };

        div().w(px(self.width)).p(px(8.)).child(
            AwaySummary::new("aw-test", SINCE, items)
                .now(NOW)
                .limit(5)
                .time_style(self.time_style)
                .width(px(self.width))
                .freeze_motion_at(Duration::ZERO)
                .on_action(move |item, _, _| {
                    act_log.borrow_mut().push(item.id.clone());
                })
                .on_dismiss(move |_, _| {
                    *dis_log.borrow_mut() += 1;
                })
                .on_collapsed_change(move |c, _, _| {
                    col_log.borrow_mut().push(c);
                }),
        )
    }
}

#[gpui_kit::test]
fn show_more_action_and_got_it_collapse_and_expand_roundtrip(cx: &mut TestAppContext) {
    let actions_log = Rc::new(RefCell::new(Vec::new()));
    let dismiss_count = Rc::new(RefCell::new(0usize));
    let collapsed_log = Rc::new(RefCell::new(Vec::new()));

    let a_c = actions_log.clone();
    let d_c = dismiss_count.clone();
    let c_c = collapsed_log.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        actions_log: a_c,
        dismiss_count: d_c,
        collapsed_log: c_c,
        width: 560.0,
        empty: false,
        time_style: AwayTimeStyle::Duration,
    });

    vcx.refresh().expect("initial draw");

    // Trigger action on NeedsYou row
    let decide_bounds = vcx.update(|w, _| w.find_by_label("Decide Approve vendor payout").bounds());
    vcx.simulate_click(decide_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after action");
    assert_eq!(actions_log.borrow().as_slice(), &[SharedString::from("a1")]);

    // Expand remaining 2 items via "Show 2 more" -> toggles to "Show less"
    let more_bounds = vcx.update(|w, _| w.find_by_label("Show 2 more").bounds());
    vcx.simulate_click(more_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after show more");
    let less_bounds = vcx.update(|w, _| w.find_by_label("Show less").bounds());
    vcx.simulate_click(less_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after show less");

    // Click "Got it" -> collapses into divider and calls on_dismiss
    let got_it = vcx.update(|w, _| w.find_by_label("Got it").bounds());
    vcx.simulate_click(got_it.center(), Modifiers::none());
    vcx.refresh().expect("after got it");
    assert_eq!(*dismiss_count.borrow(), 1);
    assert_eq!(collapsed_log.borrow().as_slice(), &[true]);

    // Click collapsed divider -> re-expands card
    let div_btn = vcx.update(|w, _| w.find_by_label("You were away 2h 14m · 7 updates").bounds());
    vcx.simulate_click(div_btn.center(), Modifiers::none());
    vcx.refresh().expect("after re-expand");
    assert_eq!(collapsed_log.borrow().as_slice(), &[true, false]);
}

#[gpui_kit::test]
fn empty_narrow_and_clock_style_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx_empty) = cx.add_window_view(|_, _| Host {
        actions_log: Rc::new(RefCell::new(Vec::new())),
        dismiss_count: Rc::new(RefCell::new(0)),
        collapsed_log: Rc::new(RefCell::new(Vec::new())),
        width: 560.0,
        empty: true,
        time_style: AwayTimeStyle::Duration,
    });
    vcx_empty.refresh().expect("empty draws");

    let (_, vcx_narrow) = cx.add_window_view(|_, _| Host {
        actions_log: Rc::new(RefCell::new(Vec::new())),
        dismiss_count: Rc::new(RefCell::new(0)),
        collapsed_log: Rc::new(RefCell::new(Vec::new())),
        width: 380.0,
        empty: false,
        time_style: AwayTimeStyle::Clock,
    });
    vcx_narrow.refresh().expect("narrow clock draws");
}

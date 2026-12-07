use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px,
};

use super::{
    AgentLedger, AgentLedgerPin, ChainFlag, LedgerEntry, LedgerIcon, build_dependents_map,
    chain_flags_for, collect_dependents, format_at, redo_ids_for, system_icon_image,
    system_initial, undo_ids_for,
};

#[test]
fn relative_time_and_dependency_graph_match_spec() {
    let now = 1_760_000_000_000i64; // Oct 9, 2025 UTC
    assert_eq!(format_at(now - 4_000, now), "just now");
    assert_eq!(format_at(now - 45_000, now), "45s ago");
    assert_eq!(format_at(now - 12 * 60_000, now), "12m ago");
    assert_eq!(format_at(now - 3 * 3_600_000, now), "3h ago");
    assert_eq!(format_at(now - 5 * 86_400_000, now), "5d ago");
    assert_eq!(format_at(now - 40 * 86_400_000, now), "Aug 30");
    assert_eq!(format_at(now - 400 * 86_400_000, now), "Sep 4, 2024");

    assert_eq!(system_initial("Stripe"), "S");
    assert_eq!(system_initial("---"), "·");

    let entries = vec![
        LedgerEntry::new("price", "Updated price", "Stripe", now - 1000),
        LedgerEntry::new("deals", "Updated deals", "HubSpot", now - 500).depends_on(["price"]),
        LedgerEntry::new("pr", "Opened PR", "GitHub", now - 400).depends_on(["price"]),
        LedgerEntry::new("notify", "Posted summary", "Slack", now - 300)
            .reversible(false)
            .depends_on(["price"]),
        LedgerEntry::new("deploy", "Deployed", "Vercel", now - 100).depends_on(["pr"]),
    ];
    let fwd = build_dependents_map(&entries);
    let deps = collect_dependents(&SharedString::from("price"), &fwd);
    assert_eq!(deps.len(), 4);
    assert!(deps.contains(&SharedString::from("deploy")));

    let undone = HashSet::new();
    let flags = chain_flags_for(&SharedString::from("price"), &entries, &fwd, &undone);
    assert_eq!(
        flags.get(&SharedString::from("deals")),
        Some(&ChainFlag::Also)
    );
    assert_eq!(
        flags.get(&SharedString::from("deploy")),
        Some(&ChainFlag::Also)
    );
    assert_eq!(
        flags.get(&SharedString::from("notify")),
        Some(&ChainFlag::Kept)
    );

    let to_undo = undo_ids_for(&SharedString::from("price"), &entries, &fwd, &undone);
    assert_eq!(to_undo.len(), 4);
    assert!(!to_undo.contains(&SharedString::from("notify")));

    let undone_after: HashSet<SharedString> = to_undo.into_iter().collect();
    let to_redo = redo_ids_for(&SharedString::from("price"), &fwd, &undone_after);
    assert_eq!(to_redo.len(), 4);

    for ic in [
        LedgerIcon::GitHub,
        LedgerIcon::Vercel,
        LedgerIcon::Stripe,
        LedgerIcon::Notion,
        LedgerIcon::HubSpot,
        LedgerIcon::Slack,
    ] {
        assert_eq!(system_icon_image(&ic, false, false).frame_count(), 1);
        assert_eq!(system_icon_image(&ic, true, true).frame_count(), 1);
    }
}

#[gpui_kit::test]
fn undo_and_redo_cascade_through_reversible_dependents(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let undone_log: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let redone_log: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let u_cb = undone_log.clone();
    let r_cb = redone_log.clone();

    struct Host {
        undone_log: Rc<RefCell<Vec<SharedString>>>,
        redone_log: Rc<RefCell<Vec<SharedString>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let now = 1_760_000_000_000i64;
            let u = self.undone_log.clone();
            let r = self.redone_log.clone();
            let entries = vec![
                LedgerEntry::new("deploy", "Deployed", "Vercel", now - 60_000)
                    .target("pricing-page")
                    .icon(LedgerIcon::Vercel)
                    .detail("Production build #418")
                    .depends_on(["pr"]),
                LedgerEntry::new("notify", "Posted summary", "Slack", now - 180_000)
                    .target("#revops")
                    .icon(LedgerIcon::Slack)
                    .detail("Sent to 24 channel members")
                    .reversible(false)
                    .depends_on(["price"]),
                LedgerEntry::new("pr", "Opened PR", "GitHub", now - 420_000)
                    .target("#842 Update tier limits")
                    .icon(LedgerIcon::GitHub)
                    .detail("3 files changed")
                    .depends_on(["price"]),
                LedgerEntry::new("deals", "Updated 14 deals", "HubSpot", now - 720_000)
                    .target("Enterprise Q4")
                    .icon(LedgerIcon::HubSpot)
                    .change("$29/mo", "$39/mo")
                    .depends_on(["price"]),
                LedgerEntry::new("price", "Updated price", "Stripe", now - 1_080_000)
                    .target("Pro plan")
                    .icon(LedgerIcon::Stripe)
                    .change("$29/mo", "$39/mo"),
            ];
            div().w(px(660.)).p(px(12.)).child(
                AgentLedger::new("ldg-test", entries)
                    .agent("Billing agent")
                    .now(now)
                    .point_at(Some("price"))
                    .width(px(640.))
                    .pin(AgentLedgerPin {
                        hovered_row: Some("price".into()),
                        hovered_undo: None,
                    })
                    .on_undo(move |ids, _, _| u.borrow_mut().extend(ids.iter().cloned()))
                    .on_redo(move |ids, _, _| r.borrow_mut().extend(ids.iter().cloned())),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        undone_log: u_cb,
        redone_log: r_cb,
    });
    vcx.refresh().expect("initial draw");

    // 1. Click "Undo Updated price" -> cascades to price, deals, pr, deploy (skips irreversible notify)
    let undo_b = vcx.update(|w, _| w.find_by_label("Undo Updated price").bounds());
    vcx.simulate_click(undo_b.center(), Modifiers::none());
    vcx.refresh().expect("after undo");
    assert_eq!(undone_log.borrow().len(), 4);
    assert!(!undone_log.borrow().contains(&SharedString::from("notify")));

    // 2. Row "price" is still pinned hovered, now exposing "Redo Updated price"
    let redo_b = vcx.update(|w, _| w.find_by_label("Redo Updated price").bounds());
    vcx.simulate_click(redo_b.center(), Modifiers::none());
    vcx.refresh().expect("after redo");
    assert_eq!(redone_log.borrow().len(), 4);
}

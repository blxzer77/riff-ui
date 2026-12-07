use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, SharedString, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::{
    DiffLineKind, DiffTok, ReviewCenter, ReviewDecisionKind, ReviewField, ReviewFile, ReviewFilter,
    ReviewFlag, ReviewItem, ReviewOrder, ReviewRisk, ReviewSource, ReviewStep, SlaTier,
    TextSegment, format_wait, matches_filter, parse_unified_diff, sla_tier, sort_queue_indices,
    split_flagged_spans, step_has_flag, tokenize_diff_line,
};

const NOW: i64 = 1_760_000_000_000;

#[test]
fn sort_queue_orders_by_risk_oldest_and_given_and_defers_skipped() {
    let items = vec![
        ReviewItem::new("low-old", "Low old", "Note", "A", NOW - 900_000).risk(ReviewRisk::Low),
        ReviewItem::new("high-new", "High new", "Refund", "B", NOW - 120_000)
            .risk(ReviewRisk::High),
        ReviewItem::new("high-old", "High old", "Code", "C", NOW - 600_000).risk(ReviewRisk::High),
        ReviewItem::new("med", "Medium", "Plan", "D", NOW - 300_000).risk(ReviewRisk::Medium),
    ];
    let decided = HashSet::new();

    let by_risk = sort_queue_indices(&items, &decided, &[], ReviewOrder::Risk);
    assert_eq!(by_risk, vec![2, 1, 3, 0]);

    let by_oldest = sort_queue_indices(&items, &decided, &[], ReviewOrder::Oldest);
    assert_eq!(by_oldest, vec![0, 2, 3, 1]);

    let by_given = sort_queue_indices(&items, &decided, &[], ReviewOrder::Given);
    assert_eq!(by_given, vec![0, 1, 2, 3]);

    // Skipping `high-old` moves it to the end
    let skipped = vec![SharedString::from("high-old")];
    let after_skip = sort_queue_indices(&items, &decided, &skipped, ReviewOrder::Risk);
    assert_eq!(after_skip, vec![1, 3, 0, 2]);
}

#[test]
fn filter_and_wait_and_sla_helpers_match_spec() {
    assert_eq!(format_wait(20_000), "<1m");
    assert_eq!(format_wait(720_000), "12m");
    assert_eq!(format_wait(7_200_000), "2h");
    assert_eq!(format_wait(172_800_000), "2d");

    let sla = 15 * 60 * 1000; // 15m
    assert_eq!(sla_tier(10 * 60 * 1000, sla), SlaTier::Normal);
    assert_eq!(sla_tier(12 * 60 * 1000, sla), SlaTier::Near);
    assert_eq!(sla_tier(15 * 60 * 1000, sla), SlaTier::Over);

    let unsure = ReviewItem::new("u", "Unsure", "Refund", "Billing", NOW)
        .risk(ReviewRisk::Medium)
        .confidence(0.62);
    assert!(matches_filter(&unsure, ReviewFilter::All, 0.7));
    assert!(!matches_filter(&unsure, ReviewFilter::HighRisk, 0.7));
    assert!(matches_filter(&unsure, ReviewFilter::Unsure, 0.7));
    assert!(!matches_filter(&unsure, ReviewFilter::Unsure, 0.5));
}

#[test]
fn unified_diff_and_syntax_and_flag_splitting_work() {
    let diff =
        " const retry = 3;\n-return fetch(url);\n+return fetchWithRetry(url, \"POST\"); // backoff";
    let rows = parse_unified_diff(diff, 42);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].kind, DiffLineKind::Context);
    assert_eq!(rows[0].line_no, Some(42));
    assert_eq!(rows[1].kind, DiffLineKind::Del);
    assert_eq!(rows[1].line_no, None);
    assert_eq!(rows[2].kind, DiffLineKind::Add);
    assert_eq!(rows[2].line_no, Some(43));

    let toks = tokenize_diff_line("return fetchWithRetry(url, \"POST\"); // backoff");
    assert!(toks.iter().any(|(k, s)| *k == DiffTok::Kw && s == "return"));
    assert!(
        toks.iter()
            .any(|(k, s)| *k == DiffTok::Fn && s == "fetchWithRetry")
    );
    assert!(
        toks.iter()
            .any(|(k, s)| *k == DiffTok::Str && s == "\"POST\"")
    );
    assert!(toks.iter().any(|(k, _)| *k == DiffTok::Com));

    let flags = vec![
        ReviewFlag::new("$480.00", "Above auto-refund threshold").source("Policy #14"),
        ReviewFlag::new("drop index", "Locks table briefly"),
    ];
    let segs = split_flagged_spans("Refund $480.00 to card.", &flags);
    assert_eq!(
        segs,
        vec![
            TextSegment::Plain("Refund "),
            TextSegment::Flagged {
                flag_idx: 0,
                text: "$480.00",
            },
            TextSegment::Plain(" to card."),
        ]
    );

    let step = ReviewStep::new("Run migration").detail("Will drop index on invoices");
    assert!(step_has_flag(&step, &flags));
    let clean_step = ReviewStep::new("Warm cache");
    assert!(!step_has_flag(&clean_step, &flags));
}

fn sample_items() -> Vec<ReviewItem> {
    vec![
        ReviewItem::new(
            "refund-1",
            "Issue $480.00 duplicate-charge refund",
            "Refund",
            "Billing agent",
            NOW - 16 * 60 * 1000,
        )
        .model("Claude Sonnet")
        .risk(ReviewRisk::High)
        .confidence(0.58)
        .reasoning("Exceeds the $250 automatic refund cap.")
        .fields([
            ReviewField::new("Customer", "Northwind Labs"),
            ReviewField::new("Amount", "$480.00"),
        ])
        .body("Hi Jonas, we spotted the duplicate charge and queued a full $480.00 refund.")
        .body_label("Customer reply")
        .flags([ReviewFlag::new(
            "$480.00",
            "Exceeds $250 self-serve limit; verify duplicate invoice ID.",
        )
        .source("Refund policy §3")])
        .sources([ReviewSource::new("Stripe charge ch_9a82")]),
        ReviewItem::new(
            "code-1",
            "Raise webhook timeout to 15s",
            "Code change",
            "Infra agent",
            NOW - 12 * 60 * 1000,
        )
        .model("GPT-5")
        .risk(ReviewRisk::High)
        .confidence(0.84)
        .files([ReviewFile::new("src/webhooks/dispatch.ts")
            .added(2)
            .removed(1)
            .start(41)
            .diff(" const url = target.endpoint;\n-const timeoutMs = 5000;\n+const timeoutMs = 15000; // EU slow path")]),
        ReviewItem::new(
            "plan-1",
            "Rotate staging webhook signing key",
            "Plan",
            "Security agent",
            NOW - 5 * 60 * 1000,
        )
        .model("Claude Opus")
        .risk(ReviewRisk::Medium)
        .confidence(0.64)
        .steps([
            ReviewStep::new("Generate new secret").tool("vault.create"),
            ReviewStep::new("Dual-sign webhooks for 24h")
                .tool("stripe.webhooks")
                .detail("Keep old secret active during rollout"),
        ]),
    ]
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

struct InteractiveHost {
    events: Rc<RefCell<Vec<String>>>,
}

impl Render for InteractiveHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let ev_app = self.events.clone();
        let ev_rej = self.events.clone();
        let ev_skip = self.events.clone();
        let ev_undo = self.events.clone();
        div().p(px(16.)).child(
            ReviewCenter::new("rc-test", sample_items())
                .title("Review queue")
                .now(NOW)
                .w(px(920.))
                .on_approve(move |item, edits, _, _| {
                    let tag = if edits.is_some() {
                        "edited"
                    } else {
                        "approved"
                    };
                    ev_app.borrow_mut().push(format!("{tag}:{}", item.id));
                })
                .on_reject(move |item, reason, _, _| {
                    ev_rej
                        .borrow_mut()
                        .push(format!("rejected:{}:{reason}", item.id));
                })
                .on_skip(move |item, _, _| {
                    ev_skip.borrow_mut().push(format!("skipped:{}", item.id));
                })
                .on_undo(move |dec, _, _| {
                    let k = match dec.kind {
                        ReviewDecisionKind::Approved => "approved",
                        ReviewDecisionKind::Edited => "edited",
                        ReviewDecisionKind::Rejected => "rejected",
                    };
                    ev_undo
                        .borrow_mut()
                        .push(format!("undo:{k}:{}", dec.item_id));
                }),
        )
    }
}

#[gpui_kit::test]
fn approve_reject_skip_and_undo_update_queue_and_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_view, vcx) = cx.add_window_view(|_, _| InteractiveHost {
        events: events.clone(),
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial draw");

    // Open flagged span tooltip by clicking it
    let flag_b = vcx.update(|w, _| {
        let matches = w.find_all_by_label("Flagged: $480.00");
        assert!(!matches.is_empty());
        matches[0].bounds()
    });
    vcx.simulate_click(flag_b.center(), Modifiers::none());
    vcx.refresh().expect("after flag click");

    // Skip first item (`refund-1`) -> selects `code-1`
    let skip_b = vcx.update(|w, _| w.find_by_label("Skip").bounds());
    vcx.simulate_click(skip_b.center(), Modifiers::none());
    vcx.refresh().expect("after skip");

    // Approve `code-1`
    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");

    // Click Reject then pick reason "Tone" on `plan-1`
    let reject_b = vcx.update(|w, _| w.find_by_label("Reject").bounds());
    vcx.simulate_click(reject_b.center(), Modifiers::none());
    vcx.refresh().expect("after reject mode");

    let tone_b = vcx.update(|w, _| w.find_by_label("Tone").bounds());
    vcx.simulate_click(tone_b.center(), Modifiers::none());
    vcx.refresh().expect("after reject reason");

    // Click Undo pill -> restores `plan-1`
    let undo_b = vcx.update(|w, _| w.find_by_label("Undo").bounds());
    vcx.simulate_click(undo_b.center(), Modifiers::none());
    vcx.refresh().expect("after undo");

    assert_eq!(
        events.borrow().as_slice(),
        &[
            "skipped:refund-1".to_owned(),
            "approved:code-1".to_owned(),
            "rejected:plan-1:Tone".to_owned(),
            "undo:rejected:plan-1".to_owned(),
        ]
    );
}

#[gpui_kit::test]
fn filter_pills_edit_mode_and_keyboard_shortcuts_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_view, vcx) = cx.add_window_view(|_, _| InteractiveHost {
        events: events.clone(),
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial draw");

    // Switch filter to Unsure -> only refund-1 & plan-1
    let unsure_b = vcx.update(|w, _| w.find_by_label("Unsure").bounds());
    vcx.simulate_click(unsure_b.center(), Modifiers::none());
    vcx.refresh().expect("after unsure filter");

    // Enter Edit mode on refund-1 and commit edits
    let edit_b = vcx.update(|w, _| w.find_by_label("Edit").bounds());
    vcx.simulate_click(edit_b.center(), Modifiers::none());
    vcx.refresh().expect("after edit");

    let save_b = vcx.update(|w, _| w.find_by_label("Approve with edits").bounds());
    vcx.simulate_click(save_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve with edits");

    // Focus root and test keyboard reject (`r` -> `1`) then undo (`z`)
    let row_b = vcx.update(|w, _| {
        w.find_by_label("Rotate staging webhook signing key")
            .bounds()
    });
    vcx.simulate_click(row_b.center(), Modifiers::none());
    vcx.refresh().expect("after select plan");
    press_key(vcx, "r");
    press_key(vcx, "1");
    press_key(vcx, "z");

    assert_eq!(
        events.borrow().as_slice(),
        &[
            "edited:refund-1".to_owned(),
            "rejected:plan-1:Wrong info".to_owned(),
            "undo:rejected:plan-1".to_owned(),
        ]
    );
}

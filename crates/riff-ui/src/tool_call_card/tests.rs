use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{
    JsonTokenKind, ToolCallCard, ToolCallCardPin, ToolCallGroup, ToolCallIcon, ToolCallStatus,
    format_ms, format_payload, resolve_open_on_error, summarize_group,
};

#[test]
fn format_ms_matches_live_and_final_ranges() {
    assert_eq!(format_ms(0.0, false), "1ms");
    assert_eq!(format_ms(0.0, true), "0.0s");
    assert_eq!(format_ms(420.0, false), "420ms");
    assert_eq!(format_ms(420.0, true), "0.4s");
    assert_eq!(format_ms(2450.0, false), "2.4s");
    assert_eq!(format_ms(65_000.0, false), "1m 05s");
    assert_eq!(format_ms(3_900_000.0, false), "1h 05m");
    assert_eq!(format_ms(97_200_000.0, false), "1d 3h");
}

#[test]
fn json_pretty_print_and_syntax_tokens_cover_all_kinds() {
    let raw = r#"{"tool":"refund","amount":48.5,"live":true,"cursor":null,"tags":["eu","vat"]}"#;
    let (formatted, lines, is_json) = format_payload(raw);
    assert!(is_json);
    assert!(formatted.contains("  \"tool\": \"refund\","));
    assert!(formatted.contains("  \"amount\": 48.5,"));

    let mut kinds = Vec::new();
    for line in &lines {
        for (range, kind) in &line.tokens {
            kinds.push((*kind, &line.text[range.clone()]));
        }
    }
    assert!(kinds.contains(&(JsonTokenKind::Key, "\"tool\"")));
    assert!(kinds.contains(&(JsonTokenKind::Str, "\"refund\"")));
    assert!(kinds.contains(&(JsonTokenKind::Num, "48.5")));
    assert!(kinds.contains(&(JsonTokenKind::Lit, "true")));
    assert!(kinds.contains(&(JsonTokenKind::Lit, "null")));

    let (plain_text, plain_lines, plain_is_json) = format_payload("SELECT * FROM invoices;");
    assert!(!plain_is_json);
    assert_eq!(plain_text, "SELECT * FROM invoices;");
    assert_eq!(plain_lines.len(), 1);
    assert!(plain_lines[0].tokens.is_empty());
}

#[test]
fn open_on_error_state_transitions_respect_manual_toggle() {
    // Transitioning Running -> Error auto-opens when uncontrolled & not manually toggled
    assert!(resolve_open_on_error(
        ToolCallStatus::Running,
        ToolCallStatus::Error,
        false,
        true,
        false,
        false,
    ));
    // Manual toggle suppresses auto-open
    assert!(!resolve_open_on_error(
        ToolCallStatus::Running,
        ToolCallStatus::Error,
        false,
        true,
        true,
        false,
    ));
    // Controlled open is never mutated internally
    assert!(!resolve_open_on_error(
        ToolCallStatus::Running,
        ToolCallStatus::Error,
        false,
        true,
        false,
        true,
    ));
    // open_on_error = false keeps card closed
    assert!(!resolve_open_on_error(
        ToolCallStatus::Running,
        ToolCallStatus::Error,
        false,
        false,
        false,
        false,
    ));
}

#[test]
fn group_summary_aggregates_counts_failures_running_and_duration() {
    let cards = vec![
        ToolCallCard::new("c1", "search")
            .icon(ToolCallIcon::Search)
            .duration(600.0),
        ToolCallCard::new("c2", "query")
            .icon(ToolCallIcon::Database)
            .status(ToolCallStatus::Error)
            .duration(800.0),
        ToolCallCard::new("c3", "read")
            .icon(ToolCallIcon::File)
            .duration(1000.0),
        ToolCallCard::new("c4", "mail")
            .icon(ToolCallIcon::Mail)
            .duration(400.0),
    ];
    let summary = summarize_group(&cards, None, None, None);
    assert_eq!(summary.title, "Used 4 tools");
    assert!(!summary.running);
    assert_eq!(summary.failed, 1);
    assert_eq!(summary.total_duration, Some(2800.0));
    assert_eq!(
        summary.stacked_icons,
        vec![
            ToolCallIcon::Database,
            ToolCallIcon::File,
            ToolCallIcon::Mail
        ]
    );

    let running_cards = vec![ToolCallCard::new("r1", "fetch").status(ToolCallStatus::Running)];
    let running_summary = summarize_group(&running_cards, None, None, None);
    assert!(running_summary.running);
    assert_eq!(running_summary.title, "Using tools\u{2026}");
    assert_eq!(running_summary.total_duration, None);
}

struct InteractiveHost {
    status: ToolCallStatus,
    controlled_open: Option<bool>,
    open_events: Rc<RefCell<Vec<bool>>>,
    retries: Rc<RefCell<usize>>,
}

impl Render for InteractiveHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let open_cb = self.open_events.clone();
        let retry_cb = self.retries.clone();

        let long_args = r#"{"line1":1,"line2":2,"line3":3,"line4":4,"line5":5,"line6":6,"line7":7,"line8":8,"line9":9,"line10":10,"line11":11,"line12":12}"#;

        let mut card = ToolCallCard::new("tcl-test", "send_webhook")
            .status(self.status)
            .summary("POST /v1/hooks")
            .icon(ToolCallIcon::Globe)
            .args(long_args)
            .error("HTTP 504 Gateway Timeout")
            .max_code_height(px(120.))
            .w(px(440.))
            .open_on_error(true)
            .pin(ToolCallCardPin {
                freeze: Some(Duration::ZERO),
                now_ms: None,
            })
            .on_open_change(move |open, _, _| open_cb.borrow_mut().push(open))
            .on_retry(move |_, _| *retry_cb.borrow_mut() += 1);

        if let Some(o) = self.controlled_open {
            card = card.open(o);
        }

        div().p(px(16.)).child(card)
    }
}

#[gpui_kit::test]
fn header_toggle_show_all_copy_and_retry_work(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let open_events = Rc::new(RefCell::new(Vec::new()));
    let retries = Rc::new(RefCell::new(0usize));

    let (_view, vcx) = cx.add_window_view(|_, _| InteractiveHost {
        status: ToolCallStatus::Error,
        controlled_open: None,
        open_events: open_events.clone(),
        retries: retries.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Starts open because status == Error && open_on_error == true
    let retry_b = vcx.update(|w, _| w.find_by_label("Retry").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry");
    assert_eq!(*retries.borrow(), 1);

    // Copy Arguments writes to clipboard and flips button label to Copied Arguments
    let copy_b = vcx.update(|w, _| w.find_by_label("Copy Arguments").bounds());
    vcx.simulate_click(copy_b.center(), Modifiers::none());
    vcx.refresh().expect("after copy");
    let _copied = vcx.update(|w, _| w.find_by_label("Copied Arguments").bounds());

    // Show all -> Show less toggle on capped JSON
    let more_b = vcx.update(|w, _| w.find_by_label("Show all Arguments").bounds());
    vcx.simulate_click(more_b.center(), Modifiers::none());
    vcx.refresh().expect("after show all");
    let less_b = vcx.update(|w, _| w.find_by_label("Show less Arguments").bounds());
    vcx.simulate_click(less_b.center(), Modifiers::none());
    vcx.refresh().expect("after show less");
    let _again = vcx.update(|w, _| w.find_by_label("Show all Arguments").bounds());

    // Header click closes card
    let head_b = vcx.update(|w, _| w.find_by_label("send_webhook (failed)").bounds());
    vcx.simulate_click(head_b.center(), Modifiers::none());
    vcx.refresh().expect("after collapse");
    assert_eq!(open_events.borrow().as_slice(), &[false]);
    assert!(vcx.update(|w, _| w.find_all_by_label("Retry").is_empty()));
}

#[gpui_kit::test]
fn controlled_open_and_open_on_error_auto_expand(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let open_events = Rc::new(RefCell::new(Vec::new()));
    let (view, vcx) = cx.add_window_view(|_, _| InteractiveHost {
        status: ToolCallStatus::Running,
        controlled_open: None,
        open_events: open_events.clone(),
        retries: Rc::new(RefCell::new(0)),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("running closed");
    assert!(vcx.update(|w, _| w.find_all_by_label("Retry").is_empty()));

    // Transition Running -> Error auto-opens the card
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.status = ToolCallStatus::Error;
            cx.notify();
        });
    });
    vcx.refresh().expect("auto opened on error");
    let _retry = vcx.update(|w, _| w.find_by_label("Retry").bounds());

    // Controlled mode reports desired state without changing internal open
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.controlled_open = Some(false);
            cx.notify();
        });
    });
    vcx.refresh().expect("controlled closed");
    let head_b = vcx.update(|w, _| w.find_by_label("send_webhook (failed)").bounds());
    vcx.simulate_click(head_b.center(), Modifiers::none());
    vcx.refresh().expect("after controlled click");
    assert_eq!(open_events.borrow().as_slice(), &[true]);
    assert!(vcx.update(|w, _| w.find_all_by_label("Retry").is_empty()));
}

struct GroupHost;

impl Render for GroupHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let cards = vec![
            ToolCallCard::new("g1", "search_docs")
                .icon(ToolCallIcon::Search)
                .duration(600.0)
                .pin(ToolCallCardPin {
                    freeze: Some(Duration::ZERO),
                    now_ms: None,
                }),
            ToolCallCard::new("g2", "query_ledger")
                .icon(ToolCallIcon::Database)
                .duration(1800.0)
                .pin(ToolCallCardPin {
                    freeze: Some(Duration::ZERO),
                    now_ms: None,
                }),
        ];
        div()
            .p(px(16.))
            .child(ToolCallGroup::new("tcl-group", cards).w(px(440.)))
    }
}

#[gpui_kit::test]
fn tool_call_group_expands_and_collapses_cards(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_view, vcx) = cx.add_window_view(|_, _| GroupHost);
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial collapsed group");

    assert!(vcx.update(|w, _| w.find_all_by_label("search_docs (success)").is_empty()));

    let head_b = vcx.update(|w, _| w.find_by_label("Used 2 tools").bounds());
    vcx.simulate_click(head_b.center(), Modifiers::none());
    vcx.refresh().expect("expanded group");
    let _child = vcx.update(|w, _| w.find_by_label("search_docs (success)").bounds());

    vcx.simulate_click(head_b.center(), Modifiers::none());
    vcx.refresh().expect("collapsed group again");
    assert!(vcx.update(|w, _| w.find_all_by_label("search_docs (success)").is_empty()));
}

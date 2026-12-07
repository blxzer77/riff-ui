use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::{DiffDecision, DiffSegment, InlineDiff, build_result_text, diff_words, myers_diff};

const DEMO_ORIG: &str = "Hi everyone, we are very excited to announce that the new dashboard is now available for all users. It loads a lot faster than before, and you can now export any report to CSV with just a single click. Let us know what you think!";
const DEMO_SUGG: &str = "Hi everyone, the new dashboard is now live for all users. It loads twice as fast, and you can now export any report to CSV in one click. Let us know what you think!";

fn reconstruct_both(segs: &[DiffSegment]) -> (String, String) {
    let mut orig = String::new();
    let mut sugg = String::new();
    for seg in segs {
        match seg {
            DiffSegment::Equal { text } => {
                orig.push_str(text.as_ref());
                sugg.push_str(text.as_ref());
            }
            DiffSegment::Change { remove, insert } => {
                orig.push_str(remove.as_ref());
                sugg.push_str(insert.as_ref());
            }
        }
    }
    (orig, sugg)
}

#[test]
fn diff_words_demo_produces_four_clean_changes() {
    let segs = diff_words(DEMO_ORIG, DEMO_SUGG);
    let changes: Vec<_> = segs
        .iter()
        .filter(|s| matches!(s, DiffSegment::Change { .. }))
        .collect();
    assert_eq!(changes.len(), 4);
    let (orig, sugg) = reconstruct_both(&segs);
    assert_eq!(orig, DEMO_ORIG);
    assert_eq!(sugg, DEMO_SUGG);
}

#[test]
fn diff_words_preserves_invariants_across_edge_cases() {
    let cases = [
        ("", ""),
        ("same text", "same text"),
        ("hello world", "hello"),
        ("hello", "hello world"),
        ("foo bar baz", "foo baz"),
        ("foo baz", "foo bar baz"),
        ("don't stop 🚀 now", "do not stop 🎉 today"),
        ("a b c d", "a x y d"),
    ];
    for (a, b) in cases {
        let segs = diff_words(a, b);
        let (ra, rb) = reconstruct_both(&segs);
        assert_eq!(ra, a, "original mismatch for ({a:?}, {b:?})");
        assert_eq!(rb, b, "suggested mismatch for ({a:?}, {b:?})");
    }
}

#[test]
fn myers_fallback_matches_inputs() {
    let ma = ["alpha", " ", "beta", " ", "gamma"];
    let mb = ["alpha", " ", "delta", " ", "gamma"];
    let ops = myers_diff(&ma, &mb);
    let mut ra = String::new();
    let mut rb = String::new();
    for op in ops {
        match op {
            super::Op::Equal(t) => {
                ra.push_str(t);
                rb.push_str(t);
            }
            super::Op::Delete(t) => ra.push_str(t),
            super::Op::Insert(t) => rb.push_str(t),
        }
    }
    assert_eq!(ra, "alpha beta gamma");
    assert_eq!(rb, "alpha delta gamma");
}

#[test]
fn build_result_text_applies_partial_decisions() {
    let segs = vec![
        DiffSegment::equal("The launch is "),
        DiffSegment::change("very soon", "tomorrow"),
        DiffSegment::equal(" for "),
        DiffSegment::change("everyone", "all teams"),
        DiffSegment::equal("."),
    ];
    let mut decisions = BTreeMap::new();
    assert_eq!(
        build_result_text(&segs, &decisions),
        "The launch is very soon for everyone."
    );
    decisions.insert(1, DiffDecision::Accepted);
    assert_eq!(
        build_result_text(&segs, &decisions),
        "The launch is tomorrow for everyone."
    );
    decisions.insert(3, DiffDecision::Rejected);
    assert_eq!(
        build_result_text(&segs, &decisions),
        "The launch is tomorrow for everyone."
    );
    decisions.insert(3, DiffDecision::Accepted);
    assert_eq!(
        build_result_text(&segs, &decisions),
        "The launch is tomorrow for all teams."
    );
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
    changed: Rc<RefCell<Vec<String>>>,
    done: Rc<RefCell<Vec<String>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let changed = self.changed.clone();
        let done = self.done.clone();
        let segs = vec![
            DiffSegment::equal("Ship "),
            DiffSegment::change("soon", "today"),
            DiffSegment::equal(" to "),
            DiffSegment::change("beta", "all"),
            DiffSegment::equal(" users."),
        ];
        div().p(px(16.)).child(
            InlineDiff::new("id-test")
                .label("Suggested by AI")
                .changes(segs)
                .w(px(520.))
                .on_change(move |text, _, _| changed.borrow_mut().push(text.to_owned()))
                .on_done(move |text, _, _| done.borrow_mut().push(text.to_owned())),
        )
    }
}

#[gpui_kit::test]
fn click_popover_accept_reject_and_undo_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let changed = Rc::new(RefCell::new(Vec::new()));
    let done = Rc::new(RefCell::new(Vec::new()));
    let (ch, dn) = (changed.clone(), done.clone());

    let (_view, vcx) = cx.add_window_view(move |_, _| Host {
        changed: ch,
        done: dn,
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Click first suggestion -> popover opens -> Accept
    let s1 = vcx.update(|w, _| w.find_by_label("Suggestion 1").bounds());
    vcx.simulate_click(s1.center(), Modifiers::none());
    vcx.refresh().expect("popover open");

    let acc = vcx.update(|w, _| w.find_by_label("Accept").bounds());
    vcx.simulate_click(acc.center(), Modifiers::none());
    vcx.refresh().expect("after accept s1");
    assert_eq!(
        changed.borrow().last().unwrap(),
        "Ship today to beta users."
    );
    assert!(done.borrow().is_empty());

    // Click remaining suggestion -> Reject -> transitions to done
    let s2 = vcx.update(|w, _| w.find_by_label("Suggestion 2").bounds());
    vcx.simulate_click(s2.center(), Modifiers::none());
    vcx.refresh().expect("popover s2");

    let rej = vcx.update(|w, _| w.find_by_label("Reject").bounds());
    vcx.simulate_click(rej.center(), Modifiers::none());
    vcx.refresh().expect("after reject s2");
    assert_eq!(done.borrow().as_slice(), &["Ship today to beta users."]);

    // Undo brings back suggestion 2
    let undo = vcx.update(|w, _| w.find_by_label("Undo").bounds());
    vcx.simulate_click(undo.center(), Modifiers::none());
    vcx.refresh().expect("after undo");
    let _restored = vcx.update(|w, _| w.find_by_label("Suggestion 2").bounds());
}

#[gpui_kit::test]
fn keyboard_navigation_and_bulk_actions_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let changed = Rc::new(RefCell::new(Vec::new()));
    let done = Rc::new(RefCell::new(Vec::new()));
    let (ch, dn) = (changed.clone(), done.clone());

    let (_view, vcx) = cx.add_window_view(move |_, _| Host {
        changed: ch,
        done: dn,
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Click Next arrow -> focuses root and selects Suggestion 1
    let next_b = vcx.update(|w, _| w.find_by_label("Next suggestion").bounds());
    vcx.simulate_click(next_b.center(), Modifiers::none());
    vcx.refresh().expect("after next");
    let _pop = vcx.update(|w, _| w.find_by_label("Accept").bounds());

    // Escape dismisses highlight, Tab re-selects Suggestion 1, Y accepts & advances to Suggestion 2, N rejects it
    press_key(vcx, "escape");
    press_key(vcx, "tab");
    press_key(vcx, "y");
    assert_eq!(
        changed.borrow().last().unwrap(),
        "Ship today to beta users."
    );
    press_key(vcx, "n");
    assert_eq!(done.borrow().as_slice(), &["Ship today to beta users."]);

    // Undo + Accept all -> all accepted
    let undo = vcx.update(|w, _| w.find_by_label("Undo").bounds());
    vcx.simulate_click(undo.center(), Modifiers::none());
    vcx.refresh().expect("after undo");

    let accept_all = vcx.update(|w, _| w.find_by_label("Accept all").bounds());
    vcx.simulate_click(accept_all.center(), Modifiers::none());
    vcx.refresh().expect("after accept all");
    assert_eq!(done.borrow().last().unwrap(), "Ship today to all users.");
}

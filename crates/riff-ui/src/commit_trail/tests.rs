use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _, Window,
    div, px,
};

use super::*;

#[test]
fn parses_backtick_refs_and_distinguishes_files_from_branches() {
    let parts = parse_message_parts("Merge `feat/tax-fallback` into `checkout.ts`");
    assert_eq!(
        parts,
        vec![
            MessagePart::Text("Merge ".into()),
            MessagePart::Ref("feat/tax-fallback".into()),
            MessagePart::Text(" into ".into()),
            MessagePart::Ref("checkout.ts".into()),
        ]
    );
    assert!(is_file_ref("checkout.ts"));
    assert!(is_file_ref("RUNBOOK.md"));
    assert!(!is_file_ref("feat/tax-fallback"));
    assert!(!is_file_ref("main"));
    assert!(!is_file_ref(".env"));
}

#[test]
fn agent_pixel_mark_is_deterministic_symmetric_and_dense() {
    let a = agent_pixel_pattern("Release agent");
    let b = agent_pixel_pattern("Release agent");
    assert_eq!(a, b);
    for row in 0..3 {
        assert_eq!(a[row * 3], a[row * 3 + 2]);
    }
    let active = a.iter().filter(|&&on| on).count();
    assert!(active >= 5);
}

#[test]
fn formats_plain_and_epoch_commit_times() {
    assert_eq!(
        format_commit_time(&CommitTime::from("26m"), Some(1_000_000), "now"),
        "26m"
    );
    let now = 1_700_000_000_000i64;
    assert_eq!(
        format_commit_time(&CommitTime::EpochMs(now - 20_000), Some(now), "now"),
        "now"
    );
    assert_eq!(
        format_commit_time(&CommitTime::EpochMs(now - 15 * 60_000), Some(now), "now"),
        "15m"
    );
    assert_eq!(
        format_commit_time(&CommitTime::EpochMs(now - 3 * 3_600_000), Some(now), "now"),
        "3h"
    );
    assert_eq!(
        format_commit_time(&CommitTime::EpochMs(now - 4 * 86_400_000), Some(now), "now"),
        "4d"
    );
}

#[gpui_kit::test]
fn expanding_commit_copying_hash_and_switching_branches(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let copied: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let switched: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        copied: Rc<RefCell<Vec<SharedString>>>,
        switched: Rc<RefCell<Vec<SharedString>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cp = self.copied.clone();
            let sw = self.switched.clone();
            div().w(px(452.)).child(
                CommitTrail::new("cmt-test", default_commits())
                    .branch("main")
                    .branches(["main", "feat/tax-fallback"])
                    .refs(default_refs())
                    .has_more(true)
                    .on_copy(move |h, _, _| cp.borrow_mut().push(h))
                    .on_branch_change(move |b, _, _| sw.borrow_mut().push(b)),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        copied: copied.clone(),
        switched: switched.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Expand first commit
    let row_b = vcx.update(|w, _| {
        w.find_by_label("Guard null tax fallback in `checkout.ts`")
            .bounds()
    });
    vcx.simulate_click(row_b.center(), Modifiers::none());
    vcx.refresh().expect("after expand commit");

    // 2. Click Copy hash
    let copy_b = vcx.update(|w, _| w.find_by_label("Copy hash").bounds());
    vcx.simulate_click(copy_b.center(), Modifiers::none());
    vcx.refresh().expect("after copy hash");
    assert_eq!(*copied.borrow(), vec![SharedString::from("8f3a91c2b4")]);

    // 3. Expand merge commit to reveal sub-commits
    let merge_b = vcx.update(|w, _| {
        w.find_by_label("Merge `feat/tax-fallback` into `main`")
            .bounds()
    });
    vcx.simulate_click(merge_b.center(), Modifiers::none());
    vcx.refresh().expect("after expand merge");
    let sub_b = vcx.update(|w, _| {
        w.find_by_label("Add fallback schema helper in `tax.ts`")
            .bounds()
    });
    assert!(sub_b.size.width > px(0.));

    // 4. Open branch menu & switch branch
    let br_b = vcx.update(|w, _| w.find_by_label("Switch branch: main").bounds());
    vcx.simulate_click(br_b.center(), Modifiers::none());
    vcx.refresh().expect("after open branch menu");

    let next_br = vcx.update(|w, _| w.find_by_label("feat/tax-fallback").bounds());
    vcx.simulate_click(next_br.center(), Modifiers::none());
    vcx.refresh().expect("after switch branch");
    assert_eq!(
        *switched.borrow(),
        vec![SharedString::from("feat/tax-fallback")]
    );
}

#[gpui_kit::test]
fn empty_commit_trail_renders_cleanly(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(452.))
                .child(CommitTrail::new("cmt-empty", Vec::<CommitEntry>::new()).branch("main"))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("empty draw");
}

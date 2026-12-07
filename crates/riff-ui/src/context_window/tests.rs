use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{
    ContextItem, ContextLevel, ContextModelIcon, ContextPart, ContextWindow, ContextWindowPin,
    allocate_cells, classify_level, effective_columns, fmt_share_pct, fmt_tokens, fmt_tokens_clean,
};

#[test]
fn fmt_tokens_and_clean_match_spec() {
    assert_eq!(fmt_tokens(0), "0");
    assert_eq!(fmt_tokens(850), "850");
    assert_eq!(fmt_tokens(1_000), "1.0K");
    assert_eq!(fmt_tokens(24_400), "24.4K");
    assert_eq!(fmt_tokens(175_600), "175.6K");
    assert_eq!(fmt_tokens(200_000), "200.0K");
    assert_eq!(fmt_tokens(999_949), "999.9K");
    assert_eq!(fmt_tokens(999_950), "1.0M");
    assert_eq!(fmt_tokens(1_500_000), "1.5M");
    assert_eq!(fmt_tokens(999_950_000), "1.0B");
    assert_eq!(fmt_tokens(1_250_000_000), "1.2B");

    assert_eq!(fmt_tokens_clean(200_000), "200K");
    assert_eq!(fmt_tokens_clean(24_400), "24.4K");
    assert_eq!(fmt_tokens_clean(1_000_000), "1M");
    assert_eq!(fmt_tokens_clean(1_000_000_000), "1B");
    assert_eq!(fmt_tokens_clean(850), "850");
}

#[test]
fn allocate_cells_uses_cumulative_rounding_and_minimum_one_cell() {
    let alloc = allocate_cells(&[100, 0, 50_000, 50_000], 200_000, 100);
    assert_eq!(alloc.len(), 100);
    // Tiny positive part gets at least 1 cell; zero-token part gets 0 cells.
    assert_eq!(alloc[0], Some(0));
    assert!(!alloc.contains(&Some(1)));
    // Cumulative 100_100 / 200_000 = 50% -> 50 filled cells total.
    let filled = alloc.iter().filter(|c| c.is_some()).count();
    assert_eq!(filled, 50);
    assert!(alloc[50..].iter().all(Option::is_none));

    // Over-limit fills all cells safely without panicking.
    let over = allocate_cells(&[150_000, 150_000], 200_000, 216);
    assert_eq!(over.len(), 216);
    assert!(over.iter().all(Option::is_some));
}

#[test]
fn level_columns_and_share_pct_match_spec() {
    assert_eq!(classify_level(100_000, 200_000, 0.8), ContextLevel::Ok);
    assert_eq!(classify_level(160_000, 200_000, 0.8), ContextLevel::Warn);
    assert_eq!(classify_level(189_000, 200_000, 0.8), ContextLevel::Warn);
    assert_eq!(classify_level(190_000, 200_000, 0.8), ContextLevel::Full);
    assert_eq!(classify_level(220_000, 200_000, 0.8), ContextLevel::Full);

    assert_eq!(effective_columns(36, false), 36);
    assert_eq!(effective_columns(36, true), 24);
    assert_eq!(effective_columns(10, true), 8);

    assert_eq!(fmt_share_pct(11_800, 200_000), "5.9");
    assert_eq!(fmt_share_pct(48_200, 200_000), "24");
}

struct UncontrolledHost {
    action_clicks: Rc<RefCell<usize>>,
}

impl Render for UncontrolledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.action_clicks.clone();
        let parts = vec![
            ContextPart::new("system", "System", 4_200).locked(true),
            ContextPart::with_items(
                "files",
                "Files",
                vec![
                    ContextItem::new("f1", "src/auth/session.ts", 9_400),
                    ContextItem::new("f2", "src/api/routes.ts", 7_800),
                ],
            ),
            ContextPart::new("conv", "Conversation", 60_000).compact(true),
        ];
        div().w(px(360.)).p(px(8.)).child(
            ContextWindow::new("cw-uncontrolled", 200_000, parts)
                .model("claude-opus-4-6")
                .model_icon(ContextModelIcon::Claude)
                .action_button("New chat", move |_, _| {
                    *clicks.borrow_mut() += 1;
                }),
        )
    }
}

#[gpui_kit::test]
fn uncontrolled_expand_remove_compact_and_action(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(0usize));
    let clicks_c = clicks.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| UncontrolledHost {
        action_clicks: clicks_c,
    });

    vcx.refresh().expect("initial draw");

    // Expand Files section
    let files_btn = vcx.update(|w, _| w.find_by_label("Files").bounds());
    vcx.simulate_click(files_btn.center(), Modifiers::none());
    vcx.refresh().expect("after expand files");

    // Remove first attached file
    let rm1 = vcx.update(|w, _| w.find_by_label("Remove src/auth/session.ts").bounds());
    vcx.simulate_click(rm1.center(), Modifiers::none());
    vcx.refresh().expect("after remove first file");

    // Remove second attached file -> shows empty state cleanly
    let rm2 = vcx.update(|w, _| w.find_by_label("Remove src/api/routes.ts").bounds());
    vcx.simulate_click(rm2.center(), Modifiers::none());
    vcx.refresh().expect("after remove second file");

    // Compact conversation -> shrinks tokens and switches to Compacted badge
    let compact_btn = vcx.update(|w, _| w.find_by_label("Compact Conversation").bounds());
    vcx.simulate_click(compact_btn.center(), Modifiers::none());
    vcx.refresh().expect("after compact");
    let compact_still_there =
        vcx.update(|w, _| !w.find_all_by_label("Compact Conversation").is_empty());
    assert!(
        !compact_still_there,
        "Compact button should be replaced by Compacted badge"
    );

    // Click tray action button
    let act_btn = vcx.update(|w, _| w.find_by_label("New chat").bounds());
    vcx.simulate_click(act_btn.center(), Modifiers::none());
    vcx.refresh().expect("after action");
    assert_eq!(*clicks.borrow(), 1);
}

struct ControlledHost {
    removed: Rc<RefCell<Vec<(String, String)>>>,
    compacted: Rc<RefCell<Vec<String>>>,
    width: f32,
    compacting: Option<&'static str>,
}

impl Render for ControlledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let rm = self.removed.clone();
        let cmp = self.compacted.clone();
        let parts = vec![
            ContextPart::new("system", "System", 4_200).locked(true),
            ContextPart::with_items(
                "files",
                "Files",
                vec![ContextItem::new("f1", "docs/schema.sql", 7_200)],
            ),
            ContextPart::new("conv", "Conversation", 164_200).compact_share(0.25),
        ];
        div().w(px(self.width)).p(px(8.)).child(
            ContextWindow::new("cw-ctrl", 200_000, parts)
                .width(px(self.width))
                .model("gpt-5.4")
                .model_icon(ContextModelIcon::OpenAi)
                .compacting(self.compacting)
                .pin(ContextWindowPin {
                    hovered_part: Some("files".into()),
                    open_part: Some("files".into()),
                    freeze: Some(Duration::from_millis(300)),
                })
                .on_remove_item(move |pid, iid, _, _| {
                    rm.borrow_mut().push((pid.to_owned(), iid.to_owned()));
                })
                .on_compact(move |pid, _, _| {
                    cmp.borrow_mut().push(pid.to_owned());
                }),
        )
    }
}

#[gpui_kit::test]
fn controlled_callbacks_and_narrow_compacting_render_cleanly(cx: &mut TestAppContext) {
    let removed = Rc::new(RefCell::new(Vec::new()));
    let compacted = Rc::new(RefCell::new(Vec::new()));
    let rm_c = removed.clone();
    let cmp_c = compacted.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| ControlledHost {
        removed: rm_c,
        compacted: cmp_c,
        width: 360.0,
        compacting: None,
    });
    vcx.refresh().expect("controlled initial draw");

    let rm_btn = vcx.update(|w, _| w.find_by_label("Remove docs/schema.sql").bounds());
    vcx.simulate_click(rm_btn.center(), Modifiers::none());
    let cmp_btn = vcx.update(|w, _| w.find_by_label("Compact Conversation").bounds());
    vcx.simulate_click(cmp_btn.center(), Modifiers::none());
    vcx.refresh().expect("after controlled callbacks");

    assert_eq!(
        removed.borrow().as_slice(),
        &[("files".to_owned(), "f1".to_owned())]
    );
    assert_eq!(compacted.borrow().as_slice(), &["conv".to_owned()]);

    let (_, vcx_narrow) = cx.add_window_view(|_, _| ControlledHost {
        removed: Rc::new(RefCell::new(Vec::new())),
        compacted: Rc::new(RefCell::new(Vec::new())),
        width: 280.0,
        compacting: Some("conv"),
    });
    vcx_narrow.refresh().expect("narrow compacting draws");
}

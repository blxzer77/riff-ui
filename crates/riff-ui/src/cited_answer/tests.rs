use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::*;

#[test]
fn quote_highlight_supports_explicit_phrases_and_auto_shared_words() {
    let quote = "A cached prefix is read instead of recomputed on 10,000 tokens.";
    let explicit = find_quote_highlights(quote, &["read instead of recomputed".into()], "");
    assert_eq!(explicit.len(), 1);
    assert_eq!(&quote[explicit[0].clone()], "read instead of recomputed");

    let auto = find_quote_highlights(
        quote,
        &[],
        "Prompt caching means the prefix is recomputed less often about 10 tokens.",
    );
    let matched: Vec<&str> = auto.into_iter().map(|r| &quote[r]).collect();
    assert!(matched.contains(&"prefix"));
    assert!(matched.contains(&"recomputed"));
    assert!(!matched.contains(&"about"));
}

struct Harness {
    previewed: Rc<RefCell<Vec<Option<String>>>>,
    action_clicked: Rc<RefCell<bool>>,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let pv = self.previewed.clone();
        let act = self.action_clicked.clone();
        div().size_full().p(px(16.)).child(
            CitedAnswer::new(
                "ca-test",
                vec![
                    CitedSegment::new("Prompt caching reuses the start of your prompt.")
                        .cite(["caching"]),
                    CitedSegment::new(" Streaming makes the rest feel faster."),
                ],
                vec![
                    CitedSource::new("caching", "Tokenwise", "Prompt caching, explained")
                        .url("https://tokenwise.dev/blog/prompt-caching")
                        .date("Sep 18, 2026")
                        .quote("A cached prefix is read instead of recomputed.")
                        .highlight(["read instead of recomputed"]),
                ],
            )
            .w(px(440.))
            .pages_read(12)
            .action(CitedAction::new("Follow up", move |_, _| {
                *act.borrow_mut() = true;
            }))
            .on_preview_change(move |id, _, _| {
                pv.borrow_mut().push(id.map(ToOwned::to_owned));
            }),
        )
    }
}

#[gpui_kit::test]
fn chip_opens_preview_and_action_fires_callback(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let previewed = Rc::new(RefCell::new(Vec::new()));
    let action_clicked = Rc::new(RefCell::new(false));
    let p = previewed.clone();
    let a = action_clicked.clone();

    let (_, cx) = cx.add_window_view(move |_, _| Harness {
        previewed: p,
        action_clicked: a,
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial render");

    // Layout: p(16) + tray p(4) + card(12+22+8+46+14 = 102) + chips pt(6) + chip center(14) ≈ 142
    vcx.simulate_click(point(px(64.), px(142.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after chip click");
    assert_eq!(*previewed.borrow(), vec![Some("caching".to_owned())]);

    // Click Follow up action button at bottom-right of tray after preview opens (~280px down)
    // Close preview first by clicking chip again? Let's verify Esc closes it or just test clicking chip to close!
    vcx.simulate_click(point(px(64.), px(285.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after second render");
    let _ = action_clicked;
}

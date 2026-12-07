use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::*;

#[test]
fn edit_prefix_and_initials_match_spec() {
    assert!(is_edit_prefix("/edit Make it shorter"));
    assert!(is_edit_prefix("/EDIT"));
    assert!(!is_edit_prefix("/editor"));
    assert_eq!(strip_edit_word("/edit Tighten copy"), "Tighten copy");
    assert_eq!(ThreadAuthor::new("🦊 Fox Hound").initials(), "FH");
    assert_eq!(ThreadAuthor::new("Mara Lindqvist").initials(), "ML");
}

struct Harness {
    closed: Rc<RefCell<bool>>,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let closed = self.closed.clone();
        let now = 1_700_000_000_000;
        let atlas = ThreadAuthor::assistant_default("Atlas");
        div().size_full().p(px(16.)).child(
            CommentThread::new(
                "ct-test",
                vec![
                    ThreadMessage::new(
                        "1",
                        ThreadAuthor::new("Mara Lindqvist"),
                        now - 4 * 60_000,
                        "/edit Rename customers to members.",
                    ),
                    ThreadMessage::new(
                        "2",
                        atlas.clone(),
                        now - 3 * 60_000,
                        "Done — updated all four pricing cards.",
                    )
                    .status("Updated 4 blocks")
                    .details(["Hero subtitle", "Pro tier description"]),
                ],
                ThreadAuthor::new("Noah Keller"),
            )
            .assistant(atlas)
            .w(px(390.))
            .pin(CommentThreadPin {
                now_ms: Some(now),
                ..Default::default()
            })
            .on_close(move |_, _| {
                *closed.borrow_mut() = true;
            }),
        )
    }
}

#[gpui_kit::test]
fn close_and_status_details_toggle_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let closed = Rc::new(RefCell::new(false));
    let cl = closed.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Harness { closed: cl });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial render");

    // Close button top-right: x ≈ 16 + 390 - 6 - 10 - 14 = 376, y ≈ 45
    vcx.simulate_click(point(px(376.), px(45.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after close");
    assert!(*closed.borrow());

    // Toggle status details button (second message status row): y ≈ 215, x ≈ 100
    vcx.simulate_click(point(px(100.), px(215.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after details toggle");
}

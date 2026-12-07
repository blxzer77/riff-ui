use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::*;

#[test]
fn edit_and_question_classifiers_and_relative_time_match_spec() {
    assert!(is_edit_comment("/edit Rename customers to members"));
    assert!(is_edit_comment("  /EDIT   Shorten FAQ"));
    assert!(!is_edit_comment("/edit"));
    assert!(!is_edit_comment("/editor note"));
    assert_eq!(strip_edit_prefix("/edit Rename X"), "Rename X");

    assert!(is_question_comment("Ship before Friday?"));
    assert!(!is_question_comment("/edit Add a question mark?"));
    assert!(!is_question_comment("Looks great."));

    let now = 1_000_000_000;
    assert_eq!(format_relative_time(now - 20_000, now), "just now");
    assert_eq!(format_relative_time(now - 2 * 60_000, now), "2min ago");
    assert_eq!(format_relative_time(now - 3 * 3_600_000, now), "3h ago");
    assert_eq!(format_relative_time(now - 5 * 86_400_000, now), "5d ago");
}

struct Harness {
    ran_ids: Rc<RefCell<Vec<String>>>,
    closed: Rc<RefCell<bool>>,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let ran = self.ran_ids.clone();
        let closed = self.closed.clone();
        let now = 1_700_000_000_000;
        div().size_full().p(px(16.)).child(
            CommentsPanel::new(
                "cp-test",
                vec![
                    PanelComment::new(
                        "1",
                        CommentAuthor::new("Mara Lindqvist"),
                        now - 2 * 60_000,
                        "/edit Rename customers to members.",
                    ),
                    PanelComment::new(
                        "2",
                        CommentAuthor::new("Jonas Weber"),
                        now - 5 * 60_000,
                        "Should we mention launch discount?",
                    ),
                ],
                CommentAuthor::new("Noah Keller"),
            )
            .w(px(380.))
            .pin(CommentsPanelPin {
                now_ms: Some(now),
                ..Default::default()
            })
            .on_run_edit(move |c, _, _| {
                ran.borrow_mut().push(c.id.to_string());
            })
            .on_close(move |_, _| {
                *closed.borrow_mut() = true;
            }),
        )
    }
}

#[gpui_kit::test]
fn run_edit_and_close_interactions_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let ran_ids = Rc::new(RefCell::new(Vec::new()));
    let closed = Rc::new(RefCell::new(false));
    let r = ran_ids.clone();
    let cl = closed.clone();

    let (_, cx) = cx.add_window_view(move |_, _| Harness {
        ran_ids: r,
        closed: cl,
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial render");

    // Close button in top right of tray: x ≈ 16 + 380 - 6 - 10 - 14 = 366, y ≈ 16 + 6 + 23 = 45
    vcx.simulate_click(point(px(366.), px(45.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after close");
    assert!(*closed.borrow());

    // Run edit button inside first comment:
    // y = 16 + 6(tray) + 46(head) + 1(border) + 55(bar) + 14(item pt) + 22(meta) + 8(mt) + 21(1-line text) + 12(mt) + 15(btn half) ≈ 216
    vcx.simulate_click(point(px(72.), px(216.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after run edit");
    assert_eq!(*ran_ids.borrow(), vec!["1"]);
}

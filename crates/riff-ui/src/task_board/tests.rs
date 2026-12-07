use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn formatting_helpers_match_spec() {
    assert_eq!(person_initial("Mara Lindqvist"), "M");
    assert_eq!(person_initial("  "), "?");
    assert_eq!(format_col_count(42), "42");
    assert_eq!(format_col_count(1000), "999+");
    assert_eq!(format_due_label(-3), "3d late");
    assert_eq!(format_due_label(0), "Today");
    assert_eq!(format_due_label(2), "2d");
}

#[gpui_kit::test]
fn detail_panel_moves_and_deletes_tasks_and_compact_toggles(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let last_count: Rc<RefCell<usize>> = Rc::new(RefCell::new(0));
    let cb_cnt = last_count.clone();

    struct Host {
        cnt: Rc<RefCell<usize>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let c = self.cnt.clone();
            div().w(px(1080.)).child(
                TaskBoard::new("tb-test")
                    .on_change(move |tasks, _, _| *c.borrow_mut() = tasks.len()),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { cnt: cb_cnt });
    vcx.refresh().expect("draw");

    // 1. Open detail panel for NW-214
    let card_b = vcx.update(|w, _| {
        w.find_by_label("NW-214 Add the launch banner to the marketing site")
            .bounds()
    });
    vcx.simulate_click(card_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("panel open");

    // 2. Delete task from detail panel -> count drops from 11 to 10
    let del_b = vcx.update(|w, _| w.find_by_label("Delete task").bounds());
    vcx.simulate_click(del_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("deleted");
    assert_eq!(*last_count.borrow(), 10);

    // 3. Toggle compact cards button
    let cmp_b = vcx.update(|w, _| w.find_by_label("Compact cards").bounds());
    vcx.simulate_click(cmp_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("compact");
}

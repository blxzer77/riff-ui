use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{Recommendation, SmartRecommendation, lower_first};

#[test]
fn lower_first_preserves_acronyms() {
    assert_eq!(lower_first("Incremental sync"), "incremental sync");
    assert_eq!(lower_first("AWS backup"), "AWS backup");
    assert_eq!(lower_first("S3 sync"), "S3 sync");
}

struct Host {
    accepted: Rc<RefCell<Vec<String>>>,
    undone: Rc<RefCell<Vec<String>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let a = self.accepted.clone();
        let u = self.undone.clone();
        div().w(px(460.)).p(px(16.)).child(
            SmartRecommendation::new(
                "sr-test",
                [
                    Recommendation::new("inc", "Incremental sync", "Fastest option.", 3),
                    Recommendation::new("full", "Full refresh", "Rebuilds everything.", 1),
                ],
            )
            .on_accept(move |r, _, _| a.borrow_mut().push(r.id.to_string()))
            .on_undo(move |r, _, _| u.borrow_mut().push(r.id.to_string())),
        )
    }
}

#[gpui_kit::test]
fn switch_alternative_accept_and_undo(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let accepted = Rc::new(RefCell::new(Vec::new()));
    let undone = Rc::new(RefCell::new(Vec::new()));
    let a = accepted.clone();
    let u = undone.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        accepted: a,
        undone: u,
    });
    vcx.refresh().expect("initial draw");

    // Open alternatives menu and pick Full refresh
    let alt_b = vcx.update(|w, _| w.find_by_label("Alternatives").bounds());
    vcx.simulate_click(alt_b.center(), Modifiers::none());
    vcx.refresh().expect("menu open");

    let opt_b = vcx.update(|w, _| w.find_by_label("Full refresh").bounds());
    vcx.simulate_click(opt_b.center(), Modifiers::none());
    vcx.refresh().expect("picked alternative");

    // Accept button now reflects the alternative
    let acc_b = vcx.update(|w, _| w.find_by_label("Accept full refresh").bounds());
    vcx.simulate_click(acc_b.center(), Modifiers::none());
    vcx.refresh().expect("after accept");
    assert_eq!(accepted.borrow().as_slice(), &["full".to_owned()]);

    // Undo restores action buttons
    let undo_b = vcx.update(|w, _| w.find_by_label("Undo").bounds());
    vcx.simulate_click(undo_b.center(), Modifiers::none());
    vcx.refresh().expect("after undo");
    assert_eq!(undone.borrow().as_slice(), &["full".to_owned()]);
}

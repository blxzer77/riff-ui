use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{Tip, TipTextPart, TipsPanel};

struct Host {
    taken: Rc<RefCell<Vec<String>>>,
    closed: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let t1 = self.taken.clone();
        let t2 = self.taken.clone();
        let closed = self.closed.clone();
        div().p(px(16.)).child(
            TipsPanel::new(
                "tp-test",
                vec![
                    Tip::new("cmd", "Quick search", "", "Try command menu")
                        .description_parts([
                            TipTextPart::Text("Press ".into()),
                            TipTextPart::Kbd("⌘K".into()),
                            TipTextPart::Text(" anywhere.".into()),
                        ])
                        .primary(true)
                        .done_label("Tried")
                        .on_action(move |_, _| t1.borrow_mut().push("cmd".into())),
                    Tip::new(
                        "sync",
                        "Connect calendar",
                        "Keep meetings synced.",
                        "Connect",
                    )
                    .done_label("Connected")
                    .on_action(move |_, _| t2.borrow_mut().push("sync".into())),
                ],
            )
            .width(px(640.))
            .on_close(move |_, _| *closed.borrow_mut() += 1),
        )
    }
}

#[gpui_kit::test]
fn clicking_tip_action_marks_done_and_close_fires_callback(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let taken = Rc::new(RefCell::new(Vec::new()));
    let closed = Rc::new(RefCell::new(0usize));
    let (_view, cx) = cx.add_window_view(|_, _| Host {
        taken: taken.clone(),
        closed: closed.clone(),
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("draw");
    vcx.run_until_parked();

    let btn_b = vcx.update(|w, _| w.find_by_label("Try command menu").bounds());
    vcx.simulate_click(btn_b.center(), Modifiers::none());
    vcx.refresh().expect("after tip click");
    vcx.run_until_parked();
    assert_eq!(taken.borrow().as_slice(), &["cmd".to_owned()]);

    let close_b = vcx.update(|w, _| w.find_by_label("Close").bounds());
    vcx.simulate_click(close_b.center(), Modifiers::none());
    vcx.refresh().expect("after close");
    vcx.run_until_parked();
    assert_eq!(*closed.borrow(), 1);
}

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::*;

type FeedbackEvents = Rc<RefCell<Vec<(Option<FeedbackKind>, Option<String>)>>>;

struct Harness {
    copied: Rc<RefCell<Option<String>>>,
    version_picked: Rc<RefCell<Option<usize>>>,
    feedback_events: FeedbackEvents,
    speaking_events: Rc<RefCell<Vec<bool>>>,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let copied = self.copied.clone();
        let ver = self.version_picked.clone();
        let fb = self.feedback_events.clone();
        let sp = self.speaking_events.clone();
        div().size_full().p(px(16.)).child(
            MessageActions::new("ma-test")
                .w(px(420.))
                .quiet(false)
                .text("Here is the concise summary.")
                .versions(3)
                .default_version(1)
                .on_copy(move |text, _, _| {
                    *copied.borrow_mut() = text.map(ToOwned::to_owned);
                })
                .on_version_change(move |idx, _, _| {
                    *ver.borrow_mut() = Some(idx);
                })
                .on_feedback(move |kind, reason, _, _| {
                    fb.borrow_mut().push((kind, reason.map(ToOwned::to_owned)));
                })
                .on_speak(move |playing, _, _| {
                    sp.borrow_mut().push(playing);
                }),
        )
    }
}

#[gpui_kit::test]
fn copy_version_feedback_and_speak_interactions_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let copied = Rc::new(RefCell::new(None));
    let version_picked = Rc::new(RefCell::new(None));
    let feedback_events = Rc::new(RefCell::new(Vec::new()));
    let speaking_events = Rc::new(RefCell::new(Vec::new()));

    let c = copied.clone();
    let v = version_picked.clone();
    let f = feedback_events.clone();
    let s = speaking_events.clone();

    let (_, cx) = cx.add_window_view(move |_, _| Harness {
        copied: c,
        version_picked: v,
        feedback_events: f,
        speaking_events: s,
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial render");

    // Copy button: x = 16 + 15 = 31, y = 16 + 15 = 31
    vcx.simulate_click(point(px(31.), px(31.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after copy");
    assert_eq!(
        copied.borrow().as_deref(),
        Some("Here is the concise summary.")
    );

    // Prev version button: Copy(30) + gap(2) + Regen(30) + prev center(10) -> x = 16 + 72 = 88
    vcx.simulate_click(point(px(88.), px(31.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after prev version");
    assert_eq!(*version_picked.borrow(), Some(0));

    // Thumbs up: Copy(30)+2 + Regen(30) + prev(20) + count(~24) + next(20)+2 + 2 + up center(15) ≈ 16 + 145 = 161
    vcx.simulate_click(point(px(161.), px(31.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after thumbs up");
    assert_eq!(
        feedback_events.borrow().first().map(|e| e.0),
        Some(Some(FeedbackKind::Up))
    );

    // Thumbs down: +32px -> x ≈ 193
    vcx.simulate_click(point(px(193.), px(31.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after thumbs down");
    assert_eq!(
        feedback_events.borrow().last().map(|e| e.0),
        Some(Some(FeedbackKind::Down))
    );

    // Speak button: +32px -> x ≈ 225
    vcx.simulate_click(point(px(225.), px(31.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after speak");
    assert_eq!(*speaking_events.borrow(), vec![true]);
}

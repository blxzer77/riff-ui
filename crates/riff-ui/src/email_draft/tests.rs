use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{EmailDraft, SentEmail, contact_initials};

#[test]
fn initials_match_spec() {
    assert_eq!(contact_initials("Jonas Weber"), "JW");
    assert_eq!(contact_initials("Finance team"), "FT");
}

struct Host {
    sent: Rc<RefCell<Vec<SentEmail>>>,
    discarded: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let sent = self.sent.clone();
        let disc = self.discarded.clone();
        div().w(px(540.)).p(px(16.)).child(
            EmailDraft::new("ed-test")
                .immediate_send(true)
                .on_send(move |mail, _, _| sent.borrow_mut().push(mail.clone()))
                .on_discard(move |_, _| *disc.borrow_mut() += 1),
        )
    }
}

#[gpui_kit::test]
fn switch_recipient_remove_attachment_send_and_undo(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let sent = Rc::new(RefCell::new(Vec::new()));
    let discarded = Rc::new(RefCell::new(0usize));
    let s = sent.clone();
    let d = discarded.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        sent: s,
        discarded: d,
    });
    vcx.refresh().expect("initial draw");

    // Switch recipient to Lena Hart
    let rec_b = vcx.update(|w, _| w.find_by_label("Recipient Jonas Weber").bounds());
    vcx.simulate_click(rec_b.center(), Modifiers::none());
    vcx.refresh().expect("menu open");
    let lena_b = vcx.update(|w, _| w.find_by_label("Lena Hart").bounds());
    vcx.simulate_click(lena_b.center(), Modifiers::none());
    vcx.refresh().expect("switched contact");

    // Remove attachment
    let rm_b = vcx.update(|w, _| w.find_by_label("Remove Renewal-quote.pdf").bounds());
    vcx.simulate_click(rm_b.center(), Modifiers::none());
    vcx.refresh().expect("removed attachment");

    // Switch to Short tone and send
    let short_b = vcx.update(|w, _| w.find_by_label("Short").bounds());
    vcx.simulate_click(short_b.center(), Modifiers::none());
    vcx.refresh().expect("short tone");

    let send_b = vcx.update(|w, _| w.find_by_label("Send email").bounds());
    vcx.simulate_click(send_b.center(), Modifiers::none());
    vcx.refresh().expect("sent");

    assert_eq!(sent.borrow().len(), 1);
    assert_eq!(sent.borrow()[0].to.name, "Lena Hart");
    assert_eq!(sent.borrow()[0].attachment, None);
    assert!(sent.borrow()[0].body.contains("Hi Lena"));

    // Undo restores draft and Discard works
    let undo_b = vcx.update(|w, _| w.find_by_label("Undo").bounds());
    vcx.simulate_click(undo_b.center(), Modifiers::none());
    vcx.refresh().expect("undone");

    let disc_b = vcx.update(|w, _| w.find_by_label("Discard").bounds());
    vcx.simulate_click(disc_b.center(), Modifiers::none());
    vcx.refresh().expect("discarded");
    assert_eq!(*discarded.borrow(), 1);
}

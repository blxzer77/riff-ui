use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{ApprovalState, ChatComposer, ChatComposerPin};

struct Host {
    pin: Option<ChatComposerPin>,
    sent: Rc<RefCell<Vec<(String, String)>>>,
    models: Rc<RefCell<Vec<String>>>,
    folders: Rc<RefCell<Vec<Option<String>>>>,
    apps: Rc<RefCell<Vec<Vec<String>>>>,
    attached: Rc<RefCell<usize>>,
    approved: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let sent = self.sent.clone();
        let models = self.models.clone();
        let folders = self.folders.clone();
        let apps = self.apps.clone();
        let attached = self.attached.clone();
        let approved = self.approved.clone();

        let mut comp = ChatComposer::new("cc-test")
            .width(px(560.))
            .load_ms(20)
            .on_send(move |msg, model, _, _| {
                sent.borrow_mut().push((msg.to_owned(), model.to_owned()));
            })
            .on_model_change(move |m, _, _| {
                models.borrow_mut().push(m.id.to_string());
            })
            .on_folder_change(move |f, _, _| {
                folders.borrow_mut().push(f.map(ToOwned::to_owned));
            })
            .on_apps_change(move |ids, _, _| {
                apps.borrow_mut()
                    .push(ids.iter().map(|s| s.to_string()).collect());
            })
            .on_attach(move |_, _| *attached.borrow_mut() += 1)
            .on_request_approval(move |_, _| *approved.borrow_mut() += 1);

        if let Some(pin) = self.pin.clone() {
            comp = comp.pin(pin);
        }

        div().p(px(24.)).pt(px(260.)).child(comp)
    }
}

#[gpui_kit::test]
fn attach_approval_menus_and_voice_flow(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let sent = Rc::new(RefCell::new(Vec::new()));
    let models = Rc::new(RefCell::new(Vec::new()));
    let folders = Rc::new(RefCell::new(Vec::new()));
    let apps = Rc::new(RefCell::new(Vec::new()));
    let attached = Rc::new(RefCell::new(0usize));
    let approved = Rc::new(RefCell::new(0usize));

    let (_view, cx) = cx.add_window_view(|_, _| Host {
        pin: None,
        sent: sent.clone(),
        models: models.clone(),
        folders: folders.clone(),
        apps: apps.clone(),
        attached: attached.clone(),
        approved: approved.clone(),
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("draw");
    vcx.run_until_parked();

    // 1. Plus attach button
    let attach_b = vcx.update(|w, _| w.find_by_label("Add attachment").bounds());
    vcx.simulate_click(attach_b.center(), Modifiers::none());
    vcx.refresh().expect("after attach");
    vcx.run_until_parked();
    assert_eq!(*attached.borrow(), 1);

    // 2. Request approval transitions idle -> loading -> done
    let approve_b = vcx.update(|w, _| w.find_by_label("Request approval").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");
    vcx.run_until_parked();
    assert_eq!(*approved.borrow(), 1);

    // 3. Model picker -> select Claude
    let model_b = vcx.update(|w, _| w.find_by_label("Model: Auto").bounds());
    vcx.simulate_click(model_b.center(), Modifiers::none());
    vcx.refresh().expect("after model open");
    vcx.run_until_parked();
    let claude_b = vcx.update(|w, _| w.find_by_label("Claude").bounds());
    vcx.simulate_click(claude_b.center(), Modifiers::none());
    vcx.refresh().expect("after model pick");
    vcx.run_until_parked();
    assert_eq!(models.borrow().as_slice(), &["claude".to_owned()]);

    // 4. Folder picker -> select Hiring
    let folder_b = vcx.update(|w, _| w.find_by_label("Work in a folder").bounds());
    vcx.simulate_click(folder_b.center(), Modifiers::none());
    vcx.refresh().expect("after folder open");
    vcx.run_until_parked();
    let hiring_b = vcx.update(|w, _| w.find_by_label("Hiring").bounds());
    vcx.simulate_click(hiring_b.center(), Modifiers::none());
    vcx.refresh().expect("after folder pick");
    vcx.run_until_parked();
    assert_eq!(folders.borrow().as_slice(), &[Some("Hiring".to_owned())]);

    // 5. Connect apps -> toggle Slack on
    let apps_b = vcx.update(|w, _| w.find_by_label("Connect apps").bounds());
    vcx.simulate_click(apps_b.center(), Modifiers::none());
    vcx.refresh().expect("after apps open");
    vcx.run_until_parked();
    let slack_b = vcx.update(|w, _| w.find_by_label("Slack").bounds());
    vcx.simulate_click(slack_b.center(), Modifiers::none());
    vcx.refresh().expect("after apps pick");
    vcx.run_until_parked();
    assert_eq!(
        apps.borrow().as_slice(),
        &[vec!["gmail".to_owned(), "slack".to_owned()]]
    );

    // 6. Voice input -> start recording -> discard returns to normal toolbar
    let mic_b = vcx.update(|w, _| w.find_by_label("Voice input").bounds());
    vcx.simulate_click(mic_b.center(), Modifiers::none());
    vcx.refresh().expect("after mic");
    vcx.run_until_parked();
    let discard_b = vcx.update(|w, _| w.find_by_label("Discard recording").bounds());
    vcx.simulate_click(discard_b.center(), Modifiers::none());
    vcx.refresh().expect("after discard");
    vcx.run_until_parked();
    // Mic button is back
    let _ = vcx.update(|w, _| w.find_by_label("Voice input").bounds());
}

#[gpui_kit::test]
fn send_button_delivers_message_and_selected_model(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let sent = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|_, _| Host {
        pin: Some(ChatComposerPin {
            message: Some("Ship Phase 5A".into()),
            approval: Some(ApprovalState::Done),
            ..Default::default()
        }),
        sent: sent.clone(),
        models: Rc::new(RefCell::new(Vec::new())),
        folders: Rc::new(RefCell::new(Vec::new())),
        apps: Rc::new(RefCell::new(Vec::new())),
        attached: Rc::new(RefCell::new(0)),
        approved: Rc::new(RefCell::new(0)),
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("draw");
    vcx.run_until_parked();

    let send_b = vcx.update(|w, _| w.find_by_label("Send message").bounds());
    vcx.simulate_click(send_b.center(), Modifiers::none());
    vcx.refresh().expect("after send");
    vcx.run_until_parked();
    assert_eq!(
        sent.borrow().as_slice(),
        &[("Ship Phase 5A".to_owned(), "auto".to_owned())]
    );
}

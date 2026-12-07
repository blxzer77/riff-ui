use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, point, px,
};

use super::{
    ApprovalActions, ApprovalCard, ApprovalCardPin, ApprovalDetail, ApprovalIcon, ApprovalRisk,
    DenyReason, format_countdown, raster_approval_icon,
};

#[test]
fn countdown_formatter_risk_labels_and_icons_work() {
    assert_eq!(format_countdown(0), "0:00");
    assert_eq!(format_countdown(9), "0:09");
    assert_eq!(format_countdown(42), "0:42");
    assert_eq!(format_countdown(60), "1:00");
    assert_eq!(format_countdown(125), "2:05");
    assert_eq!(format_countdown(3600), "1:00:00");
    assert_eq!(format_countdown(3665), "1:01:05");

    assert_eq!(ApprovalRisk::Low.short_label(), "Low");
    assert_eq!(ApprovalRisk::Low.full_label(), "Low risk");
    assert_eq!(ApprovalRisk::Medium.short_label(), "Medium");
    assert_eq!(ApprovalRisk::Medium.full_label(), "Medium risk");
    assert_eq!(ApprovalRisk::High.short_label(), "High");
    assert_eq!(ApprovalRisk::High.full_label(), "High risk");

    for icon in [
        ApprovalIcon::ShieldCheck,
        ApprovalIcon::Mail,
        ApprovalIcon::Trash,
        ApprovalIcon::Rocket,
        ApprovalIcon::Terminal,
        ApprovalIcon::Database,
        ApprovalIcon::CreditCard,
    ] {
        assert_eq!(raster_approval_icon(icon, false).frame_count(), 1);
        assert_eq!(raster_approval_icon(icon, true).frame_count(), 1);
    }
}

struct Host {
    card_id: &'static str,
    width: f32,
    busy: bool,
    actions: ApprovalActions,
    expires_in: Option<u32>,
    freeze: Option<Duration>,
    approved: Rc<RefCell<Vec<bool>>>,
    denied: Rc<RefCell<Vec<DenyReason>>>,
    edits: Rc<RefCell<usize>>,
    expired: Rc<RefCell<usize>>,
}

impl Host {
    fn new(card_id: &'static str) -> Self {
        Self {
            card_id,
            width: 480.0,
            busy: false,
            actions: ApprovalActions::Tray,
            expires_in: Some(42),
            freeze: Some(Duration::ZERO),
            approved: Rc::new(RefCell::new(Vec::new())),
            denied: Rc::new(RefCell::new(Vec::new())),
            edits: Rc::new(RefCell::new(0)),
            expired: Rc::new(RefCell::new(0)),
        }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let approved = self.approved.clone();
        let denied = self.denied.clone();
        let edits = self.edits.clone();
        let expired = self.expired.clone();

        let mut card = ApprovalCard::new(self.card_id, "Send renewal quote to Acme Corp")
            .label("Step 4 · gmail.send")
            .description("Emails 3 external recipients from your inbox")
            .icon(ApprovalIcon::Mail)
            .risk(ApprovalRisk::High)
            .preview_text("Attached is the updated Q4 enterprise order form.")
            .details([
                ApprovalDetail::new("To", "dana@acme.com"),
                ApprovalDetail::new("Subject", "Q4 enterprise order form"),
            ])
            .actions(self.actions)
            .busy(self.busy)
            .width(px(self.width))
            .on_approve(move |always, _, _| approved.borrow_mut().push(always))
            .on_deny(move |reason, _, _| denied.borrow_mut().push(reason))
            .on_edit(move |_, _| *edits.borrow_mut() += 1)
            .on_expire(move |_, _| *expired.borrow_mut() += 1);

        if let Some(secs) = self.expires_in {
            card = card.expires_in(secs);
        }
        if let Some(at) = self.freeze {
            card = card.pin(ApprovalCardPin {
                freeze: Some(at),
                always_checked: None,
            });
        }

        div().w(px(self.width + 20.0)).p(px(10.)).child(card)
    }
}

#[gpui_kit::test]
fn always_checkbox_edit_and_approve_morph_to_resolved(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let host = Host::new("ap-approve");
    let approved = host.approved.clone();
    let edits = host.edits.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| host);
    vcx.refresh().expect("initial draw");

    // Edit button fires without resolving the card
    let edit_b = vcx.update(|w, _| w.find_by_label("Edit").bounds());
    vcx.simulate_click(edit_b.center(), Modifiers::none());
    vcx.refresh().expect("after edit");
    assert_eq!(*edits.borrow(), 1);

    // Check "Always allow this action" then click Approve
    let cb_b = vcx.update(|w, _| w.find_by_label("Always allow this action").bounds());
    vcx.simulate_click(cb_b.center(), Modifiers::none());
    vcx.refresh().expect("after always toggle");

    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");

    assert_eq!(approved.borrow().as_slice(), &[true]);
    let _resolved = vcx.update(|w, _| w.find_by_label("Approved · Always · just now").bounds());
}

#[gpui_kit::test]
fn busy_locks_controls_and_deny_morphs_to_resolved(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let mut host = Host::new("ap-busy");
    host.busy = true;
    let approved = host.approved.clone();
    let denied = host.denied.clone();
    let edits = host.edits.clone();

    let (view, vcx) = cx.add_window_view(move |_, _| host);
    vcx.refresh().expect("busy draw");

    // All buttons are locked while busy
    for label in ["Edit", "Deny", "Approve"] {
        let b = vcx.update(|w, _| w.find_by_label(label).bounds());
        vcx.simulate_click(b.center(), Modifiers::none());
    }
    vcx.refresh().expect("after busy clicks");
    assert!(approved.borrow().is_empty());
    assert!(denied.borrow().is_empty());
    assert_eq!(*edits.borrow(), 0);

    // Clear busy -> Deny works and morphs to resolved row
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.busy = false;
            cx.notify();
        });
    });
    vcx.refresh().expect("unbusy draw");

    let deny_b = vcx.update(|w, _| w.find_by_label("Deny").bounds());
    vcx.simulate_click(deny_b.center(), Modifiers::none());
    vcx.refresh().expect("after deny");

    assert_eq!(denied.borrow().as_slice(), &[DenyReason::User]);
    let _resolved = vcx.update(|w, _| w.find_by_label("Denied · just now").bounds());
}

#[gpui_kit::test]
fn keyboard_shortcuts_approve_and_deny_when_focused(cx: &mut TestAppContext) {
    cx.update(crate::init);

    // Window 1: Escape denies
    let host1 = Host::new("ap-key-esc");
    let denied1 = host1.denied.clone();
    let (_, vcx1) = cx.add_window_view(move |_, _| host1);
    vcx1.update(|w, _| w.activate_window());
    vcx1.refresh().expect("draw esc");

    let card_b = vcx1.update(|w, _| w.find_by_label("Send renewal quote to Acme Corp").bounds());
    vcx1.simulate_click(card_b.origin + point(px(24.), px(24.)), Modifiers::none());
    vcx1.refresh().expect("focused esc");
    vcx1.simulate_keystrokes("escape");
    vcx1.refresh().expect("after esc");
    assert_eq!(denied1.borrow().as_slice(), &[DenyReason::User]);

    // Window 2: Ctrl+Enter approves
    let host2 = Host::new("ap-key-enter");
    let approved2 = host2.approved.clone();
    let (_, vcx2) = cx.add_window_view(move |_, _| host2);
    vcx2.update(|w, _| w.activate_window());
    vcx2.refresh().expect("draw enter");

    let card_b2 = vcx2.update(|w, _| w.find_by_label("Send renewal quote to Acme Corp").bounds());
    vcx2.simulate_click(card_b2.origin + point(px(24.), px(24.)), Modifiers::none());
    vcx2.refresh().expect("focused enter");
    vcx2.simulate_keystrokes("ctrl-enter");
    vcx2.refresh().expect("after ctrl-enter");
    assert_eq!(approved2.borrow().as_slice(), &[false]);
}

#[gpui_kit::test]
fn countdown_expires_and_fires_timeout_deny(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let mut host = Host::new("ap-timer");
    host.expires_in = Some(2);
    host.freeze = None;
    let denied = host.denied.clone();
    let expired = host.expired.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| host);
    vcx.refresh().expect("initial timer draw");
    let _initial = vcx.update(|w, _| w.find_by_label("Expires in 0:02").bounds());

    for _ in 0..12 {
        vcx.executor().advance_clock(Duration::from_millis(250));
        vcx.run_until_parked();
        vcx.refresh().expect("timer tick");
    }

    assert_eq!(*expired.borrow(), 1);
    assert_eq!(denied.borrow().as_slice(), &[DenyReason::Timeout]);
    let _resolved = vcx.update(|w, _| w.find_by_label("Expired · just now").bounds());
}

#[gpui_kit::test]
fn card_actions_compact_and_narrow_layouts_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let mut host_card = Host::new("ap-card-actions");
    host_card.actions = ApprovalActions::Card;
    let (_, vcx_card) = cx.add_window_view(move |_, _| host_card);
    vcx_card.refresh().expect("card actions draw");

    let mut host_compact = Host::new("ap-compact");
    host_compact.width = 360.0;
    let (_, vcx_compact) = cx.add_window_view(move |_, _| host_compact);
    vcx_compact.refresh().expect("compact draw");

    let mut host_narrow = Host::new("ap-narrow");
    host_narrow.width = 320.0;
    let (_, vcx_narrow) = cx.add_window_view(move |_, _| host_narrow);
    vcx_narrow.refresh().expect("narrow draw");
}

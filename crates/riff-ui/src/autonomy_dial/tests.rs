use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement as _,
    Render, SharedString, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
    test::TestQueryExt as _,
};

use super::style::brand_icon_image;
use super::{ActionIcon, ActionRisk, AgentAction, AutonomyDial, AutonomyLevel, asks_first};

#[test]
fn asks_first_matches_level_risk_and_pinned_rules() {
    let safe = AgentAction::new("notes", "Save notes", ActionRisk::Safe);
    let risky = AgentAction::new("email", "Send email", ActionRisk::Risky);
    let destructive = AgentAction::new("spend", "Issue refund", ActionRisk::Destructive);
    let pinned = vec![SharedString::from("spend")];

    // AlwaysAsk: everything asks
    assert!(asks_first(&safe, AutonomyLevel::AlwaysAsk, &[]));
    assert!(asks_first(&risky, AutonomyLevel::AlwaysAsk, &[]));
    assert!(asks_first(&destructive, AutonomyLevel::AlwaysAsk, &[]));

    // IfRisky: safe runs on its own unless pinned; risky/destructive ask
    assert!(!asks_first(&safe, AutonomyLevel::IfRisky, &[]));
    assert!(asks_first(
        &safe,
        AutonomyLevel::IfRisky,
        &[SharedString::from("notes")]
    ));
    assert!(asks_first(&risky, AutonomyLevel::IfRisky, &[]));
    assert!(asks_first(&destructive, AutonomyLevel::IfRisky, &[]));

    // FullAuto: everything runs unless pinned
    assert!(!asks_first(&safe, AutonomyLevel::FullAuto, &[]));
    assert!(!asks_first(&risky, AutonomyLevel::FullAuto, &[]));
    assert!(!asks_first(&destructive, AutonomyLevel::FullAuto, &[]));
    assert!(asks_first(&destructive, AutonomyLevel::FullAuto, &pinned));
}

#[test]
fn level_labels_descriptions_and_roundtrip() {
    assert_eq!(AutonomyLevel::AlwaysAsk.label(), "Always ask");
    assert_eq!(
        AutonomyLevel::AlwaysAsk.description(),
        "Nothing happens without your OK"
    );
    assert_eq!(AutonomyLevel::IfRisky.label(), "If risky");
    assert_eq!(
        AutonomyLevel::IfRisky.description(),
        "Safe actions run, risky ones wait for you"
    );
    assert_eq!(AutonomyLevel::FullAuto.label(), "Full auto");
    assert_eq!(
        AutonomyLevel::FullAuto.description(),
        "Everything runs, except what you locked"
    );
    for (n, lvl) in [
        (0, AutonomyLevel::AlwaysAsk),
        (1, AutonomyLevel::IfRisky),
        (2, AutonomyLevel::FullAuto),
    ] {
        assert_eq!(lvl.as_u8(), n);
        assert_eq!(AutonomyLevel::from_u8(n), Some(lvl));
    }
    assert_eq!(AutonomyLevel::from_u8(3), None);
}

#[test]
fn brand_icons_rasterize_cleanly() {
    assert!(brand_icon_image(ActionIcon::Dot, false).is_none());
    for icon in [
        ActionIcon::Notion,
        ActionIcon::Gmail,
        ActionIcon::HubSpot,
        ActionIcon::Drive,
        ActionIcon::Stripe,
    ] {
        for dark in [false, true] {
            let img = brand_icon_image(icon, dark).expect("brand raster");
            assert_eq!(img.frame_count(), 1);
        }
    }
}

fn press_key(vcx: &mut VisualTestContext, key: &str) {
    let ks = vcx.update(|_, cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    vcx.simulate_event(KeyDownEvent {
        keystroke: ks.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    vcx.simulate_event(KeyUpEvent { keystroke: ks });
    vcx.refresh().expect("redraw after key");
}

struct Host {
    levels: Rc<RefCell<Vec<AutonomyLevel>>>,
    pinned_log: Rc<RefCell<Vec<Vec<SharedString>>>>,
    width: f32,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let levels = self.levels.clone();
        let pins = self.pinned_log.clone();
        let actions = vec![
            AgentAction::new("notes", "Save meeting notes", ActionRisk::Safe)
                .detail("Write summaries to the team workspace")
                .icon(ActionIcon::Notion),
            AgentAction::new("email", "Send client email", ActionRisk::Risky)
                .detail("Replies directly from your inbox")
                .icon(ActionIcon::Gmail),
            AgentAction::new("spend", "Issue refunds", ActionRisk::Destructive)
                .detail("Moves funds back to customer cards")
                .icon(ActionIcon::Stripe),
        ];
        div().w(px(self.width)).p(px(8.)).child(
            AutonomyDial::new("adl-test", actions)
                .default_level(AutonomyLevel::IfRisky)
                .default_pinned(["spend"])
                .width(px(self.width))
                .on_level_change(move |lvl, _, _| {
                    levels.borrow_mut().push(lvl);
                })
                .on_pinned_change(move |ids, _, _| {
                    pins.borrow_mut().push(ids.to_vec());
                }),
        )
    }
}

#[gpui_kit::test]
fn segmented_clicks_arrow_keys_and_pin_toggle_work(cx: &mut TestAppContext) {
    let levels = Rc::new(RefCell::new(Vec::new()));
    let pinned_log = Rc::new(RefCell::new(Vec::new()));
    let levels_c = levels.clone();
    let pinned_c = pinned_log.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        levels: levels_c,
        pinned_log: pinned_c,
        width: 400.0,
    });

    vcx.refresh().expect("initial draw");

    // Click "Full auto" radio button
    let full_bounds = vcx.update(|w, _| w.find_by_label("Full auto").bounds());
    vcx.simulate_click(full_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after clicking Full auto");
    assert_eq!(levels.borrow().as_slice(), &[AutonomyLevel::FullAuto]);

    // Click "Always ask" and then navigate right via arrow key to "If risky"
    let ask_bounds = vcx.update(|w, _| w.find_by_label("Always ask").bounds());
    vcx.simulate_click(ask_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after clicking Always ask");
    assert_eq!(
        levels.borrow().as_slice(),
        &[AutonomyLevel::FullAuto, AutonomyLevel::AlwaysAsk]
    );

    // Focus the radio button via click and press right arrow -> moves to IfRisky
    press_key(vcx, "right");
    assert_eq!(
        levels.borrow().last().copied(),
        Some(AutonomyLevel::IfRisky)
    );

    // Toggle pin on "Issue refunds" (currently locked -> unlocks it)
    let unlock_bounds = vcx.update(|w, _| w.find_by_label("Unlock Issue refunds").bounds());
    vcx.simulate_click(unlock_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after unlocking spend");
    assert_eq!(
        pinned_log.borrow().last().unwrap(),
        &Vec::<SharedString>::new()
    );

    // Lock it back
    let lock_bounds = vcx.update(|w, _| w.find_by_label("Lock Issue refunds").bounds());
    vcx.simulate_click(lock_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after relocking spend");
    assert_eq!(
        pinned_log.borrow().last().unwrap(),
        &vec![SharedString::from("spend")]
    );
}

#[gpui_kit::test]
fn narrow_width_renders_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(|_, _| Host {
        levels: Rc::new(RefCell::new(Vec::new())),
        pinned_log: Rc::new(RefCell::new(Vec::new())),
        width: 320.0,
    });
    vcx.refresh().expect("narrow draws");
}

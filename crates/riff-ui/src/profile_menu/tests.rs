use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, TestAppContext, Window, div,
    point, px,
};

use super::{ProfileBuiltinIcon, ProfileMenu, ProfileMenuItem, ProfileSetup, default_items};
use crate::init;

#[test]
fn default_items_match_reference() {
    let items = default_items();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0].id, "settings");
    assert_eq!(items[1].id, "docs");
    assert_eq!(items[2].id, "apps");
    assert_eq!(items[2].badge.as_deref(), Some("New"));
    assert_eq!(items[3].id, "logout");
}

struct Harness {
    picked: Rc<RefCell<Vec<String>>>,
    continued: Rc<RefCell<usize>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        let picked2 = self.picked.clone();
        let continued = self.continued.clone();
        div().child(
            ProfileMenu::new("pm-test", "Lena Hartmann", "lena.hartmann@fastmail.com")
                .w(px(320.))
                .items(vec![
                    ProfileMenuItem::new("settings", "Settings")
                        .icon(ProfileBuiltinIcon::Settings)
                        .on_select(move |_, _| picked.borrow_mut().push("settings".into())),
                    ProfileMenuItem::new("logout", "Logout")
                        .icon(ProfileBuiltinIcon::Logout)
                        .on_select(move |_, _| picked2.borrow_mut().push("logout".into())),
                ])
                .setup(
                    ProfileSetup::new(3, 5)
                        .next("Add a profile photo")
                        .on_continue(move |_, _| *continued.borrow_mut() += 1),
                ),
        )
    }
}

#[gpui_kit::test]
fn clicking_item_and_next_step_fires_callbacks(cx: &mut TestAppContext) {
    cx.update(init);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let continued = Rc::new(RefCell::new(0));
    let (_, cx) = cx.add_window_view({
        let picked = picked.clone();
        let continued = continued.clone();
        move |_, _| Harness { picked, continued }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // Header: tray 6 + card 16 + user 54 = 76; first item center y ≈ 76 + 18 = 94
    cx.simulate_click(point(px(120.), px(94.)), Modifiers::default());
    assert_eq!(picked.borrow().as_slice(), &["settings"]);

    // Second item center y ≈ 94 + 38 = 132
    cx.simulate_click(point(px(120.), px(132.)), Modifiers::default());
    assert_eq!(picked.borrow().as_slice(), &["settings", "logout"]);

    // Setup "Next:" row is near the bottom of the tray (card ends around 160; next btn y ≈ 208)
    cx.simulate_click(point(px(120.), px(208.)), Modifiers::default());
    assert_eq!(*continued.borrow(), 1);
}

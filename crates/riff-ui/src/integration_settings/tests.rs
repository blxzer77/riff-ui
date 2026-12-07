use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn domain_validation_and_key_masking_match_spec() {
    assert_eq!(
        clean_site_url("  https://lumen-studio.com/  "),
        "lumen-studio.com"
    );
    assert_eq!(
        clean_site_url("HTTP://Shop.Example.io///"),
        "Shop.Example.io"
    );
    assert!(is_valid_domain(""));
    assert!(is_valid_domain("lumen-studio.com"));
    assert!(is_valid_domain("sub.lumen-studio.co.uk"));
    assert!(!is_valid_domain("localhost"));
    assert!(!is_valid_domain("-bad.com"));
    assert!(!is_valid_domain("bad.c"));
    assert!(!is_valid_domain("bad..com"));

    assert_eq!(mask_api_key("short"), "••••••••••••••");
    assert_eq!(
        mask_api_key("rk_demo_4a8b9c2d1e5f6a7b8c9d0e1f2a3b4c5d"),
        "rk_demo_••••••••••••••4c5d"
    );
}

#[gpui_kit::test]
fn generate_key_save_and_toggle_interactions_work(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let saved: Rc<RefCell<Option<IntegrationValues>>> = Rc::new(RefCell::new(None));
    let toggled: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let saved_cb = saved.clone();
    let toggled_cb = toggled.clone();

    struct Host {
        saved: Rc<RefCell<Option<IntegrationValues>>>,
        toggled: Rc<RefCell<Vec<bool>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let s = self.saved.clone();
            let t = self.toggled.clone();
            div().w(px(560.)).child(
                IntegrationSettings::new("is-test", "Shopify store")
                    .count(128)
                    .meta("Connected on March 4, 2026")
                    .default_values(
                        IntegrationValues::default()
                            .site_url("lumen-studio.com")
                            .time_zone("(GMT +01:00) Berlin"),
                    )
                    .on_generate_key(|| "sk_live_test_0000111122223333".to_owned())
                    .on_save(move |v, _, _| *s.borrow_mut() = Some(v.clone()))
                    .on_toggle(move |en, _, _| t.borrow_mut().push(en)),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        saved: saved_cb,
        toggled: toggled_cb,
    });
    vcx.refresh().expect("initial draw");

    // 1. Click "Generate a new API key" -> reveals key & opens Save bar
    let gen_b = vcx.update(|w, _| w.find_by_label("Generate a new API key").bounds());
    vcx.simulate_click(gen_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after generate");

    let save_b = vcx.update(|w, _| w.find_by_label("Save").bounds());
    vcx.simulate_click(save_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after save");
    let committed = saved.borrow().clone().expect("on_save fired");
    assert_eq!(
        committed.api_key.as_deref(),
        Some("sk_live_test_0000111122223333")
    );

    // 2. Toggle sync off -> fires on_toggle(false) and hides Save/card
    let sw_b = vcx.update(|w, _| w.find_by_label("Shopify store sync").bounds());
    vcx.simulate_click(sw_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after toggle");
    assert_eq!(*toggled.borrow(), vec![false]);
    assert!(vcx.update(|w, _| w.find_all_by_label("Regenerate").is_empty()));
}

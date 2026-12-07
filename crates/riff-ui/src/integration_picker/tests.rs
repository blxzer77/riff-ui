use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn tile_tone_classification_matches_spec() {
    assert_eq!(classify_tile_tone(None), TileTone::Ink);
    assert_eq!(classify_tile_tone(Some("")), TileTone::Ink);
    assert_eq!(classify_tile_tone(Some("#000")), TileTone::Ink);
    assert_eq!(classify_tile_tone(Some("#000000")), TileTone::Ink);
    assert_eq!(classify_tile_tone(Some("#fff")), TileTone::Light);
    assert_eq!(classify_tile_tone(Some("#FFFFFF")), TileTone::Light);
    assert!(matches!(
        classify_tile_tone(Some("#5E6AD2")),
        TileTone::Brand(_)
    ));
}

#[test]
fn search_filters_by_name_domain_and_category() {
    let items = default_integrations();
    assert_eq!(filter_integrations(&items, "").len(), 10);
    assert_eq!(filter_integrations(&items, "linear.app").len(), 1);
    assert_eq!(filter_integrations(&items, "project management").len(), 2);
    assert!(filter_integrations(&items, "nonexistent").is_empty());
}

#[test]
fn cubic_bezier_is_bounded_and_monotonic() {
    let a = cubic_bezier_y(0.22, 1.0, 0.36, 1.0, 0.0);
    let b = cubic_bezier_y(0.22, 1.0, 0.36, 1.0, 0.5);
    let c = cubic_bezier_y(0.22, 1.0, 0.36, 1.0, 1.0);
    assert!(a.abs() < 1e-4);
    assert!(b > 0.7 && b < 0.99);
    assert!((c - 1.0).abs() < 1e-4);
}

#[gpui_kit::test]
fn select_toggle_explore_and_back_interactions_work(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let toggles: Rc<RefCell<Vec<(String, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let explored: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let backs: Rc<RefCell<usize>> = Rc::new(RefCell::new(0));

    struct Host {
        toggles: Rc<RefCell<Vec<(String, bool)>>>,
        explored: Rc<RefCell<Vec<String>>>,
        backs: Rc<RefCell<usize>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let t = self.toggles.clone();
            let e = self.explored.clone();
            let b = self.backs.clone();
            div().w(px(640.)).child(
                IntegrationPicker::new("ip-test")
                    .pin(IntegrationPickerPin {
                        freeze: Some(Duration::from_millis(2700)),
                    })
                    .on_toggle(move |id, on, _, _| t.borrow_mut().push((id.to_owned(), on)))
                    .on_explore(move |id, _, _| e.borrow_mut().push(id.to_owned()))
                    .on_back(move |_, _| *b.borrow_mut() += 1),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        toggles: toggles.clone(),
        explored: explored.clone(),
        backs: backs.clone(),
    });
    vcx.refresh().expect("initial draw");

    // 1. Select Figma (initially available)
    let figma_b = vcx.update(|w, _| w.find_by_label("Figma").bounds());
    vcx.simulate_click(figma_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after select figma");

    // 2. Toggle Figma connection switch ON
    let sw_b = vcx.update(|w, _| w.find_by_label("Connect Figma").bounds());
    vcx.simulate_click(sw_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after toggle");
    assert_eq!(*toggles.borrow(), vec![("figma".to_owned(), true)]);

    // 3. Click Explore button
    let exp_b = vcx.update(|w, _| w.find_by_label("Explore Figma").bounds());
    vcx.simulate_click(exp_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after explore");
    assert_eq!(*explored.borrow(), vec!["figma".to_owned()]);

    // 4. Click Back button
    let back_b = vcx.update(|w, _| w.find_by_label("Back").bounds());
    vcx.simulate_click(back_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after back");
    assert_eq!(*backs.borrow(), 1);
}

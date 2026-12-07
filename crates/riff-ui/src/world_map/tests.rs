use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn continent_ids_and_paths_are_valid() {
    for c in Continent::ALL {
        assert_eq!(Continent::from_id(c.id()), Some(c));
        assert!(!c.path().is_empty());
        assert!(
            crate::map_render::path_arc_length(crate::map_render::first_subpath(c.path())) > 50.0
        );
    }
}

#[gpui_kit::test]
fn switcher_opens_and_changes_continent(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let picked: Rc<RefCell<Vec<Continent>>> = Rc::new(RefCell::new(Vec::new()));
    let p_cb = picked.clone();

    struct Host {
        picked: Rc<RefCell<Vec<Continent>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.picked.clone();
            div().w(px(540.)).child(
                WorldMapContinental::new("wm-test")
                    .default_continent(Continent::Europe)
                    .on_continent_change(move |c, _, _| log.borrow_mut().push(c))
                    .pin(WorldMapPin {
                        freeze: Some(Duration::from_millis(2500)),
                        ..Default::default()
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { picked: p_cb });
    vcx.refresh().expect("draw");

    let trig_b = vcx.update(|w, _| w.find_by_label("Continent: Europe").bounds());
    vcx.simulate_click(trig_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("open");

    let asia_b = vcx.update(|w, _| w.find_by_label("Asia").bounds());
    vcx.simulate_click(asia_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("picked");

    assert_eq!(*picked.borrow(), vec![Continent::Asia]);
    assert!(!vcx.update(|w, _| w.find_all_by_label("Continent: Asia").is_empty()));
}

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn region_ids_and_perimeters_are_valid() {
    for r in MapRegion::ALL {
        assert_eq!(MapRegion::from_id(r.id()), Some(r));
        let (land, neighbors, perim, fade) = r.geometry();
        assert!(!land.is_empty());
        assert!(!neighbors.is_empty());
        assert!(crate::map_render::path_arc_length(perim) > 100.0);
        assert!(fade.2 > 100.0);
    }
}

#[gpui_kit::test]
fn switcher_opens_and_changes_region(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let picked: Rc<RefCell<Vec<MapRegion>>> = Rc::new(RefCell::new(Vec::new()));
    let p_cb = picked.clone();

    struct Host {
        picked: Rc<RefCell<Vec<MapRegion>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.picked.clone();
            div().w(px(540.)).child(
                RegionDach::new("rd-test")
                    .default_region(MapRegion::Dach)
                    .on_region_change(move |r, _, _| log.borrow_mut().push(r))
                    .pin(RegionDachPin {
                        freeze: Some(Duration::from_millis(2500)),
                        ..Default::default()
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { picked: p_cb });
    vcx.refresh().expect("draw");

    let trig_b = vcx.update(|w, _| w.find_by_label("Region: DACH").bounds());
    vcx.simulate_click(trig_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("open");

    let jp_b = vcx.update(|w, _| w.find_by_label("Japan").bounds());
    vcx.simulate_click(jp_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("picked");

    assert_eq!(*picked.borrow(), vec![MapRegion::Jp]);
    assert!(!vcx.update(|w, _| w.find_all_by_label("Region: Japan").is_empty()));
}

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, point,
    px,
};

use super::style::{
    Look, RAST_H, RAST_W, build_window_glow, edge_mask, render_tab_overload_image, shimmer_mix,
};
use super::*;
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn edge_mask_fades_right_and_bottom_thirty_percent() {
    assert!((edge_mask(0.0, 0.0) - 1.0).abs() < 1e-5);
    assert!((edge_mask(252.0, 168.0) - 1.0).abs() < 1e-5);
    assert!((edge_mask(306.0, 100.0) - 0.5).abs() < 1e-3);
    assert!((edge_mask(100.0, 204.0) - 0.5).abs() < 1e-3);
    assert!((edge_mask(360.0, 120.0) - 0.0).abs() < 1e-5);
    assert!((edge_mask(180.0, 240.0) - 0.0).abs() < 1e-5);
}

#[test]
fn shimmer_and_frame_rasterization_match_dimensions() {
    assert!((shimmer_mix(0.0) - 0.0).abs() < 1e-4);
    assert!((shimmer_mix(1200.0) - 1.0).abs() < 1e-4);
    assert!((shimmer_mix(2400.0) - 0.0).abs() < 1e-4);

    let light = Look::resolve(&RiffTheme::new(ThemeMode::Light));
    let dark = Look::resolve(&RiffTheme::new(ThemeMode::Dark));

    let glow3 = build_window_glow(3);
    let img_l = render_tab_overload_image(&light, 3, 0.0, &glow3);
    let img_d = render_tab_overload_image(&dark, 3, 0.5, &glow3);
    assert_eq!(img_l.size(0).width.0 as u32, RAST_W);
    assert_eq!(img_l.size(0).height.0 as u32, RAST_H);
    assert_eq!(img_d.size(0).width.0 as u32, RAST_W);
    assert_eq!(img_d.size(0).height.0 as u32, RAST_H);
}

#[gpui_kit::test]
fn hovering_window_zones_shifts_active_highlight(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let active_log: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
    let log_init = active_log.clone();

    struct Host {
        log: Rc<RefCell<Vec<u8>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            div().p_4().child(
                TabOverload::new("to-test")
                    .width(px(360.))
                    .on_active_change(move |n, _, _| log.borrow_mut().push(n))
                    .pin(TabOverloadPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log: log_init });
    vcx.refresh().expect("initial draw");

    let w1 = vcx.update(|w, _| w.find_by_label("Window 1").bounds());
    let w2 = vcx.update(|w, _| w.find_by_label("Window 2").bounds());
    let root = vcx.update(|w, _| w.find_by_label(style::DEFAULT_LABEL).bounds());
    assert!((root.size.width.as_f32() - 360.0).abs() < 1.0);
    assert!((root.size.height.as_f32() - 240.0).abs() < 1.0);

    vcx.simulate_mouse_move(w1.center(), None, Modifiers::default());
    vcx.refresh().expect("hover w1");
    vcx.simulate_mouse_move(w2.center(), None, Modifiers::default());
    vcx.refresh().expect("hover w2");
    vcx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
    vcx.refresh().expect("leave");

    assert_eq!(*active_log.borrow(), vec![1, 2, 3]);
}

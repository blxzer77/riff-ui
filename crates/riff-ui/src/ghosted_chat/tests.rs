use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, point,
    px,
};

use super::style::{DEFAULT_LABEL, alert_glow_image, arrival_opacities};
use super::*;

#[test]
fn arrival_schedule_and_alert_glow_cache_work() {
    assert_eq!(arrival_opacities(0.0, true), [1.0; 5]);

    let early = arrival_opacities(700.0, false);
    assert_eq!(early[0], 1.0);
    assert!(early[1] > 0.0 && early[1] < 1.0);
    assert_eq!(early[2], 0.0);

    let done = arrival_opacities(4000.0, false);
    assert_eq!(done, [1.0; 5]);

    assert_eq!(alert_glow_image(false).size(0).width.0, 136);
    assert_eq!(alert_glow_image(true).size(0).height.0, 94);
}

#[gpui_kit::test]
fn hover_reveals_and_hides_thumbs_down_reply(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let hover_log: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));
    let log_init = hover_log.clone();

    struct Host {
        log: Rc<RefCell<Vec<bool>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            div().p_4().child(
                GhostedChat::new("gc-test")
                    .width(px(360.))
                    .on_hover_change(move |h, _, _| log.borrow_mut().push(h))
                    .pin(GhostedChatPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log: log_init });
    vcx.refresh().expect("draw resting");

    let root = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert!((root.size.width.as_f32() - 360.0).abs() < 1.0);
    assert!((root.size.height.as_f32() - 240.0).abs() < 1.0);
    assert!(vcx.update(|w, _| w.find_all_by_label("Thumbs down reply").is_empty()));

    vcx.simulate_mouse_move(root.center(), None, Modifiers::default());
    vcx.refresh().expect("draw hover");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Thumbs down reply").is_empty()));

    vcx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
    vcx.refresh().expect("draw leave");
    assert!(vcx.update(|w, _| w.find_all_by_label("Thumbs down reply").is_empty()));
    assert_eq!(*hover_log.borrow(), vec![true, false]);
}

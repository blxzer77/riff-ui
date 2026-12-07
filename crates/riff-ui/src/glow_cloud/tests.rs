use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, point,
    px,
};

use super::*;

#[test]
fn defaults_and_resting_kinematics_match_spec() {
    assert_eq!(GlowCloudColor::default(), GlowCloudColor::Orange);
    assert_eq!(
        GlowCloudColor::from_id("orange"),
        Some(GlowCloudColor::Orange)
    );
    assert_eq!(GlowCloudColor::from_id("blue"), Some(GlowCloudColor::Blue));
    assert_eq!(GlowCloudColor::from_id("green"), None);

    let (float_y, lift, scale_x, opacity) = float_kinematics(0.0);
    assert!(float_y.abs() < 1e-5);
    assert!((lift - 0.5).abs() < 1e-5);
    assert!((scale_x - 0.94).abs() < 1e-5);
    assert!((opacity - 0.29).abs() < 1e-5);

    let (sx, sy, wink_r) = squish_and_wink(0.12);
    assert!(sx > 1.0 && sy < 1.0);
    assert!(wink_r < 0.2);
    assert_eq!(squish_and_wink(0.5), (1.0, 1.0, 1.0));
}

#[test]
fn palettes_differ_across_color_mode_and_background() {
    let lo_bg = CloudPalette::resolve(GlowCloudColor::Orange, false, true);
    let do_bg = CloudPalette::resolve(GlowCloudColor::Orange, true, true);
    let lb_no = CloudPalette::resolve(GlowCloudColor::Blue, false, false);
    let db_no = CloudPalette::resolve(GlowCloudColor::Blue, true, false);
    assert_ne!(lo_bg.sky_top, do_bg.sky_top);
    assert_ne!(lb_no.halo, db_no.halo);
    assert_ne!(lo_bg.body_1, lb_no.body_1);
    assert!((lo_bg.shadow[3] - 0.36).abs() < 1e-4);
    assert!((lb_no.shadow[3] - 0.55).abs() < 1e-4);
}

#[gpui_kit::test]
fn pointer_move_updates_gaze_and_click_triggers_squish(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let clicks = Rc::new(Cell::new(0usize));
    let clicks_cb = clicks.clone();

    struct Host {
        clicks: Rc<Cell<usize>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.clicks.clone();
            div().p(px(16.)).child(
                GlowCloud::new("gc-test")
                    .size(px(240.))
                    .on_click(move |_, _| log.set(log.get() + 1))
                    .pin(GlowCloudPin {
                        freeze: Some(Duration::ZERO),
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { clicks: clicks_cb });
    vcx.refresh().expect("draw");

    let cloud_b = vcx.update(|w, _| w.find_by_label(DEFAULT_LABEL).bounds());
    assert_eq!(LAST_PROBE.get().click_count, 0);
    assert!(LAST_PROBE.get().gaze.0.abs() < 1e-3);

    // Move pointer towards bottom-right quadrant of the cloud
    let look_pt = point(cloud_b.right() - px(10.), cloud_b.bottom() - px(20.));
    vcx.simulate_mouse_move(look_pt, None, Modifiers::none());
    vcx.refresh().expect("after move");
    let after_move = LAST_PROBE.get();
    assert!(
        after_move.gaze.0 > 4.0 && after_move.gaze.1 > 2.0,
        "expected gaze toward bottom-right, got {:?}",
        after_move.gaze
    );

    // Click cloud -> fires callback and activates squish/wink
    vcx.simulate_click(cloud_b.center(), Modifiers::none());
    vcx.refresh().expect("after click");
    assert_eq!(clicks.get(), 1);
    let after_click = LAST_PROBE.get();
    assert_eq!(after_click.click_count, 1);
    assert!(after_click.squish_active);
}

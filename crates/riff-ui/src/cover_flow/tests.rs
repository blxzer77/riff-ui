use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Role, Styled as _, Window, div,
    point, px,
};

use super::style::{
    CardTransform, CoverPreset, Look, RenderStageParams, StageMetrics, hit_test_card,
    render_stage_image,
};
use super::*;
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn scale_and_stage_metrics_match_spec() {
    // Default 680px container with 280x280 cards: scale = 680 / (280 * 3.2) = 0.7589286
    let m = StageMetrics::compute(680.0, 280.0, 280.0, true);
    assert!((m.scale - (680.0 / 896.0)).abs() < 1e-5);
    assert_eq!(m.w, 213.0);
    assert_eq!(m.h, 213.0);
    assert_eq!(m.perspective, 759.0);
    assert!((m.pad_top - 213.0 * 0.08).abs() < 1e-4);
    assert!((m.viewport_h - 213.0 * 1.40).abs() < 1e-4);

    // Without reflection: viewport height is h * 1.08
    let no_ref = StageMetrics::compute(680.0, 280.0, 280.0, false);
    assert!((no_ref.viewport_h - 213.0 * 1.08).abs() < 1e-4);

    // Narrow 380px container clamps scale to lower bound 0.5
    let narrow = StageMetrics::compute(380.0, 280.0, 280.0, true);
    assert_eq!(narrow.scale, 0.5);
    assert_eq!(narrow.w, 140.0);
    assert_eq!(narrow.h, 140.0);
    assert_eq!(narrow.perspective, 500.0);

    // Wide 1200px container clamps scale to upper bound 1.0
    let wide = StageMetrics::compute(1200.0, 280.0, 280.0, true);
    assert_eq!(wide.scale, 1.0);
    assert_eq!(wide.w, 280.0);
    assert_eq!(wide.h, 280.0);
    assert_eq!(wide.perspective, 1000.0);

    // Portrait 180x240 in 680px container: 680 / (180 * 3.2) = 1.18 -> clamped to 1.0
    let portrait = StageMetrics::compute(680.0, 180.0, 240.0, true);
    assert_eq!(portrait.scale, 1.0);
    assert_eq!(portrait.w, 180.0);
    assert_eq!(portrait.h, 240.0);
}

#[test]
fn card_transform_and_homography_roundtrip() {
    let metrics = StageMetrics::compute(680.0, 280.0, 280.0, true);

    // Center card (d = 0)
    let c0 = CardTransform::compute(3, 3.0, &metrics, 50.0);
    assert_eq!(c0.d, 0.0);
    assert_eq!(c0.t, 0.0);
    assert_eq!(c0.tx, 0.0);
    assert_eq!(c0.tz, 0.0);
    assert_eq!(c0.rot_y_deg, 0.0);
    assert_eq!(c0.k, 1.0);

    // Right neighbor (d = +1): turns toward center (-50 deg)
    let c_right = CardTransform::compute(4, 3.0, &metrics, 50.0);
    assert_eq!(c_right.t, 1.0);
    assert!((c_right.tx - metrics.gap).abs() < 1e-4);
    assert!((c_right.tz + metrics.depth).abs() < 1e-4);
    assert_eq!(c_right.rot_y_deg, -50.0);
    assert!((c_right.k - 0.92).abs() < 1e-5);

    // Left second neighbor (d = -2): gap + step, deeper scale step
    let c_left2 = CardTransform::compute(1, 3.0, &metrics, 50.0);
    assert!((c_left2.tx + (metrics.gap + metrics.step)).abs() < 1e-4);
    assert_eq!(c_left2.rot_y_deg, 50.0);
    assert!((c_left2.k - (1.0 - 0.08 - 0.015)).abs() < 1e-5);

    // Verify exact forward -> inverse homography roundtrip across cards and angles
    for angle in [50.0_f32, 60.0] {
        for idx in 0..7 {
            let xf = CardTransform::compute(idx, 3.0, &metrics, angle);
            for (u, v) in [
                (0.0, 0.0),
                (-metrics.w * 0.45, -metrics.h * 0.45),
                (metrics.w * 0.45, metrics.h * 0.45),
                (-metrics.w * 0.3, metrics.h * 0.25),
            ] {
                let (sx, sy) = xf.project_point(u, v, &metrics).expect("projects");
                let (u2, v2) = xf.unproject_point(sx, sy, &metrics).expect("unprojects");
                assert!(
                    (u - u2).abs() < 1e-3 && (v - v2).abs() < 1e-3,
                    "roundtrip mismatch for idx={idx} angle={angle}: ({u},{v}) -> ({u2},{v2})"
                );
            }
        }
    }

    // Center hit-test resolves to front cover (3), right side cover resolves to 4
    assert_eq!(
        hit_test_card(metrics.ox, metrics.oy, 7, 3.0, &metrics, 50.0),
        Some(3)
    );
    let (r4_x, r4_y) = c_right
        .project_point(metrics.w * 0.35, 0.0, &metrics)
        .expect("right card point");
    assert_eq!(hit_test_card(r4_x, r4_y, 7, 3.0, &metrics, 50.0), Some(4));
}

#[test]
fn default_items_and_stage_rasterization() {
    let items = default_items();
    assert_eq!(items.len(), 7);
    for (preset, item) in CoverPreset::ALL.iter().zip(items.iter()) {
        assert_eq!(CoverPreset::from_id(preset.id()), Some(*preset));
        assert_eq!(item.id.as_ref(), preset.id());
    }

    let light = Look::resolve(&RiffTheme::new(ThemeMode::Light));
    let dark = Look::resolve(&RiffTheme::new(ThemeMode::Dark));

    for look in [&light, &dark] {
        for reflection in [true, false] {
            let m = StageMetrics::compute(680.0, 280.0, 280.0, reflection);
            let img = render_stage_image(&RenderStageParams {
                items: &items,
                pos: 3.0,
                metrics: &m,
                angle_deg: 50.0,
                reflection,
                look,
                sf: 1.0,
            });
            assert!(img.is_some());
        }
    }
}

#[gpui_kit::test]
fn nav_buttons_ticks_and_keyboard_control_cover_flow(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    let index_log: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));
    let select_log: Rc<RefCell<Vec<(String, usize)>>> = Rc::new(RefCell::new(Vec::new()));

    struct Host {
        index_log: Rc<RefCell<Vec<usize>>>,
        select_log: Rc<RefCell<Vec<(String, usize)>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let il = self.index_log.clone();
            let sl = self.select_log.clone();
            div().p(px(16.)).child(
                CoverFlow::new("cf-test", default_items())
                    .width(px(680.))
                    .on_index_change(move |idx, _, _| il.borrow_mut().push(idx))
                    .on_select(move |item, idx, _, _| {
                        sl.borrow_mut().push((item.id.to_string(), idx));
                    })
                    .pin(CoverFlowPin {
                        freeze: Some(Duration::ZERO),
                        active_index: None,
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        index_log: index_log.clone(),
        select_log: select_log.clone(),
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial draw");

    // Default active index is middle of 7 items: (7 - 1) / 2 = 3 ("Alpenglow")
    assert_eq!(LAST_ACTIVE.get(), 3);
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Region).len()), 1);
    assert_eq!(
        vcx.update(|w, _| w.find_all_by_role(Role::ListBox).len()),
        1
    );

    // Next button: 3 -> 4
    let next_b = vcx.update(|w, _| w.find_by_label("Next").bounds());
    vcx.simulate_click(next_b.center(), Modifiers::none());
    vcx.refresh().expect("after next");
    assert_eq!(LAST_ACTIVE.get(), 4);

    // Previous button: 4 -> 3
    let prev_b = vcx.update(|w, _| w.find_by_label("Previous").bounds());
    vcx.simulate_click(prev_b.center(), Modifiers::none());
    vcx.refresh().expect("after prev");
    assert_eq!(LAST_ACTIVE.get(), 3);

    // Tick button click: jump to index 1 ("Night Drive")
    let tick1_b = vcx.update(|w, _| w.find_by_label("Go to Night Drive").bounds());
    vcx.simulate_click(tick1_b.center(), Modifiers::none());
    vcx.refresh().expect("after tick 1");
    assert_eq!(LAST_ACTIVE.get(), 1);

    // Clicking the front cover on the viewport focuses it and fires on_select
    let vp_b = vcx.update(|w, _| w.find_all_by_role(Role::ListBox)[0].bounds());
    let metrics = StageMetrics::compute(680.0, 280.0, 280.0, true);
    let front_pt = point(
        vp_b.origin.x + px(metrics.ox),
        vp_b.origin.y + px(metrics.oy),
    );
    vcx.simulate_click(front_pt, Modifiers::none());
    vcx.refresh().expect("after center click");
    assert_eq!(*select_log.borrow(), vec![("night-drive".to_owned(), 1)]);

    // Keyboard navigation on the focused viewport: right -> 2, left -> 1, end -> 6, home -> 0
    vcx.simulate_keystrokes("right");
    vcx.refresh().expect("after right");
    assert_eq!(LAST_ACTIVE.get(), 2);

    vcx.simulate_keystrokes("left");
    vcx.refresh().expect("after left");
    assert_eq!(LAST_ACTIVE.get(), 1);

    vcx.simulate_keystrokes("end");
    vcx.refresh().expect("after end");
    assert_eq!(LAST_ACTIVE.get(), 6);

    // Next button at end (index 6) is disabled and does not advance
    let next_end = vcx.update(|w, _| w.find_by_label("Next").bounds());
    vcx.simulate_click(next_end.center(), Modifiers::none());
    vcx.refresh().expect("after disabled next");
    assert_eq!(LAST_ACTIVE.get(), 6);

    // Refocus viewport and press Home -> 0, then Enter -> selects item 0 ("low-tide")
    vcx.simulate_click(front_pt, Modifiers::none());
    vcx.refresh().expect("select 6");
    vcx.simulate_keystrokes("home");
    vcx.refresh().expect("after home");
    assert_eq!(LAST_ACTIVE.get(), 0);

    vcx.simulate_keystrokes("enter");
    vcx.refresh().expect("after enter");
    assert_eq!(
        *select_log.borrow(),
        vec![
            ("night-drive".to_owned(), 1),
            ("moss".to_owned(), 6),
            ("low-tide".to_owned(), 0),
        ]
    );

    // Previous button at index 0 is disabled
    let prev_start = vcx.update(|w, _| w.find_by_label("Previous").bounds());
    vcx.simulate_click(prev_start.center(), Modifiers::none());
    vcx.refresh().expect("after disabled prev");
    assert_eq!(LAST_ACTIVE.get(), 0);

    // Clicking the right side cover (index 1 while active=0) navigates to index 1
    let c1 = CardTransform::compute(1, 0.0, &metrics, 50.0);
    let (side_x, side_y) = c1.project_point(metrics.w * 0.35, 0.0, &metrics).unwrap();
    let side_pt = point(vp_b.origin.x + px(side_x), vp_b.origin.y + px(side_y));
    vcx.simulate_click(side_pt, Modifiers::none());
    vcx.refresh().expect("after side cover click");
    assert_eq!(LAST_ACTIVE.get(), 1);

    assert_eq!(*index_log.borrow(), vec![4, 3, 1, 2, 1, 6, 0, 1]);
}

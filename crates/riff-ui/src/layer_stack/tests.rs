use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Role, Styled as _, Window, div, px,
};
use swash::zeno::PathData as _;

use super::*;

#[test]
fn layer_positions_and_icons_match_spec() {
    let items = default_items();
    assert_eq!(items.len(), 5);
    assert_eq!(items[0].title.as_ref(), "Triggered by events");
    assert_eq!(items[0].hint.as_ref(), "Webhooks");
    assert_eq!(items[4].title.as_ref(), "Traced at every step");
    assert_eq!(items[4].hint.as_ref(), "Logs");

    // active = 0: layer 0 lifts by GAP=34, layers 1..4 stay at TOP + i*STEP
    assert_eq!(layer_y(0, 0, 5), 75.0);
    assert_eq!(layer_y(1, 0, 5), 135.0);
    assert_eq!(layer_y(4, 0, 5), 213.0);

    // active = 2: layers 0..2 lift by GAP+ABOVE=58, layer 2 lifts by GAP=34
    assert_eq!(layer_y(0, 2, 5), 51.0);
    assert_eq!(layer_y(1, 2, 5), 77.0);
    assert_eq!(layer_y(2, 2, 5), 127.0);
    assert_eq!(layer_y(3, 2, 5), 187.0);

    // active = 4 (last): layers 0..4 lift by 58, layer 4 stays at 213
    assert_eq!(layer_y(3, 4, 5), 129.0);
    assert_eq!(layer_y(4, 4, 5), 213.0);

    for item in &items {
        assert_eq!(LayerStackIcon::from_id(item.icon.id()), Some(item.icon));
        for &p in item.icon.paths() {
            assert!(p.commands().next().is_some());
        }
    }

    let light = StackLook::resolve(&RiffTheme::new(crate::theme::ThemeMode::Light));
    let dark = StackLook::resolve(&RiffTheme::new(crate::theme::ThemeMode::Dark));
    for (idx, item) in items.iter().enumerate() {
        assert!(render_stack_image(idx, 5, item.icon, &light, 320, 400).is_some());
        assert!(render_stack_image(idx, 5, item.icon, &dark, 320, 400).is_some());
    }
}

#[gpui_kit::test]
fn tab_clicks_and_arrow_keys_cycle_active_layer(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);
    let changes: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));
    let log_cb = changes.clone();

    struct Host {
        log: Rc<RefCell<Vec<usize>>>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            div().p(px(16.)).child(
                LayerStack::new("ls-test")
                    .width(px(600.))
                    .interval_ms(0)
                    .on_change(move |idx, _, _| log.borrow_mut().push(idx))
                    .pin(LayerStackPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log: log_cb });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("draw");

    assert_eq!(
        vcx.update(|w, _| w.find_all_by_role(Role::TabList).len()),
        1
    );
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Tab).len()), 5);
    assert_eq!(LAST_ACTIVE.get(), 0);

    // Click third tab (index 2)
    let tab2_b = vcx.update(|w, _| w.find_by_label("Connected to your apps").bounds());
    vcx.simulate_click(tab2_b.center(), Modifiers::none());
    vcx.refresh().expect("after click");
    assert_eq!(LAST_ACTIVE.get(), 2);
    assert_eq!(*changes.borrow(), vec![2]);

    // ArrowDown cycles 2 -> 3 -> 4 -> 0, ArrowUp wraps 0 -> 4
    vcx.simulate_keystrokes("down");
    vcx.refresh().expect("down 3");
    vcx.simulate_keystrokes("down");
    vcx.refresh().expect("down 4");
    vcx.simulate_keystrokes("down");
    vcx.refresh().expect("wrap 0");
    vcx.simulate_keystrokes("up");
    vcx.refresh().expect("wrap back 4");

    assert_eq!(LAST_ACTIVE.get(), 4);
    assert_eq!(*changes.borrow(), vec![2, 3, 4, 0, 4]);
}

#[gpui_kit::test]
fn auto_advance_runs_and_stops_after_click(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .p(px(16.))
                .child(LayerStack::new("ls-auto").width(px(600.)).interval_ms(1000))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");
    assert_eq!(LAST_ACTIVE.get(), 0);

    // Auto-advance after 1000ms
    vcx.executor().advance_clock(Duration::from_millis(1000));
    vcx.run_until_parked();
    vcx.refresh().expect("after tick");
    assert_eq!(LAST_ACTIVE.get(), 1);

    // Clicking tab 3 permanently stops auto-advance
    let tab3_b = vcx.update(|w, _| w.find_by_label("Works with any model").bounds());
    vcx.simulate_click(tab3_b.center(), Modifiers::none());
    vcx.refresh().expect("after click");
    assert_eq!(LAST_ACTIVE.get(), 3);

    vcx.executor().advance_clock(Duration::from_millis(2500));
    vcx.run_until_parked();
    vcx.refresh().expect("stayed after click");
    assert_eq!(LAST_ACTIVE.get(), 3);
}

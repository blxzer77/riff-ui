use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::*;

#[test]
fn latency_and_price_formatting_matches_spec() {
    assert_eq!(format_latency(400.0), "0.4s");
    assert_eq!(format_latency(900.0), "0.9s");
    assert_eq!(format_latency(2100.0 * 4.0), "8.4s");
    assert_eq!(format_latency(65_000.0), "1m 05s");
    assert_eq!(format_latency(3_900_000.0), "1h 05m");

    assert_eq!(format_price(0.005), "<$0.01");
    assert_eq!(format_price(0.25), "$0.25");
    assert_eq!(format_price(15.0), "$15");
    assert_eq!(format_price(1200.0), "$1,200");
}

struct Harness {
    picked: Rc<RefCell<Option<String>>>,
    thinking_events: Rc<RefCell<Vec<bool>>>,
    effort_events: Rc<RefCell<Vec<ModelEffort>>>,
}

impl Render for Harness {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        let think = self.thinking_events.clone();
        let eff = self.effort_events.clone();
        div().size_full().p(px(16.)).child(
            ModelPicker::new(
                "mp-test",
                vec![
                    PickerModel::new("opus", "Opus 5.5")
                        .description("Hardest problems")
                        .meters(2, 5, 5)
                        .latency_ms(2100.0)
                        .price_per_m(25.0),
                    PickerModel::new("sonnet", "Sonnet 5.5")
                        .description("Everyday work")
                        .meters(4, 4, 3)
                        .latency_ms(900.0)
                        .price_per_m(15.0),
                ],
            )
            .default_value("sonnet")
            .default_open(true)
            .pin(ModelPickerPin {
                inline_popover: true,
                ..Default::default()
            })
            .on_change(move |id, _, _| {
                *picked.borrow_mut() = Some(id.to_owned());
            })
            .on_thinking_change(move |on, _, _| {
                think.borrow_mut().push(on);
            })
            .on_effort_change(move |lvl, _, _| {
                eff.borrow_mut().push(lvl);
            }),
        )
    }
}

#[gpui_kit::test]
fn toggling_thinking_effort_and_picking_model_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let picked = Rc::new(RefCell::new(None));
    let thinking_events = Rc::new(RefCell::new(Vec::new()));
    let effort_events = Rc::new(RefCell::new(Vec::new()));

    let p = picked.clone();
    let t = thinking_events.clone();
    let e = effort_events.clone();

    let (_, cx) = cx.add_window_view(move |_, _| Harness {
        picked: p,
        thinking_events: t,
        effort_events: e,
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("initial render");

    // Layout from y=16:
    // trigger(30) + gap(6) + pop_pad(4) + card_pad(6) + head(24) = 86
    // opt 0 (Opus 5.5): y = 86..134
    // opt 1 (Sonnet 5.5): y = 135..183
    // settings border + mt(6) + pt(6) = 196
    // Extended thinking row: y = 196..230
    vcx.simulate_click(point(px(140.), px(213.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after thinking toggle");
    assert_eq!(*thinking_events.borrow(), vec![true]);

    // Effort row appears below Extended thinking: y ≈ 232..260; "High" segment is rightmost 58px inside card (x ≈ 245..303)
    vcx.simulate_click(point(px(275.), px(246.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after effort High");
    assert_eq!(*effort_events.borrow(), vec![ModelEffort::High]);

    // Click Opus 5.5 option: y ≈ 110, x ≈ 120
    vcx.simulate_click(point(px(120.), px(110.)), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after pick opus");
    assert_eq!(picked.borrow().as_deref(), Some("opus"));
}

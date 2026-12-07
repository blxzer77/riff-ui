use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{
    ExperimentCard, ExperimentMetric, ExperimentStatus, ExperimentTone, ExperimentTrigger,
    ExperimentVariant, format_lift_pct,
};

#[test]
fn formats_lift_with_true_minus() {
    assert_eq!(format_lift_pct(11.904), "+11.9%");
    assert_eq!(format_lift_pct(-7.506), "−7.5%");
}

struct Host {
    metrics: Rc<RefCell<Vec<String>>>,
    winners: Rc<RefCell<Vec<Option<String>>>>,
    shipped: Rc<RefCell<Vec<String>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let m_log = self.metrics.clone();
        let w_log = self.winners.clone();
        let s_log = self.shipped.clone();
        div().w(px(360.)).p(px(16.)).child(
            ExperimentCard::new(
                "xc-test",
                "Signup button copy",
                [
                    ExperimentMetric::new("conversion", "Conversion")
                        .format(|n| format!("{n:.1}%")),
                    ExperimentMetric::new("revenue", "Revenue").format(|n| format!("${n:.2}")),
                ],
                [
                    ExperimentVariant::new("a", "A", "Start free trial")
                        .control(true)
                        .value("conversion", 4.2)
                        .value("revenue", 18.4),
                    ExperimentVariant::new("b", "B", "Try it free")
                        .value("conversion", 4.7)
                        .value("revenue", 19.1)
                        .confidence("conversion", 96.0),
                ],
            )
            .status(ExperimentStatus::new("Running", ExperimentTone::Green))
            .note("Day 9 of 14")
            .trigger(ExperimentTrigger::Click)
            .default_open(true)
            .on_metric_change(move |id, _, _| m_log.borrow_mut().push(id.to_string()))
            .on_winner_change(move |id, _, _| {
                w_log.borrow_mut().push(id.map(|s| s.to_string()));
            })
            .action(
                |v| format!("Ship {}", v.key).into(),
                move |v, _, _| s_log.borrow_mut().push(v.id.to_string()),
            ),
        )
    }
}

#[gpui_kit::test]
fn switch_metric_pick_winner_and_ship(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let metrics = Rc::new(RefCell::new(Vec::new()));
    let winners = Rc::new(RefCell::new(Vec::new()));
    let shipped = Rc::new(RefCell::new(Vec::new()));
    let m = metrics.clone();
    let w = winners.clone();
    let s = shipped.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        metrics: m,
        winners: w,
        shipped: s,
    });
    vcx.refresh().expect("draw");

    let rev_b = vcx.update(|w, _| w.find_by_label("Revenue").bounds());
    vcx.simulate_click(rev_b.center(), Modifiers::none());
    vcx.refresh().expect("after metric switch");
    assert_eq!(metrics.borrow().as_slice(), &["revenue".to_owned()]);

    let var_b = vcx.update(|w, _| w.find_by_label("Try it free").bounds());
    vcx.simulate_click(var_b.center(), Modifiers::none());
    vcx.refresh().expect("winner picked");
    assert_eq!(winners.borrow().as_slice(), &[Some("b".to_owned())]);

    let ship_b = vcx.update(|w, _| w.find_by_label("Ship B").bounds());
    vcx.simulate_click(ship_b.center(), Modifiers::none());
    assert_eq!(shipped.borrow().as_slice(), &["b".to_owned()]);
}

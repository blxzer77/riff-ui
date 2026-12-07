use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window, div, px,
};

use super::*;

#[test]
fn curve_math_span_formatting_and_pixel_marks_match_spec() {
    let run = PlannedRun::new("briefing", "Morning brief", 480.0, 80_000.0)
        .rise(20.0)
        .half_life(40.0);

    // Smoothstep midpoint at t = rise / 2 => u = 0.5 => 0.25 * (3 - 1) = 0.5
    assert!((run_curve(&run, 10.0, run.peak) - 40_000.0).abs() < 1e-6);
    // Exact peak at t = rise
    assert!((run_curve(&run, 20.0, run.peak) - 80_000.0).abs() < 1e-6);
    // Exact decay formula after peak
    let dt = 30.0_f64;
    let expected = 80_000.0 * 0.5_f64.powf(((dt * dt + 784.0).sqrt() - 28.0) / 40.0);
    assert!((run_curve(&run, 50.0, run.peak) - expected).abs() < 1e-6);

    let span = run_span(&run);
    assert!(span > run.rise && span < 400.0);

    let load = planned_load(std::slice::from_ref(&run), 6, PlannerDay::Weekdays);
    assert_eq!(load.len(), 1440);
    // 08:00 is minute 120 relative to 06:00, peak at minute 140
    assert_eq!(load[119], 0.0);
    assert!((load[140] - 80_000.0).abs() < 1e-6);

    assert_eq!(format_minutes(360.0), "06:00");
    assert_eq!(format_minutes(0.0), "00:00");
    assert_eq!(format_minutes(870.0), "14:30");

    assert_eq!(format_tokens(450.0), "450");
    assert_eq!(format_tokens(82_400.0), "82k");
    assert_eq!(format_tokens(1_540_000.0), "1.5M");
    assert_eq!(format_tokens(12_400_000.0), "12M");

    let g = pixel_mark_grid("briefing");
    for row in g {
        assert_eq!(row[0], row[2]);
    }
    assert_eq!(g, pixel_mark_grid("briefing"));
}

#[test]
fn spread_out_reduces_overlapping_peak() {
    let overlapping = vec![
        PlannedRun::new("a", "Inbox triage", 540.0, 72_000.0)
            .rise(20.0)
            .half_life(45.0),
        PlannedRun::new("b", "Lead enrichment", 550.0, 68_000.0)
            .rise(20.0)
            .half_life(45.0),
    ];
    let peak_before = planned_load(&overlapping, 6, PlannerDay::Weekdays)
        .into_iter()
        .fold(0.0_f64, f64::max);
    let spread = spread_out_runs(&overlapping, 6, PlannerDay::Weekdays, None);
    let peak_after = planned_load(&spread, 6, PlannerDay::Weekdays)
        .into_iter()
        .fold(0.0_f64, f64::max);
    assert!(peak_before > 120_000.0);
    assert!(peak_after < 90_000.0);
}

#[gpui_kit::test]
fn move_fix_add_run_and_spread_out_update_schedule(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    let last_runs: Rc<RefCell<Vec<PlannedRun>>> = Rc::new(RefCell::new(Vec::new()));
    let log = last_runs.clone();

    struct Host {
        log: Rc<RefCell<Vec<PlannedRun>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.log.clone();
            let runs = vec![
                PlannedRun::new("triage", "Inbox triage", 540.0, 74_000.0)
                    .rise(20.0)
                    .half_life(45.0),
                PlannedRun::new("enrich", "Lead enrichment", 550.0, 68_000.0)
                    .rise(20.0)
                    .half_life(45.0),
            ];
            div().w(px(680.)).p(px(12.)).child(
                RateLimitPlanner::new("rlp-test")
                    .width(px(680.))
                    .limit(120_000.0)
                    .default_runs(runs)
                    .on_runs_change(move |next, _, _| {
                        *log.borrow_mut() = next.to_vec();
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host { log });
    vcx.refresh().expect("initial draw");

    // 1. Click "Spread out" to drop peak below 120k
    let spread_b = vcx.update(|w, _| w.find_by_label("Spread out").bounds());
    vcx.simulate_click(spread_b.center(), Modifiers::none());
    vcx.refresh().expect("after spread");
    assert_eq!(last_runs.borrow().len(), 2);
    let spread_peak = planned_load(&last_runs.borrow(), 6, PlannerDay::Weekdays)
        .into_iter()
        .fold(0.0_f64, f64::max);
    assert!(spread_peak <= 120_000.0);

    // 2. Click "+ Add run"
    let add_b = vcx.update(|w, _| w.find_by_label("Add run").bounds());
    vcx.simulate_click(add_b.center(), Modifiers::none());
    vcx.refresh().expect("after add");
    assert_eq!(last_runs.borrow().len(), 3);
}

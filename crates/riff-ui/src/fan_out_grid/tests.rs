use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px,
};

use super::{
    FanOutGrid, FanOutGridPin, FanoutStatus, FanoutTask, GridGeom, compute_metrics, format_cost,
    format_duration,
};

#[test]
fn metrics_eta_and_geometry_match_spec() {
    assert_eq!(format_cost(0.0), "$0");
    assert_eq!(format_cost(0.0002), "<$0.001");
    assert_eq!(format_cost(0.005), "$0.005");
    assert_eq!(format_cost(1.42), "$1.42");
    assert_eq!(format_cost(1450.2), "$1,450");
    assert_eq!(format_duration(850.0), "850ms");
    assert_eq!(format_duration(4200.0), "4.2s");
    assert_eq!(format_duration(28_400.0), "28s");
    assert_eq!(format_duration(95_000.0), "1m 35s");

    let tasks = vec![
        FanoutTask::new("t1", "a.io", FanoutStatus::Done)
            .start(0.0)
            .end(2000.0)
            .cost(0.01),
        FanoutTask::new("t2", "b.io", FanoutStatus::Done)
            .start(0.0)
            .end(4000.0)
            .cost(0.02),
        FanoutTask::new("t3", "c.io", FanoutStatus::Done)
            .start(0.0)
            .end(6000.0)
            .cost(0.03),
        FanoutTask::new("t4", "d.io", FanoutStatus::Running).cost(0.01),
        FanoutTask::new("t5", "e.io", FanoutStatus::Queued),
    ];
    // avg_dur = 4000ms, remaining = 2, eff_workers = 2 -> eta = 4000ms
    let m = compute_metrics(&tasks, Some(2), 10_000.0);
    assert_eq!(m.done, 3);
    assert_eq!(m.running, 1);
    assert_eq!(m.queued, 1);
    assert!(!m.all_done);
    assert_eq!(m.eta, Some(4000.0));
    assert_eq!(m.time_text(), "~4.0s left");

    let done_tasks = vec![
        FanoutTask::new("t1", "a.io", FanoutStatus::Done)
            .start(0.0)
            .end(14_000.0),
    ];
    let md = compute_metrics(&done_tasks, None, 20_000.0);
    assert!(md.all_done);
    assert_eq!(md.time_text(), "Finished in 14s");

    let g = GridGeom::compute(596.0, 48, false);
    assert_eq!(g.cols, 37);
    assert_eq!(g.rows, 2);
    assert_eq!(g.hit_test(6.0, 6.0, 48), Some(0));
    assert_eq!(g.hit_test(6.0, 20.0, 48), Some(37));
}

#[gpui_kit::test]
fn legend_filter_retry_and_cell_selection_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let retried: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let selected: Rc<RefCell<Vec<Option<SharedString>>>> = Rc::new(RefCell::new(Vec::new()));
    let retried_cb = retried.clone();
    let selected_cb = selected.clone();

    struct Host {
        retried: Rc<RefCell<Vec<SharedString>>>,
        selected: Rc<RefCell<Vec<Option<SharedString>>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let r_log = self.retried.clone();
            let s_log = self.selected.clone();
            let tasks = vec![
                FanoutTask::new("t1", "acme.io", FanoutStatus::Done)
                    .worker("w-01")
                    .start(0.0)
                    .end(3200.0)
                    .cost(0.012)
                    .result("420 employees"),
                FanoutTask::new("t2", "broken.dev", FanoutStatus::Failed)
                    .worker("w-02")
                    .start(1000.0)
                    .end(4500.0)
                    .cost(0.008)
                    .attempts(3)
                    .error("HTTP 429 rate limited"),
                FanoutTask::new("t3", "live.app", FanoutStatus::Running)
                    .worker("w-03")
                    .start(5000.0),
            ];
            div().w(px(660.)).p(px(12.)).child(
                FanOutGrid::new("fog-test", tasks)
                    .job("Enrich leads")
                    .workers(4)
                    .now(12_000.0)
                    .width(px(640.))
                    .pin(FanOutGridPin {
                        freeze: Some(Duration::ZERO),
                        ..Default::default()
                    })
                    .on_retry(move |ids, _, _| r_log.borrow_mut().extend(ids.iter().cloned()))
                    .on_select(move |task, _, _| {
                        s_log.borrow_mut().push(task.map(|t| t.id.clone()));
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        retried: retried_cb,
        selected: selected_cb,
    });
    vcx.refresh().expect("initial draw");

    // 1. Click "Retry failed" -> receives ["t2"]
    let retry_b = vcx.update(|w, _| w.find_by_label("Retry failed").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry");
    assert_eq!(retried.borrow().as_slice(), &[SharedString::from("t2")]);

    // 2. Toggle "failed" legend filter on and back off
    let fail_key = vcx.update(|w, _| w.find_by_label("failed").bounds());
    vcx.simulate_click(fail_key.center(), Modifiers::none());
    vcx.refresh().expect("after filter toggle");

    // 3. Click first cell in grid -> selects "t1" and opens tooltip "acme.io"
    let grid_b = vcx.update(|w, _| w.find_by_label("Tasks").bounds());
    vcx.simulate_click(
        gpui_kit::point(grid_b.left() + px(6.), grid_b.top() + px(6.)),
        Modifiers::none(),
    );
    vcx.refresh().expect("after cell click");
    assert_eq!(
        selected.borrow().as_slice(),
        &[Some(SharedString::from("t1"))]
    );
    let _tip = vcx.update(|w, _| w.find_by_label("acme.io").bounds());
}

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::logo_image;
use super::{
    ScheduleDay, ScheduleLogo, ScheduleMode, ScheduledRuns, ScheduledTask, SessionSlot, TaskStat,
    TaskStatIcon, drop_task_at, plan_booked, plan_week,
};

#[test]
fn plan_week_books_splits_and_places_whole_tasks_accurately() {
    let tasks = vec![
        // Booked task that fits in Mon 12:00 (cell 1)
        ScheduledTask::new("b1", "Booked small", 40.0).at(0, 1),
        // Booked large task starting at Tue 17:00 (cell 5): splits 100 + 40 into cells 5 & 6
        ScheduledTask::new("b2", "Booked large", 140.0).at(1, 2),
        // Auto small task (70%): fits whole in now=Tue 12:00 (cell 4)
        ScheduledTask::new("a1", "Auto small", 70.0),
        // Auto small task (50%): won't fit whole in cell 4 (30% left), cell 5 (0% left),
        // fits whole in cell 6 (60% left)!
        ScheduledTask::new("a2", "Auto skips tight", 50.0),
        // Unschedulable task (NaN usage)
        ScheduledTask::new("nan", "Missing usage", f64::NAN),
    ];

    let plan = plan_week(&tasks, 3, 3, SessionSlot::new(1, 1), 100.0, 15.0);

    // b1 booked in cell 1
    let b1: Vec<_> = plan.pieces.iter().filter(|p| p.task_id == "b1").collect();
    assert_eq!(b1.len(), 1);
    assert_eq!((b1[0].cell, b1[0].usage, b1[0].booked), (1, 40.0, true));

    // b2 split across cells 5 (1/2, 100) and 6 (2/2, 40)
    let b2: Vec<_> = plan.pieces.iter().filter(|p| p.task_id == "b2").collect();
    assert_eq!(b2.len(), 2);
    assert_eq!(
        (b2[0].cell, b2[0].usage, b2[0].part, b2[0].parts),
        (5, 100.0, 1, 2)
    );
    assert_eq!(
        (b2[1].cell, b2[1].usage, b2[1].part, b2[1].parts),
        (6, 40.0, 2, 2)
    );

    // a1 in cell 4 (now_cell)
    let a1: Vec<_> = plan.pieces.iter().filter(|p| p.task_id == "a1").collect();
    assert_eq!(a1.len(), 1);
    assert_eq!((a1[0].cell, a1[0].usage, a1[0].booked), (4, 70.0, false));

    // a2 skips cell 4 (rem 30 < 50) & cell 5 (rem 0) -> lands whole in cell 6 (rem 60 >= 50)
    let a2: Vec<_> = plan.pieces.iter().filter(|p| p.task_id == "a2").collect();
    assert_eq!(a2.len(), 1);
    assert_eq!((a2[0].cell, a2[0].usage), (6, 50.0));

    // NaN task stays unplaced
    assert_eq!(plan.unplaced, vec![SharedString::from("nan")]);
}

#[test]
fn drop_task_at_allows_splitting_wraps_and_rejects_full_start_cell() {
    let tasks = vec![
        ScheduledTask::new("t1", "Card 1", 40.0).at(1, 1),
        ScheduledTask::new("t2", "Card 2", 40.0).at(1, 1),
        ScheduledTask::new("t3", "To drop", 60.0),
        ScheduledTask::new("t4", "Existing", 70.0).at(2, 2),
    ];
    let booked = plan_booked(&tasks, 3, 3, SessionSlot::new(1, 1), 100.0, 15.0);

    // Cell 4 (Tue 12:00) already has 2 cards (MAX_PER_CELL) -> dropping t3 on cell 4 fails
    assert!(
        drop_task_at(
            &booked.pieces,
            &tasks,
            "t3",
            4,
            3,
            3,
            SessionSlot::new(1, 1),
            100.0,
            15.0,
        )
        .is_none()
    );

    // Dropping 60% t3 onto cell 8 (Wed 17:00, rem 30%) splits 30% in cell 8 and wraps to cell 5 (30%)!
    let dropped = drop_task_at(
        &booked.pieces,
        &tasks,
        "t3",
        8,
        3,
        3,
        SessionSlot::new(1, 1),
        100.0,
        15.0,
    )
    .expect("drop wraps around from cell 8 to cell 5");
    let t3_pieces: Vec<_> = dropped.iter().filter(|p| p.task_id == "t3").collect();
    assert_eq!(t3_pieces.len(), 2);
    assert_eq!(
        (t3_pieces[0].cell, t3_pieces[0].usage, t3_pieces[0].part),
        (8, 30.0, 1)
    );
    assert_eq!(
        (t3_pieces[1].cell, t3_pieces[1].usage, t3_pieces[1].part),
        (5, 30.0, 2)
    );
}

#[test]
fn brand_logos_rasterize_cleanly_in_light_and_dark() {
    for logo in [
        ScheduleLogo::Claude,
        ScheduleLogo::OpenAi,
        ScheduleLogo::Gemini,
        ScheduleLogo::Grok,
        ScheduleLogo::Slack,
        ScheduleLogo::GitHub,
        ScheduleLogo::Notion,
        ScheduleLogo::Stripe,
    ] {
        for dark in [false, true] {
            let img = logo_image(&logo, dark).expect("rasterized logo");
            assert_eq!(img.frame_count(), 1);
        }
    }
}

struct Host {
    width: f32,
    default_mode: ScheduleMode,
    scheduled_counts: Rc<RefCell<Vec<usize>>>,
    placed: Rc<RefCell<Vec<(SharedString, SessionSlot)>>>,
    moved: Rc<RefCell<Vec<(SharedString, SessionSlot, SessionSlot)>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let scheduled_counts = self.scheduled_counts.clone();
        let placed = self.placed.clone();
        let moved = self.moved.clone();

        let tasks = vec![
            ScheduledTask::new("t1", "Audit auth tokens", 45.0)
                .agent("Claude")
                .detail("OAuth refresh")
                .logo(ScheduleLogo::Claude)
                .stat(TaskStat::new(TaskStatIcon::Files, "8"))
                .at(0, 1),
            ScheduledTask::new("t2", "Sync billing webhooks", 65.0)
                .agent("Codex")
                .detail("Stripe v2")
                .logo(ScheduleLogo::OpenAi)
                .stat(TaskStat::new(TaskStatIcon::Pr, "2"))
                .at(1, 1),
            ScheduledTask::new("t3", "Triage support inbox", 35.0)
                .agent("Claude")
                .detail("Tier-1 queue")
                .logo(ScheduleLogo::Claude)
                .stat(TaskStat::new(TaskStatIcon::Messages, "14")),
            ScheduledTask::new("t4", "Draft v2.4 changelog", 30.0)
                .agent("Gemini")
                .detail("Release notes")
                .logo(ScheduleLogo::Gemini)
                .stat(TaskStat::new(TaskStatIcon::Tests, "12")),
        ];

        div().p(px(8.)).child(
            ScheduledRuns::new("sch-test", tasks)
                .days([
                    ScheduleDay::new("Mon").date("12"),
                    ScheduleDay::new("Tue").date("13"),
                    ScheduleDay::new("Wed").date("14"),
                ])
                .sessions(["07:00", "12:00", "17:00"])
                .now(1, 1)
                .default_mode(self.default_mode)
                .w(px(self.width))
                .on_scheduled(move |plan, _, _| {
                    scheduled_counts.borrow_mut().push(plan.pieces.len());
                })
                .on_place(move |task, slot, _, _| {
                    placed.borrow_mut().push((task.id.clone(), slot));
                })
                .on_move(move |task, from, to, _, _| {
                    moved.borrow_mut().push((task.id.clone(), from, to));
                }),
        )
    }
}

#[gpui_kit::test]
fn auto_manual_agent_filter_popover_and_slot_placement_work_interactively(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let scheduled_counts = Rc::new(RefCell::new(Vec::new()));
    let placed = Rc::new(RefCell::new(Vec::new()));
    let moved = Rc::new(RefCell::new(Vec::new()));

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        width: 760.0,
        default_mode: ScheduleMode::Manual,
        scheduled_counts: scheduled_counts.clone(),
        placed: placed.clone(),
        moved: moved.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // 1. Toggle Claude agent filter pill on and off
    let claude_b = vcx.update(|w, _| w.find_by_label("Claude").bounds());
    vcx.simulate_click(claude_b.center(), Modifiers::none());
    vcx.refresh().expect("after claude filter on");
    let claude_b2 = vcx.update(|w, _| w.find_by_label("Claude").bounds());
    // Selected pill expands to show agent name, so width increases!
    assert!(claude_b2.size.width > claude_b.size.width);
    vcx.simulate_click(claude_b2.center(), Modifiers::none());
    vcx.refresh().expect("after claude filter off");

    // 2. Click unbooked stack card to open info popover, then click an open slot to place it
    let card_b = vcx.update(|w, _| w.find_by_label("Triage support inbox").bounds());
    vcx.simulate_click(card_b.center(), Modifiers::none());
    vcx.refresh().expect("after card click opens popover");
    let _pop_b = vcx.update(|w, _| w.find_by_label("Triage support inbox info").bounds());

    let slot_b = vcx.update(|w, _| w.find_by_label("Wed 07:00").bounds());
    vcx.simulate_click(slot_b.center(), Modifiers::none());
    vcx.refresh().expect("after clicking Wed 07:00 slot");
    assert_eq!(
        placed.borrow().as_slice(),
        &[(SharedString::from("t3"), SessionSlot::new(2, 0))]
    );

    // 3. Click booked card in Tue 12:00 and move it to Wed 12:00
    let booked_b = vcx.update(|w, _| w.find_by_label("Sync billing webhooks").bounds());
    vcx.simulate_click(booked_b.center(), Modifiers::none());
    vcx.refresh().expect("popover open for booked card");
    let wed12_b = vcx.update(|w, _| w.find_by_label("Wed 12:00").bounds());
    vcx.simulate_click(wed12_b.center(), Modifiers::none());
    vcx.refresh().expect("after moving booked card");
    assert_eq!(
        moved.borrow().as_slice(),
        &[(
            SharedString::from("t2"),
            SessionSlot::new(1, 1),
            SessionSlot::new(2, 1),
        )]
    );

    // 4. Switch Manual -> Auto -> runs plan_week and schedules all 4 tasks
    let auto_b = vcx.update(|w, _| w.find_by_label("Auto").bounds());
    vcx.simulate_click(auto_b.center(), Modifiers::none());
    vcx.refresh().expect("after switching to Auto");
    assert_eq!(scheduled_counts.borrow().as_slice(), &[4]);

    // 5. Switch Auto -> Manual -> returns auto-scheduled cards to stack cleanly
    let manual_b = vcx.update(|w, _| w.find_by_label("Manual").bounds());
    vcx.simulate_click(manual_b.center(), Modifiers::none());
    vcx.refresh().expect("after switching back to Manual");
}

#[gpui_kit::test]
fn narrow_layout_renders_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(|_, _| Host {
        width: 520.0,
        default_mode: ScheduleMode::Auto,
        scheduled_counts: Rc::new(RefCell::new(Vec::new())),
        placed: Rc::new(RefCell::new(Vec::new())),
        moved: Rc::new(RefCell::new(Vec::new())),
    });
    vcx.refresh().expect("narrow draws cleanly");
}

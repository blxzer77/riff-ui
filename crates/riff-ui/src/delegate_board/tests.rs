use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{
    DelegateAgent, DelegateBoard, DelegateBoardPin, DelegateIcon, DelegateMode, DelegateSuggestion,
    DelegateTask, agent_initials, busy_minutes, busy_until_ms, format_busy_time, format_cost,
    format_estimate_long, format_estimate_short,
};

#[test]
fn cost_and_duration_formatters_match_spec() {
    assert_eq!(format_cost(0.0), "$0.00");
    assert_eq!(format_cost(0.004), "<$0.01");
    assert_eq!(format_cost(0.6), "$0.60");
    assert_eq!(format_cost(12.34), "$12.34");
    assert_eq!(format_cost(120.4), "$120");

    assert_eq!(format_estimate_long(12.0), "12 min");
    assert_eq!(format_estimate_long(75.0), "1h 15m");
    assert_eq!(format_estimate_long(1560.0), "1d 2h");

    assert_eq!(format_estimate_short(12.0), "12m");
    assert_eq!(format_estimate_short(75.0), "1h 15m");
    assert_eq!(format_estimate_short(1560.0), "1d 2h");
}

#[test]
fn queue_load_and_busy_until_math_handle_current_and_preview() {
    let now = 1_765_117_200_000_i64; // 2025-12-07 14:20:00 UTC
    let agent = DelegateAgent::new("a1", "Atlas").current(6.0).rate(0.04);
    let t1 = DelegateTask::new("t1", "Migrate webhooks", 18.0).agent_id("a1");
    let t2 = DelegateTask::new("t2", "Replay fixtures", 10.0).agent_id("a1");
    let preview = DelegateTask::new("u1", "Audit OAuth scopes", 12.0);

    // `current` overrides first task estimate: 6 + 10 = 16 min
    assert!((busy_minutes(&agent, &[&t1, &t2]) - 16.0).abs() < 1e-6);
    assert_eq!(busy_minutes(&agent, &[]), 0.0);

    let until = busy_until_ms(&agent, &[&t1, &t2], None, now).unwrap();
    assert_eq!(format_busy_time(until, now), "14:36");

    let preview_until = busy_until_ms(&agent, &[&t1, &t2], Some(&preview), now).unwrap();
    assert_eq!(format_busy_time(preview_until, now), "14:48");

    // Idle agent with no preview returns None
    assert_eq!(busy_until_ms(&agent, &[], None, now), None);

    // Idle agent with preview computes from now + preview.estimate
    let idle_preview = busy_until_ms(&agent, &[], Some(&preview), now).unwrap();
    assert_eq!(format_busy_time(idle_preview, now), "14:32");

    // Next-day formatting
    let tomorrow_ts = now + 24 * 60 * 60_000;
    assert_eq!(format_busy_time(tomorrow_ts, now), "tomorrow 14:20");

    assert_eq!(agent_initials("Atlas"), "A");
    assert_eq!(agent_initials("Code Runner"), "CR");
    assert_eq!(agent_initials("   "), "A");
}

type AssignLog = Rc<RefCell<Vec<(String, Option<String>)>>>;

struct ControlledHost {
    mode: DelegateMode,
    modes_seen: Rc<RefCell<Vec<DelegateMode>>>,
    assigns_seen: AssignLog,
}

impl Render for ControlledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let modes_cb = self.modes_seen.clone();
        let assigns_cb = self.assigns_seen.clone();

        let agents = vec![
            DelegateAgent::new("a1", "Atlas")
                .model("Claude Sonnet")
                .avatar(DelegateIcon::GitHub)
                .current(6.0)
                .rate(0.04),
            DelegateAgent::new("a2", "Nova").model("GPT-5").rate(0.03),
        ];

        let tasks = vec![
            DelegateTask::new("u1", "Audit OAuth scopes", 12.0).tool(DelegateIcon::GitHub),
            DelegateTask::new("q1", "Patch webhook parser", 15.0).agent_id("a1"),
            DelegateTask::new("q2", "Run replay suite", 8.0).agent_id("a1"),
            DelegateTask::new("q3", "Verify billing totals", 10.0).agent_id("a1"),
            DelegateTask::new("q4", "Draft rollout notes", 6.0).agent_id("a1"),
        ];

        div().p(px(16.)).child(
            DelegateBoard::new("db-ctrl", agents, tasks)
                .mode(self.mode)
                .now(1_765_117_200_000)
                .suggestion(DelegateSuggestion::new("u1", "a2"))
                .w(px(720.))
                .pin(DelegateBoardPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_mode_change(move |m, _, _| modes_cb.borrow_mut().push(m))
                .on_assign(move |tid, aid, _, _| {
                    assigns_cb
                        .borrow_mut()
                        .push((tid.to_owned(), aid.map(ToOwned::to_owned)));
                }),
        )
    }
}

#[gpui_kit::test]
fn mode_switch_and_controlled_assignment_fire_callbacks(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let modes_seen = Rc::new(RefCell::new(Vec::new()));
    let assigns_seen = Rc::new(RefCell::new(Vec::new()));

    let (_view, vcx) = cx.add_window_view(|_, _| ControlledHost {
        mode: DelegateMode::Manual,
        modes_seen: modes_seen.clone(),
        assigns_seen: assigns_seen.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Overflow "+1" chip exists for Atlas (4 queued tasks > 3 visible)
    let _more = vcx.update(|w, _| w.find_by_label("1 more queued tasks").bounds());

    // Toggle Auto switch
    let sw_b = vcx.update(|w, _| w.find_by_label("Auto").bounds());
    vcx.simulate_click(sw_b.center(), Modifiers::none());
    vcx.refresh().expect("after mode toggle");
    assert_eq!(modes_seen.borrow().as_slice(), &[DelegateMode::Auto]);

    // Pick unassigned task then click agent Nova to assign
    let task_b = vcx.update(|w, _| w.find_by_label("Audit OAuth scopes").bounds());
    vcx.simulate_click(task_b.center(), Modifiers::none());
    vcx.refresh().expect("after pick");

    let agent_b = vcx.update(|w, _| w.find_by_label("Nova").bounds());
    vcx.simulate_click(agent_b.center(), Modifiers::none());
    vcx.refresh().expect("after assign");

    assert_eq!(
        assigns_seen.borrow().as_slice(),
        &[("u1".to_owned(), Some("a2".to_owned()))]
    );
}

struct UncontrolledHost;

impl Render for UncontrolledHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let agents = vec![DelegateAgent::new("a1", "Kestrel").model("Claude Haiku")];
        let tasks = vec![DelegateTask::new("u1", "Sync CRM fields", 8.0)];

        div().p(px(16.)).child(
            DelegateBoard::new("db-unctrl", agents, tasks)
                .now(1_765_117_200_000)
                .w(px(720.))
                .pin(DelegateBoardPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                }),
        )
    }
}

#[gpui_kit::test]
fn uncontrolled_board_moves_task_internally(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_view, vcx) = cx.add_window_view(|_, _| UncontrolledHost);
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial uncontrolled draw");

    let task_b = vcx.update(|w, _| w.find_by_label("Sync CRM fields").bounds());
    vcx.simulate_click(task_b.center(), Modifiers::none());
    vcx.refresh().expect("after pick");

    let agent_b = vcx.update(|w, _| w.find_by_label("Kestrel").bounds());
    vcx.simulate_click(agent_b.center(), Modifiers::none());
    vcx.refresh().expect("after move");

    // Task moved out of the unassigned pile button list
    assert!(vcx.update(|w, _| w.find_all_by_label("Sync CRM fields").is_empty()));
}

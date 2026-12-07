use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};

use super::{
    AgentSteeringStatus, ContextItem, ContextModelIcon, ContextPart, LiveSession, LiveSessionPin,
    SessionContext, SessionStep, SteerNote, SteerPicked, SteerStep, SteerStepStatus, StreamAgent,
    StreamDraft, StreamMessage, StreamMessageKind, count_plan_agents, highlighted_step_ids,
    plan_agent_label, unmatched_step_sentinel,
};

#[test]
fn count_plan_agents_excludes_you_empty_and_duplicates() {
    let steps = vec![
        SessionStep::new("s1", "Gather notes").agent("researcher"),
        SessionStep::new("s2", "Cross-check notes").agent("researcher"),
        SessionStep::new("s3", "Implement fix").agent("engineer"),
        SessionStep::new("s4", "Review copy").agent("you"),
        SessionStep::new("s5", "Unassigned"),
        SessionStep::new("s6", "Empty agent").agent(""),
    ];
    assert_eq!(count_plan_agents(&steps), 2);
    assert_eq!(plan_agent_label(2), "2 agents");

    let single = vec![
        SessionStep::new("a", "Step 1").agent("researcher"),
        SessionStep::new("b", "Step 2").agent("you"),
    ];
    assert_eq!(count_plan_agents(&single), 1);
    assert_eq!(plan_agent_label(1), "1 agent");

    let user_only = vec![
        SessionStep::new("u1", "Approve").agent("you"),
        SessionStep::new("u2", "Wait"),
    ];
    assert_eq!(count_plan_agents(&user_only), 0);
    assert_eq!(plan_agent_label(0), "0 agents");
}

#[test]
fn highlighted_step_ids_filters_by_agent_empty_and_none() {
    let steps = vec![
        SessionStep::new("s1", "Research").agent("researcher"),
        SessionStep::new("s2", "Draft").agent("writer"),
        SessionStep::new("s3", "Verify").agent("researcher"),
        SessionStep::new("s4", "Approve").agent("you"),
    ];

    // No focus -> None (no dimming)
    assert_eq!(highlighted_step_ids(&steps, None), None);

    // Focused agent with steps -> only their step ids
    assert_eq!(
        highlighted_step_ids(&steps, Some("researcher")),
        Some(vec![SharedString::from("s1"), SharedString::from("s3")])
    );

    // Focused agent with zero steps -> Some([]) so all steps dim via sentinel
    assert_eq!(highlighted_step_ids(&steps, Some("ghost")), Some(vec![]));

    let sentinel = unmatched_step_sentinel(&steps);
    assert!(!steps.iter().any(|s| s.id == sentinel));

    // Sentinel avoids collision even if a step carries the default sentinel string
    let colliding = vec![SessionStep::new(sentinel.clone(), "Weird step")];
    let safe = unmatched_step_sentinel(&colliding);
    assert_ne!(safe, sentinel);
    assert!(!colliding.iter().any(|s| s.id == safe));
}

#[test]
fn session_step_converts_to_and_from_steer_step() {
    let step = SessionStep::new("s1", "Run replay suite")
        .agent("engineer")
        .active()
        .duration_ms(12_000)
        .elapsed_ms(4_500)
        .note(SteerNote::new("n1", "Skip staging").picked(SteerPicked::Now));

    let steer: SteerStep = step.into_steer_step();
    assert_eq!(steer.id.as_ref(), "s1");
    assert_eq!(steer.title.as_ref(), "Run replay suite");
    assert_eq!(steer.status, SteerStepStatus::Active);
    assert_eq!(steer.duration_ms, Some(12_000));
    assert_eq!(steer.elapsed_ms, Some(4_500));
    assert_eq!(steer.notes.len(), 1);

    let roundtrip = SessionStep::from_steer_step(steer);
    assert_eq!(roundtrip.agent, None);
    assert_eq!(roundtrip.status, SteerStepStatus::Active);
}

fn sample_agents() -> Vec<StreamAgent> {
    vec![
        StreamAgent::new("researcher", "Researcher").model("claude-sonnet-4"),
        StreamAgent::new("engineer", "Engineer").model("claude-sonnet-4"),
    ]
}

fn sample_messages() -> Vec<StreamMessage> {
    vec![
        StreamMessage::new(
            "m1",
            "researcher",
            ["engineer"],
            StreamMessageKind::Handoff,
            "Collected benchmark metrics for checkout.",
        )
        .at("10:02"),
        StreamMessage::new(
            "m2",
            "engineer",
            ["all"],
            StreamMessageKind::Reply,
            "Patch verified on staging.",
        )
        .reply_to("m1")
        .at("10:05"),
    ]
}

fn sample_steps() -> Vec<SessionStep> {
    vec![
        SessionStep::new("s1", "Collect benchmark metrics")
            .agent("researcher")
            .done()
            .duration_ms(18_200),
        SessionStep::new("s2", "Apply checkout retry fix")
            .agent("engineer")
            .active()
            .elapsed_ms(12_400),
        SessionStep::new("s3", "Confirm rollout notes")
            .agent("you")
            .pending(),
    ]
}

fn sample_context() -> SessionContext {
    SessionContext::new(
        200_000,
        vec![
            ContextPart::new("system", "System", 4_200).locked(true),
            ContextPart::with_items(
                "files",
                "Files",
                vec![ContextItem::new("f1", "src/checkout.rs", 12_800)],
            ),
        ],
    )
    .model("claude-opus-4-6")
    .model_icon(ContextModelIcon::Claude)
}

struct Host {
    width: f32,
    status: AgentSteeringStatus,
    with_context: bool,
    draft: Option<SharedString>,
    focus_log: Rc<RefCell<Vec<Option<String>>>>,
    sent: Rc<RefCell<Vec<StreamDraft>>>,
    paused: Rc<RefCell<usize>>,
    resumed: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let focus_log = self.focus_log.clone();
        let sent = self.sent.clone();
        let paused = self.paused.clone();
        let resumed = self.resumed.clone();

        let mut session = LiveSession::new(
            "lss-test",
            "Ship checkout refresh",
            sample_agents(),
            sample_messages(),
            sample_steps(),
        )
        .w(px(self.width))
        .max_height(px(260.))
        .status(self.status)
        .elapsed_ms(84_000)
        .live(true)
        .pin(LiveSessionPin {
            freeze: Some(Duration::ZERO),
            draft: self.draft.clone(),
            ..Default::default()
        })
        .on_focus_agent_change(move |id, _, _| {
            focus_log.borrow_mut().push(id.map(ToOwned::to_owned));
        })
        .on_send(move |draft, _, _| {
            sent.borrow_mut().push(draft.clone());
        })
        .on_pause(move |_, _| {
            *paused.borrow_mut() += 1;
        })
        .on_resume(move |_, _| {
            *resumed.borrow_mut() += 1;
        });

        if self.with_context {
            session = session.context(sample_context());
        }

        div().p(px(8.)).child(session)
    }
}

#[gpui_kit::test]
fn focus_tabs_send_and_pause_resume_callbacks_fire(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let focus_log = Rc::new(RefCell::new(Vec::new()));
    let sent = Rc::new(RefCell::new(Vec::new()));
    let paused = Rc::new(RefCell::new(0usize));
    let resumed = Rc::new(RefCell::new(0usize));

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        width: 920.0,
        status: AgentSteeringStatus::Running,
        with_context: false,
        draft: Some("Ship after green smoke test.".into()),
        focus_log: focus_log.clone(),
        sent: sent.clone(),
        paused: paused.clone(),
        resumed: resumed.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // Root region aria-label matches task; context omitted hides Shared context
    let root_b = vcx.update(|w, _| w.find_by_label("Ship checkout refresh").bounds());
    assert!((root_b.size.width.as_f32() - 920.0).abs() < 2.0);
    let ctx_matches = vcx.update(|w, _| w.find_all_by_label("Shared context").len());
    assert_eq!(ctx_matches, 0);

    // Clicking Researcher tab fires on_focus_agent_change(Some("researcher"))
    let res_tab = vcx.update(|w, _| w.find_by_label("Researcher").bounds());
    vcx.simulate_click(res_tab.center(), Modifiers::none());
    vcx.refresh().expect("after researcher focus");

    // Clicking Everyone tab clears focus back to None
    let all_tab = vcx.update(|w, _| w.find_by_label("Everyone").bounds());
    vcx.simulate_click(all_tab.center(), Modifiers::none());
    vcx.refresh().expect("after everyone clear");

    assert_eq!(
        focus_log.borrow().as_slice(),
        &[Some("researcher".to_owned()), None]
    );

    // Sending a message invokes on_send
    let send_b = vcx.update(|w, _| w.find_by_label("Send message").bounds());
    vcx.simulate_click(send_b.center(), Modifiers::none());
    vcx.refresh().expect("after send");
    assert_eq!(sent.borrow().len(), 1);
    assert_eq!(
        sent.borrow()[0].text.as_ref(),
        "Ship after green smoke test."
    );

    // Clicking Pause invokes on_pause
    let pause_b = vcx.update(|w, _| w.find_by_label("Pause agent").bounds());
    vcx.simulate_click(pause_b.center(), Modifiers::none());
    vcx.refresh().expect("after pause");
    assert_eq!(*paused.borrow(), 1);

    // Switching to Paused shows Resume and invokes on_resume
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.status = AgentSteeringStatus::Paused;
            cx.notify();
        });
    });
    vcx.refresh().expect("paused draw");

    let resume_b = vcx.update(|w, _| w.find_by_label("Resume agent").bounds());
    vcx.simulate_click(resume_b.center(), Modifiers::none());
    vcx.refresh().expect("after resume");
    assert_eq!(*resumed.borrow(), 1);
}

#[gpui_kit::test]
fn wide_is_two_columns_and_narrow_stacks_vertically(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (view, vcx) = cx.add_window_view(|_, _| Host {
        width: 920.0,
        status: AgentSteeringStatus::Running,
        with_context: true,
        draft: None,
        focus_log: Rc::new(RefCell::new(Vec::new())),
        sent: Rc::new(RefCell::new(Vec::new())),
        paused: Rc::new(RefCell::new(0)),
        resumed: Rc::new(RefCell::new(0)),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("wide draw");

    // Wide (> 860px): Shared context sits to the right of Collaboration stream
    let (stream_wide, ctx_wide) = vcx.update(|w, _| {
        (
            w.find_by_label("Collaboration stream").bounds(),
            w.find_by_label("Shared context").bounds(),
        )
    });
    assert!(
        ctx_wide.left() > stream_wide.left(),
        "expected side-by-side columns in wide mode: stream={stream_wide:?}, ctx={ctx_wide:?}"
    );
    assert!((ctx_wide.size.width.as_f32() - 360.0).abs() < 2.0);

    // Narrow (<= 860px): side column stacks below Collaboration stream
    vcx.update(|_, cx| {
        view.update(cx, |h, cx| {
            h.width = 680.0;
            cx.notify();
        });
    });
    vcx.refresh().expect("narrow draw");

    let (stream_narrow, ctx_narrow) = vcx.update(|w, _| {
        (
            w.find_by_label("Collaboration stream").bounds(),
            w.find_by_label("Shared context").bounds(),
        )
    });
    assert!(
        ctx_narrow.top() >= stream_narrow.bottom(),
        "expected vertical stack in narrow mode: stream={stream_narrow:?}, ctx={ctx_narrow:?}"
    );
    assert!((ctx_narrow.left().as_f32() - stream_narrow.left().as_f32()).abs() < 2.0);
}

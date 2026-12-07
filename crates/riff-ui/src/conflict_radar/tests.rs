use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px, test::TestQueryExt as _,
};

use super::*;

#[test]
fn overlap_detection_handles_disjoint_boundary_same_agent_and_reversed_spans() {
    let disjoint = [RadarEdit::new("a", 1, 10), RadarEdit::new("b", 11, 20)];
    assert_eq!(detect_conflict(&disjoint), None);

    let same_agent = [RadarEdit::new("a", 10, 20), RadarEdit::new("a", 15, 25)];
    assert_eq!(detect_conflict(&same_agent), None);

    let boundary = [RadarEdit::new("a", 10, 20), RadarEdit::new("b", 20, 30)];
    assert_eq!(
        detect_conflict(&boundary),
        Some(FileConflict {
            agents: vec!["a".into(), "b".into()],
            from: 10,
            to: 30,
        })
    );

    let reversed_and_partial = [
        RadarEdit::new("stripe", 68, 40),
        RadarEdit::new("retries", 52, 74),
        RadarEdit::new("tax", 100, 120),
    ];
    assert_eq!(
        detect_conflict(&reversed_and_partial),
        Some(FileConflict {
            agents: vec!["stripe".into(), "retries".into()],
            from: 40,
            to: 74,
        })
    );
}

#[test]
fn merge_button_and_empty_copy_match_spec_verbatim() {
    assert_eq!(
        merge_button_state(1, 0, 2),
        ("1 conflict to settle".into(), false)
    );
    assert_eq!(
        merge_button_state(3, 1, 3),
        ("3 conflicts to settle".into(), false)
    );
    assert_eq!(
        merge_button_state(0, 1, 2),
        ("Waiting for 1 agent".into(), false)
    );
    assert_eq!(
        merge_button_state(0, 2, 2),
        ("Waiting for 2 agents".into(), false)
    );
    assert_eq!(merge_button_state(0, 0, 1), ("Merge 1 branch".into(), true));
    assert_eq!(
        merge_button_state(0, 0, 3),
        ("Merge 3 branches".into(), true)
    );
    assert_eq!(
        merge_button_state(0, 0, 0),
        ("Nothing to merge".into(), false)
    );

    assert_eq!(empty_pick_message(1, 2), "Watching 1 agent for overlaps");
    assert_eq!(empty_pick_message(2, 2), "Watching 2 agents for overlaps");
    assert_eq!(
        empty_pick_message(0, 2),
        "No overlaps – the branches merge cleanly"
    );
    assert_eq!(
        empty_pick_message(0, 1),
        "No overlaps – the branch merges cleanly"
    );
    assert_eq!(empty_pick_message(0, 0), "No changes yet");
}

type ResolveLog = Rc<RefCell<Vec<(SharedString, SharedString)>>>;

struct Host {
    resolves: ResolveLog,
    merges: Rc<RefCell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let resolves = self.resolves.clone();
        let merges = self.merges.clone();
        let agents = vec![
            RadarAgent::new("stripe", "Stripe v2").avatar(RadarAgentAvatar::Claude),
            RadarAgent::new("retries", "Retries").avatar(RadarAgentAvatar::OpenAi),
        ];
        let files = vec![
            RadarFile::new(
                "src/checkout/payment.ts",
                vec![
                    RadarEdit::new("stripe", 40, 68)
                        .summary("Moves capture into PaymentIntent v2."),
                    RadarEdit::new("retries", 52, 74)
                        .summary("Wraps charge calls with idempotent backoff."),
                ],
            ),
            RadarFile::new(
                "src/checkout/tax.ts",
                vec![RadarEdit::new("stripe", 12, 28)],
            ),
        ];

        div().w(px(580.)).p(px(10.)).child(
            ConflictRadar::new("cr-test", agents, files)
                .w(px(560.))
                .on_resolve(move |path, agent, _, _| {
                    resolves
                        .borrow_mut()
                        .push((path.to_owned().into(), agent.to_owned().into()));
                })
                .on_merge(move |_, _| {
                    *merges.borrow_mut() += 1;
                }),
        )
    }
}

#[gpui_kit::test]
fn resolving_conflict_enables_merge_and_fires_callbacks(cx: &mut TestAppContext) {
    let resolves: ResolveLog = Rc::new(RefCell::new(Vec::new()));
    let merges = Rc::new(RefCell::new(0usize));
    let r = resolves.clone();
    let m = merges.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        resolves: r,
        merges: m,
    });
    vcx.refresh().expect("initial draw");

    // Disabled merge button ignores clicks while conflict is open
    let blocked = vcx.update(|w, _| w.find_by_label("1 conflict to settle").bounds());
    vcx.simulate_click(blocked.center(), Modifiers::none());
    vcx.refresh().expect("after blocked merge click");
    assert_eq!(*merges.borrow(), 0);

    // Pick Stripe v2 to settle the overlap
    let way_bounds = vcx.update(|w, _| w.find_by_label("Stripe v2").bounds());
    vcx.simulate_click(way_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after pick");
    assert_eq!(
        *resolves.borrow(),
        vec![("src/checkout/payment.ts".into(), "stripe".into())]
    );

    // Merge button is now enabled and labeled "Merge 2 branches"
    let merge_bounds = vcx.update(|w, _| w.find_by_label("Merge 2 branches").bounds());
    vcx.simulate_click(merge_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after merge click");
    assert_eq!(*merges.borrow(), 1);
}

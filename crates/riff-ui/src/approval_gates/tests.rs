use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{
    ApprovalGate, ApprovalGates, DiffLine, GateDecision, GateDiffFile, GateKind, GateStatus,
    RunPhase, agent_initials, run_summary_sentence,
};

#[test]
fn initials_and_summary_sentences_match_spec() {
    assert_eq!(agent_initials("Deploy bot"), "DB");
    assert_eq!(agent_initials("Claude"), "CL");
    assert_eq!(agent_initials("Billing"), "BI");

    assert_eq!(
        run_summary_sentence(RunPhase::Stopped, 3, 0, 0, Some("Drop table")),
        "Stopped at \u{201c}Drop table\u{201d}"
    );
    assert_eq!(
        run_summary_sentence(RunPhase::Waiting, 3, 2, 3, None),
        "Paused \u{2013} 3 wait on 2 gates"
    );
    assert_eq!(
        run_summary_sentence(RunPhase::Waiting, 2, 1, 1, None),
        "Paused \u{2013} 1 waits on 1 gate"
    );
    assert_eq!(
        run_summary_sentence(RunPhase::Waiting, 2, 1, 0, None),
        "Paused \u{2013} the run waits on 1 gate"
    );
    assert_eq!(
        run_summary_sentence(RunPhase::Running, 2, 0, 0, None),
        "Running \u{2013} nothing waits"
    );
    assert_eq!(
        run_summary_sentence(RunPhase::Done, 2, 0, 0, None),
        "Every gate is through"
    );
    assert_eq!(
        run_summary_sentence(RunPhase::Done, 0, 0, 0, None),
        "No approvals in this run"
    );
}

type DecideLog = Rc<RefCell<Vec<(String, GateDecision)>>>;

struct Host {
    log: DecideLog,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        let gates = vec![
            ApprovalGate::new("g1", "Claude", GateKind::File, "Update pricing tiers")
                .reason("Moves Pro seat price from $24 to $29.")
                .at("2m ago")
                .diff([GateDiffFile::new(
                    "src/billing/plans.ts",
                    [
                        DiffLine::ctx("export const PRO_PRICE = {"),
                        DiffLine::del("  monthly: 24,"),
                        DiffLine::add("  monthly: 29,"),
                    ],
                )])
                .context(["Read Q3 pricing brief", "Audited Stripe price IDs"])
                .files(["src/billing/plans.ts"])
                .holds(["Publish release notes", "Sync Stripe catalog"]),
            ApprovalGate::new("g2", "Gemini", GateKind::Message, "Notify #billing")
                .reason("Posts pricing change summary.")
                .input("Pro seat pricing updates to $29/mo next cycle."),
            ApprovalGate::new("g0", "Claude", GateKind::Tool, "Read Stripe catalog")
                .status(GateStatus::Approved)
                .at("5m ago")
                .reason("Fetched active price IDs."),
        ];
        div().w(px(600.)).p(px(16.)).child(
            ApprovalGates::new("ag-test", gates)
                .task("Q3 pricing rollout")
                .width(px(600.))
                .freeze_motion_at(Duration::ZERO)
                .on_decide(move |id, dec, _, _| {
                    log.borrow_mut().push((id.to_owned(), dec));
                }),
        )
    }
}

#[gpui_kit::test]
fn approve_pager_context_and_reject_interactions_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let log: DecideLog = Rc::new(RefCell::new(Vec::new()));
    let log_c = log.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host { log: log_c });

    vcx.refresh().expect("initial draw");

    // Toggle full context
    let ctx_b = vcx.update(|w, _| w.find_by_label("Full context").bounds());
    vcx.simulate_click(ctx_b.center(), Modifiers::none());
    vcx.refresh().expect("after expand context");
    let _less = vcx.update(|w, _| w.find_by_label("Less context").bounds());

    // Page forward to second gate
    let next_b = vcx.update(|w, _| w.find_by_label("Next gate").bounds());
    vcx.simulate_click(next_b.center(), Modifiers::none());
    vcx.refresh().expect("after pager next");

    // Approve second gate (g2)
    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve g2");
    assert_eq!(log.borrow().len(), 1);
    assert_eq!(log.borrow()[0], ("g2".to_owned(), GateDecision::Approve));

    // Reject remaining gate (g1) -> stops run
    let reject_b = vcx.update(|w, _| w.find_by_label("Reject").bounds());
    vcx.simulate_click(reject_b.center(), Modifiers::none());
    vcx.refresh().expect("after reject g1");
    assert_eq!(log.borrow().len(), 2);
    assert_eq!(log.borrow()[1], ("g1".to_owned(), GateDecision::Reject));

    // Expand decided row
    let row_b = vcx.update(|w, _| w.find_by_label("Read Stripe catalog").bounds());
    vcx.simulate_click(row_b.center(), Modifiers::none());
    vcx.refresh().expect("after toggle decided row");
}

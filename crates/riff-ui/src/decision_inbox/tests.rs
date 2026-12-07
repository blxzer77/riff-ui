use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, Window, div, px, test::TestQueryExt as _,
};

use super::{Decision, DecisionAnswer, DecisionInbox};

type DecisionLog = Rc<RefCell<Vec<(SharedString, DecisionAnswer)>>>;

struct Host {
    log: DecisionLog,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        let decisions = vec![
            Decision::new(
                "renewal",
                "Renew Figma for the design team?",
                "Renew",
                "Change seats",
            )
            .detail("12 seats · $1,800 per year · renews in 5 days"),
            Decision::new(
                "export",
                "Approve customer export for Q3 audit?",
                "Approve",
                "Ask for scope",
            )
            .collapsed(true),
        ];
        div().w(px(460.)).p(px(16.)).child(
            DecisionInbox::new("di-test", decisions)
                .immediate_fold(true)
                .on_decide(move |d, ans, _, _| {
                    log.borrow_mut().push((d.id.clone(), ans));
                }),
        )
    }
}

#[gpui_kit::test]
fn answer_folds_and_opens_next_collapsed_decision(cx: &mut TestAppContext) {
    let log: DecisionLog = Rc::new(RefCell::new(Vec::new()));
    let log_c = log.clone();

    cx.update(crate::init);
    let (_, vcx) = cx.add_window_view(move |_, _| Host { log: log_c });

    vcx.refresh().expect("initial draw");
    let renew_bounds = vcx.update(|w, _| w.find_by_label("Renew").bounds());
    vcx.simulate_click(renew_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after first decision");

    assert_eq!(log.borrow().len(), 1);
    assert_eq!(log.borrow()[0], ("renewal".into(), DecisionAnswer::Primary));

    // Next folded decision automatically opened, exposing its secondary button
    let scope_bounds = vcx.update(|w, _| w.find_by_label("Ask for scope").bounds());
    vcx.simulate_click(scope_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after second decision");

    assert_eq!(log.borrow().len(), 2);
    assert_eq!(
        log.borrow()[1],
        ("export".into(), DecisionAnswer::Secondary)
    );
}

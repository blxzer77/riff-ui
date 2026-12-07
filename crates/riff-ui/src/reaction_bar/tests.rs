use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use super::{ReactionBar, ReactionKey, ReactionState, format_short_count};

#[test]
fn formats_compact_social_counts_like_spec() {
    assert_eq!(format_short_count(0), "0");
    assert_eq!(format_short_count(42), "42");
    assert_eq!(format_short_count(1234), "1.2K");
    assert_eq!(format_short_count(9950), "10K");
    assert_eq!(format_short_count(12_400), "12K");
    assert_eq!(format_short_count(999_950), "1M");
    assert_eq!(format_short_count(1_250_000), "1.3M");
}

type ReactLog = Rc<RefCell<Vec<(ReactionKey, ReactionState)>>>;

struct Host {
    events: ReactLog,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let events = self.events.clone();
        div().p(px(16.)).child(
            ReactionBar::new("rb-test")
                .reaction(ReactionKey::Like, ReactionState::new(12))
                .reaction(ReactionKey::Repost, ReactionState::new(3).active(true))
                .reduce_motion(true)
                .on_react(move |k, st, _, _| events.borrow_mut().push((k, st))),
        )
    }
}

#[gpui_kit::test]
fn clicking_reaction_toggles_active_and_updates_count(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|_, _| Host {
        events: events.clone(),
    });
    let vcx: &mut VisualTestContext = cx;
    vcx.refresh().expect("draw");
    vcx.run_until_parked();

    let like_b = vcx.update(|w, _| w.find_by_label("Like, 12 likes").bounds());
    vcx.simulate_click(like_b.center(), Modifiers::none());
    vcx.refresh().expect("after like");
    vcx.run_until_parked();

    let repost_b = vcx.update(|w, _| w.find_by_label("Repost, 3 reposts").bounds());
    vcx.simulate_click(repost_b.center(), Modifiers::none());
    vcx.refresh().expect("after repost");
    vcx.run_until_parked();

    assert_eq!(
        events.borrow().as_slice(),
        &[
            (
                ReactionKey::Like,
                ReactionState {
                    count: 13,
                    active: true
                }
            ),
            (
                ReactionKey::Repost,
                ReactionState {
                    count: 2,
                    active: false
                }
            ),
        ]
    );
}

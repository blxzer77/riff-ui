use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

use super::*;

#[test]
fn seed_and_initials_match_spec() {
    assert_eq!(avatar_initials("Lena Hart"), "LH");
    assert_eq!(avatar_initials("Mara Lindqvist"), "ML");
    assert_eq!(avatar_initials("Solo"), "S");
    // Deterministic seed matching JS `[...id].reduce((a,c) => (a*31+c.charCodeAt(0))%997, 7)`
    assert_eq!(item_seed("churn"), 783);
}

#[gpui_kit::test]
fn next_arrow_and_side_panel_switch_active_agent(cx: &mut gpui_kit::TestAppContext) {
    cx.update(crate::init);

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(1100.))
                .child(AgentGallery::new("ag-test").default_index(3))
        }
    }

    let (_, vcx) = cx.add_window_view(|_, _| Host);
    vcx.refresh().expect("draw");

    // Initially index 3 ("Churn watch") is active, so index 4 ("Onboarding coach") is a side panel button
    let side_b = vcx.update(|w, _| w.find_by_label("Show Onboarding coach").bounds());
    vcx.simulate_click(side_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after side click");

    // Now index 4 is active, so "Show Churn watch" appears as a side panel button
    assert!(!vcx.update(|w, _| w.find_all_by_label("Show Churn watch").is_empty()));

    // Click Previous agent -> returns to Churn watch
    let prev_b = vcx.update(|w, _| w.find_by_label("Previous agent").bounds());
    vcx.simulate_click(prev_b.center(), gpui_kit::Modifiers::none());
    vcx.refresh().expect("after prev");
    assert!(!vcx.update(|w, _| w.find_all_by_label("Show Onboarding coach").is_empty()));
}

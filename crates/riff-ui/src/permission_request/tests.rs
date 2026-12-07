use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div, px, test::TestQueryExt as _,
};

use super::{
    PermissionAgent, PermissionAgentAvatar, PermissionDecision, PermissionPreviewIcon,
    PermissionPreviewItem, PermissionRequest, PermissionRisk, PermissionScope, PermissionToolIcon,
    effective_scopes, format_clock_time, format_duration_mins, format_remaining_ms,
};

#[test]
fn formatters_and_destructive_scope_guard_match_spec() {
    assert_eq!(format_duration_mins(30), "30 min");
    assert_eq!(format_duration_mins(60), "1 hour");
    assert_eq!(format_duration_mins(120), "2 hours");
    assert_eq!(format_duration_mins(1440), "1 day");
    assert_eq!(format_duration_mins(2880), "2 days");

    assert_eq!(format_remaining_ms(12_000), "12s left");
    assert_eq!(format_remaining_ms(42 * 60_000), "42 min left");
    assert_eq!(format_remaining_ms(90 * 60_000), "1h 30m left");
    assert_eq!(format_remaining_ms(120 * 60_000), "2h left");

    // 1700000000000 ms = 2023-11-14T22:13:20Z = 14:13:20 PST (-480 min)
    assert_eq!(format_clock_time(1_700_000_000_000, 0, true), "22:13");
    assert_eq!(format_clock_time(1_700_000_000_000, -480, true), "14:13");
    assert_eq!(
        format_clock_time(1_700_000_000_000, -480, false),
        "02:13 PM"
    );

    let all = [
        PermissionScope::Once,
        PermissionScope::Timed,
        PermissionScope::Always,
    ];
    let (filtered, blocked) = effective_scopes(&all, PermissionRisk::Destructive);
    assert_eq!(
        filtered,
        vec![PermissionScope::Once, PermissionScope::Timed]
    );
    assert!(blocked);

    let (kept, not_blocked) = effective_scopes(&all, PermissionRisk::Risky);
    assert_eq!(kept.len(), 3);
    assert!(!not_blocked);
}

struct Host {
    scopes: Rc<RefCell<Vec<PermissionScope>>>,
    decisions: Rc<RefCell<Vec<Option<PermissionDecision>>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let scopes = self.scopes.clone();
        let decisions = self.decisions.clone();
        div().w(px(440.)).p(px(16.)).child(
            PermissionRequest::new(
                "pr-test",
                PermissionAgent::new("Claude")
                    .model("Sonnet 4.5")
                    .avatar(PermissionAgentAvatar::Claude),
                "push to main",
            )
            .target("acme/web")
            .tool_icon(PermissionToolIcon::GitHub)
            .risk(PermissionRisk::Risky)
            .reason("Applies the verified checkout fix.")
            .preview([
                PermissionPreviewItem::new("p1", "src/checkout.ts")
                    .meta("+18 -4")
                    .icon(PermissionPreviewIcon::File),
                PermissionPreviewItem::new("p2", "src/pricing.ts")
                    .meta("+6 -2")
                    .icon(PermissionPreviewIcon::File),
                PermissionPreviewItem::new("p3", "Branch main")
                    .meta("fast-forward")
                    .icon(PermissionPreviewIcon::Branch),
                PermissionPreviewItem::new("p4", "tests/checkout.spec.ts")
                    .meta("+22")
                    .icon(PermissionPreviewIcon::File),
            ])
            .now_ms(1_700_000_000_000)
            .tz_offset_mins(-480)
            .on_scope_change(move |sc, _, _| scopes.borrow_mut().push(sc))
            .on_decision_change(move |d, _, _| decisions.borrow_mut().push(d)),
        )
    }
}

#[gpui_kit::test]
fn preview_expand_scope_switch_allow_revoke_and_deny_work(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let scopes = Rc::new(RefCell::new(Vec::new()));
    let decisions = Rc::new(RefCell::new(Vec::new()));
    let (sc, dc) = (scopes.clone(), decisions.clone());
    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        scopes: sc,
        decisions: dc,
    });

    vcx.refresh().expect("initial draw");

    // Expand "+1 more" preview row
    let more_b = vcx.update(|w, _| w.find_by_label("1 more").bounds());
    vcx.simulate_click(more_b.center(), Modifiers::none());
    vcx.refresh().expect("after expand preview");
    let _less_b = vcx.update(|w, _| w.find_by_label("Show less").bounds());

    // Switch scope to "1 hour"
    let timed_b = vcx.update(|w, _| w.find_by_label("1 hour").bounds());
    vcx.simulate_click(timed_b.center(), Modifiers::none());
    vcx.refresh().expect("after scope switch");
    assert_eq!(*scopes.borrow(), vec![PermissionScope::Timed]);

    // Click primary "Allow for 1 hour"
    let allow_b = vcx.update(|w, _| w.find_by_label("Allow for 1 hour").bounds());
    vcx.simulate_click(allow_b.center(), Modifiers::none());
    vcx.refresh().expect("after allow");
    assert_eq!(decisions.borrow().len(), 1);
    let first = decisions.borrow()[0].expect("allowed decision");
    assert!(first.allow);
    assert_eq!(first.scope, PermissionScope::Timed);
    assert_eq!(first.until, Some(1_700_000_000_000 + 3_600_000));

    // Click "Revoke" -> returns to pending
    let revoke_b = vcx.update(|w, _| w.find_by_label("Revoke").bounds());
    vcx.simulate_click(revoke_b.center(), Modifiers::none());
    vcx.refresh().expect("after revoke");
    assert_eq!(decisions.borrow().len(), 2);
    assert!(decisions.borrow()[1].is_none());

    // Click "Deny" -> folds into denied state
    let deny_b = vcx.update(|w, _| w.find_by_label("Deny").bounds());
    vcx.simulate_click(deny_b.center(), Modifiers::none());
    vcx.refresh().expect("after deny");
    assert_eq!(decisions.borrow().len(), 3);
    assert!(!decisions.borrow()[2].expect("denied").allow);
    let _change_b = vcx.update(|w, _| w.find_by_label("Change").bounds());
}

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::Look;
use super::{
    AgentCursor, AgentCursors, AgentCursorsPin, CursorAgent, CursorAgentIcon, DocBlock, DocComment,
    DocSuggestion, DocTab, DocTableCell, TableCellTone, accept_suggestion, format_cost,
};
use crate::paint::hex;
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn format_cost_matches_upstream_spec() {
    assert_eq!(format_cost(0.0), "$0.00");
    assert_eq!(format_cost(0.001), "<$0.01");
    assert_eq!(format_cost(0.0049), "<$0.01");
    assert_eq!(format_cost(0.005), "$0.01");
    assert_eq!(format_cost(0.04), "$0.04");
    assert_eq!(format_cost(12.5), "$12.50");
    assert_eq!(format_cost(1234.56), "$1,234.56");
    assert_eq!(format_cost(-0.002), "-<$0.01");
    assert_eq!(format_cost(-1.25), "-$1.25");
    assert_eq!(format_cost(f64::NAN), "$0.00");
}

#[test]
fn accept_suggestion_splices_block_and_shifts_later_offsets() {
    let blocks = vec![DocBlock::paragraph(
        "p1",
        "Ship fast — keep latency low across all regions.",
    )];
    let suggestions = vec![
        DocSuggestion::new("s0", "a1", "p1", 0)
            .remove(4)
            .insert("Launch"),
        DocSuggestion::new("s1", "a1", "p1", 5)
            .remove(4)
            .insert("reliably"),
        DocSuggestion::new("s2", "a2", "p1", 17)
            .remove(7)
            .insert("p99 latency"),
    ];

    // Accept s1 ("fast" -> "reliably", delta = +4 chars)
    let (next_blocks, next_sugs) = accept_suggestion(&blocks, &suggestions, "s1");
    assert_eq!(
        next_blocks[0].text.as_ref(),
        "Ship reliably — keep latency low across all regions."
    );
    assert_eq!(next_sugs.len(), 2);
    // Earlier suggestion offset unchanged
    assert_eq!(next_sugs[0].id.as_ref(), "s0");
    assert_eq!(next_sugs[0].at, 0);
    // Later suggestion offset shifted by +4
    assert_eq!(next_sugs[1].id.as_ref(), "s2");
    assert_eq!(next_sugs[1].at, 21);

    // Unknown ID is a clean no-op
    let (same_blocks, same_sugs) = accept_suggestion(&next_blocks, &next_sugs, "missing");
    assert_eq!(same_blocks[0].text, next_blocks[0].text);
    assert_eq!(same_sugs, next_sugs);
}

#[test]
fn accept_suggestion_updates_nested_table_cell() {
    let blocks = vec![DocBlock::table(
        "t1",
        vec![
            vec![
                DocTableCell::new("h1", "Service"),
                DocTableCell::new("h2", "Status"),
            ],
            vec![
                DocTableCell::new("c1", "Billing API"),
                DocTableCell::new("c2", "Pending").tone(TableCellTone::Amber),
            ],
        ],
    )];
    let suggestions = vec![
        DocSuggestion::new("st1", "a1", "c1", 8)
            .remove(3)
            .insert("Webhooks"),
        DocSuggestion::new("st2", "a2", "c1", 11).insert(" v2"),
    ];

    let (next_blocks, next_sugs) = accept_suggestion(&blocks, &suggestions, "st1");
    assert_eq!(next_blocks[0].rows[1][0].text.as_ref(), "Billing Webhooks");
    assert_eq!(next_sugs.len(), 1);
    assert_eq!(next_sugs[0].at, 16);
}

#[test]
fn light_and_dark_tokens_match_spec() {
    let light = Look::resolve(&RiffTheme::new(ThemeMode::Light));
    assert_eq!(light.card, hex(0xffffff));
    assert_eq!(light.ink, hex(0x171717));
    assert_eq!(light.agent, hex(0x1f1f22));
    assert_eq!(light.flag, hex(0x141416));
    assert_eq!(light.flag_ink, hex(0xffffff));
    assert_eq!(light.sheet_radius, px(14.));
    assert_eq!(light.paper_radius, px(10.));

    let dark = Look::resolve(&RiffTheme::new(ThemeMode::Dark));
    assert_eq!(dark.card, hex(0x1f1f22));
    assert_eq!(dark.ink, hex(0xededed));
    assert_eq!(dark.agent, hex(0xe4e4e7));
    assert_eq!(dark.flag, hex(0xf4f4f5));
    assert_eq!(dark.flag_ink, hex(0x141416));
}

struct InteractiveHost {
    followed_log: Rc<RefCell<Vec<Option<String>>>>,
    tab_log: Rc<RefCell<Vec<String>>>,
    accepted_log: Rc<RefCell<Vec<String>>>,
    rejected_log: Rc<RefCell<Vec<String>>>,
    accept_all_count: Rc<RefCell<usize>>,
    resolved_log: Rc<RefCell<Vec<String>>>,
    replied_log: Rc<RefCell<Vec<(String, String)>>>,
}

impl Render for InteractiveHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let followed_log = self.followed_log.clone();
        let tab_log = self.tab_log.clone();
        let accepted_log = self.accepted_log.clone();
        let rejected_log = self.rejected_log.clone();
        let accept_all_count = self.accept_all_count.clone();
        let resolved_log = self.resolved_log.clone();
        let replied_log = self.replied_log.clone();

        let agents = vec![
            CursorAgent::new("writer", "Copywriter")
                .color(hex(0x4fb0fe))
                .icon(CursorAgentIcon::Pen)
                .cost(0.04),
            CursorAgent::new("reviewer", "Reviewer")
                .color(hex(0xa651f0))
                .icon(CursorAgentIcon::Spark)
                .cost(0.02),
        ];

        let blocks = vec![
            DocBlock::title("t1", "Release Checklist"),
            DocBlock::paragraph(
                "p1",
                "Verify webhook signing and migrate billing callbacks safely.",
            ),
        ];

        let suggestions = vec![
            DocSuggestion::new("s1", "writer", "p1", 7)
                .remove(7)
                .insert("HMAC webhook")
                .note("Clarify signature algorithm."),
            DocSuggestion::new("s2", "reviewer", "p1", 35)
                .remove(7)
                .insert("invoice")
                .note("Match service naming."),
        ];

        let comments = vec![
            DocComment::new("c1", "reviewer", "p1", "Should we keep the legacy header?")
                .pos(0.88, 0.5)
                .open(false),
        ];

        let tabs = vec![DocTab::new("spec", "Spec"), DocTab::new("api", "API")];

        div().p(px(16.)).child(
            AgentCursors::new("acu-test", agents, blocks)
                .title("Release Checklist")
                .tabs(tabs)
                .default_tab("spec")
                .suggestions(suggestions)
                .comments(comments)
                .cursor(
                    "writer",
                    AgentCursor::new("p1")
                        .at(20)
                        .doing("Tightening copy…")
                        .typing(true),
                )
                .w(px(640.))
                .pin(AgentCursorsPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_following_change(move |id, _, _| {
                    followed_log.borrow_mut().push(id.map(ToOwned::to_owned));
                })
                .on_tab_change(move |tab, _, _| {
                    tab_log.borrow_mut().push(tab.to_owned());
                })
                .on_accept(move |sug, _, _| {
                    accepted_log.borrow_mut().push(sug.id.to_string());
                })
                .on_reject(move |sug, _, _| {
                    rejected_log.borrow_mut().push(sug.id.to_string());
                })
                .on_accept_all(move |_, _| {
                    *accept_all_count.borrow_mut() += 1;
                })
                .on_resolve_comment(move |c, _, _| {
                    resolved_log.borrow_mut().push(c.id.to_string());
                })
                .on_reply(move |c, text, _, _| {
                    replied_log
                        .borrow_mut()
                        .push((c.id.to_string(), text.to_owned()));
                }),
        )
    }
}

type MountedHost<'a> = (
    Rc<RefCell<Vec<Option<String>>>>,
    Rc<RefCell<Vec<String>>>,
    Rc<RefCell<Vec<String>>>,
    Rc<RefCell<Vec<String>>>,
    Rc<RefCell<usize>>,
    Rc<RefCell<Vec<String>>>,
    Rc<RefCell<Vec<(String, String)>>>,
    &'a mut VisualTestContext,
);

fn mount_host(cx: &mut TestAppContext) -> MountedHost<'_> {
    cx.update(crate::init);
    let followed_log = Rc::new(RefCell::new(Vec::new()));
    let tab_log = Rc::new(RefCell::new(Vec::new()));
    let accepted_log = Rc::new(RefCell::new(Vec::new()));
    let rejected_log = Rc::new(RefCell::new(Vec::new()));
    let accept_all_count = Rc::new(RefCell::new(0usize));
    let resolved_log = Rc::new(RefCell::new(Vec::new()));
    let replied_log = Rc::new(RefCell::new(Vec::new()));

    let fl = followed_log.clone();
    let tl = tab_log.clone();
    let al = accepted_log.clone();
    let rl = rejected_log.clone();
    let ac = accept_all_count.clone();
    let rsl = resolved_log.clone();
    let rpl = replied_log.clone();

    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| InteractiveHost {
            followed_log: fl,
            tab_log: tl,
            accepted_log: al,
            rejected_log: rl,
            accept_all_count: ac,
            resolved_log: rsl,
            replied_log: rpl,
        });
        Root::new(view, window, cx)
    });
    vcx.refresh().expect("initial draw");
    (
        followed_log,
        tab_log,
        accepted_log,
        rejected_log,
        accept_all_count,
        resolved_log,
        replied_log,
        vcx,
    )
}

#[gpui_kit::test]
fn following_agent_toggle_and_tab_switching(cx: &mut TestAppContext) {
    let (followed, tabs, _, _, _, _, _, vcx) = mount_host(cx);

    let face_b = vcx.update(|w, _| w.find_by_label("Follow Copywriter").bounds());
    vcx.simulate_click(face_b.center(), Modifiers::none());
    vcx.refresh().expect("after follow");
    assert_eq!(followed.borrow().as_slice(), &[Some("writer".to_owned())]);

    // Click again to unfollow
    let face_b2 = vcx.update(|w, _| w.find_by_label("Follow Copywriter").bounds());
    vcx.simulate_click(face_b2.center(), Modifiers::none());
    vcx.refresh().expect("after unfollow");
    assert_eq!(
        followed.borrow().as_slice(),
        &[Some("writer".to_owned()), None]
    );

    // Switch tab to API
    let tab_b = vcx.update(|w, _| w.find_by_label("API").bounds());
    vcx.simulate_click(tab_b.center(), Modifiers::none());
    vcx.refresh().expect("after tab switch");
    assert_eq!(tabs.borrow().as_slice(), &["api".to_owned()]);
}

#[gpui_kit::test]
fn suggestion_accept_reject_and_accept_all_callbacks(cx: &mut TestAppContext) {
    let (_, _, accepted, rejected, accept_all, _, _, vcx) = mount_host(cx);

    // Open popover for s1 and click Accept
    let s1_b = vcx.update(|w, _| w.find_by_label("Suggestion s1").bounds());
    vcx.simulate_click(s1_b.center(), Modifiers::none());
    vcx.refresh().expect("after s1 open");

    let acc_b = vcx.update(|w, _| w.find_by_label("Accept suggestion").bounds());
    vcx.simulate_click(acc_b.center(), Modifiers::none());
    vcx.refresh().expect("after s1 accept");
    assert_eq!(accepted.borrow().as_slice(), &["s1".to_owned()]);

    // Open popover for s2 and click Reject
    let s2_b = vcx.update(|w, _| w.find_by_label("Suggestion s2").bounds());
    vcx.simulate_click(s2_b.center(), Modifiers::none());
    vcx.refresh().expect("after s2 open");

    let rej_b = vcx.update(|w, _| w.find_by_label("Reject suggestion").bounds());
    vcx.simulate_click(rej_b.center(), Modifiers::none());
    vcx.refresh().expect("after s2 reject");
    assert_eq!(rejected.borrow().as_slice(), &["s2".to_owned()]);

    // Accept all button in header
    let all_b = vcx.update(|w, _| w.find_by_label("Accept all").bounds());
    vcx.simulate_click(all_b.center(), Modifiers::none());
    vcx.refresh().expect("after accept all");
    assert_eq!(*accept_all.borrow(), 1);
}

#[gpui_kit::test]
fn comment_pin_expand_reply_and_resolve(cx: &mut TestAppContext) {
    let (_, _, _, _, _, resolved, replied, vcx) = mount_host(cx);

    // Expand collapsed comment teardrop
    let pin_b = vcx.update(|w, _| w.find_by_label("Comment by Reviewer").bounds());
    vcx.simulate_click(pin_b.center(), Modifiers::none());
    vcx.refresh().expect("after pin expand");

    // Focus reply box, type reply, press Enter
    let reply_b = vcx.update(|w, _| w.find_by_label("Reply box c1").bounds());
    vcx.simulate_click(reply_b.center(), Modifiers::none());
    vcx.refresh().expect("after reply focus");
    vcx.simulate_input("Keep it for 7 days");
    vcx.simulate_keystrokes("enter");
    vcx.refresh().expect("after reply submit");
    assert_eq!(
        replied.borrow().as_slice(),
        &[("c1".to_owned(), "Keep it for 7 days".to_owned())]
    );

    // Click resolve check button
    let res_b = vcx.update(|w, _| w.find_by_label("Resolve comment c1").bounds());
    vcx.simulate_click(res_b.center(), Modifiers::none());
    vcx.refresh().expect("after resolve");
    assert_eq!(resolved.borrow().as_slice(), &["c1".to_owned()]);
    let _unused: SharedString = "ok".into();
}

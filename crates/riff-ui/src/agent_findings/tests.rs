use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, Role, SharedString, Styled as _,
    TestAppContext, Window, div, px,
};

use super::{
    AgentFindings, AgentFindingsAvatar, AgentFindingsPin, AgentFindingsStatus, Finding,
    FindingAgent, FindingSeverity, agent_initials, brand_avatar_image, format_cap_count,
    format_relative_time, visible_findings,
};

const NOW: i64 = 1_760_000_000_000;

#[test]
fn format_relative_time_matches_all_buckets() {
    assert_eq!(format_relative_time(NOW, NOW), "now");
    assert_eq!(format_relative_time(NOW + 5_000, NOW), "now");
    assert_eq!(format_relative_time(NOW - 4_999, NOW), "now");
    assert_eq!(format_relative_time(NOW - 5_000, NOW), "5s");
    assert_eq!(format_relative_time(NOW - 59_000, NOW), "59s");
    assert_eq!(format_relative_time(NOW - 60_000, NOW), "1m");
    assert_eq!(format_relative_time(NOW - 3_599_000, NOW), "59m");
    assert_eq!(format_relative_time(NOW - 3_600_000, NOW), "1h");
    assert_eq!(format_relative_time(NOW - 86_399_000, NOW), "23h");
    assert_eq!(format_relative_time(NOW - 86_400_000, NOW), "1d");
    assert_eq!(format_relative_time(NOW - 3 * 86_400_000, NOW), "3d");
}

#[test]
fn agent_defaults_clamping_counts_and_brand_avatars_work() {
    let running = FindingAgent::new("a1", "Security", 3, 10)
        .model("Opus 4.6")
        .step("Scanning routes");
    assert_eq!(running.resolved_status(), AgentFindingsStatus::Running);
    assert_eq!(running.clamped_done(), 3);

    let overflow = FindingAgent::new("a2", "Schema lint", 14, 10);
    assert_eq!(overflow.resolved_status(), AgentFindingsStatus::Done);
    assert_eq!(overflow.clamped_done(), 10);

    let failed = FindingAgent::new("a3", "Fuzzer", 10, 10).status(AgentFindingsStatus::Failed);
    assert_eq!(failed.resolved_status(), AgentFindingsStatus::Failed);

    assert_eq!(format_cap_count(0), "0");
    assert_eq!(format_cap_count(999), "999");
    assert_eq!(format_cap_count(1000), "999+");

    assert_eq!(agent_initials("Schema lint"), "SL");
    assert_eq!(agent_initials("Security"), "S");
    assert_eq!(agent_initials("  api  gateway  check"), "AG");

    assert_eq!(
        brand_avatar_image(&AgentFindingsAvatar::Claude, false)
            .expect("claude")
            .frame_count(),
        1
    );
    assert_eq!(
        brand_avatar_image(&AgentFindingsAvatar::OpenAi, false)
            .expect("openai light")
            .frame_count(),
        1
    );
    assert_eq!(
        brand_avatar_image(&AgentFindingsAvatar::OpenAi, true)
            .expect("openai dark")
            .frame_count(),
        1
    );
    assert_eq!(
        brand_avatar_image(&AgentFindingsAvatar::Gemini, false)
            .expect("gemini")
            .frame_count(),
        1
    );
    assert!(brand_avatar_image(&AgentFindingsAvatar::Initials("SL".into()), false).is_none());
}

#[test]
fn visible_findings_sorts_newest_first_filters_and_caps_rows() {
    let findings = vec![
        Finding::new("f1", "sec", "Oldest", FindingSeverity::Note, NOW - 90_000),
        Finding::new(
            "f2",
            "sql",
            "Middle",
            FindingSeverity::Warning,
            NOW - 30_000,
        ),
        Finding::new(
            "f3",
            "sec",
            "Newest",
            FindingSeverity::Critical,
            NOW - 2_000,
        ),
        Finding::new(
            "f4",
            "sql",
            "Second",
            FindingSeverity::Warning,
            NOW - 10_000,
        ),
    ];

    let top2 = visible_findings(&findings, None, 2);
    assert_eq!(
        top2.iter().map(|f| f.id.as_ref()).collect::<Vec<_>>(),
        vec!["f3", "f4"]
    );

    let only_sec = visible_findings(&findings, Some("sec"), 4);
    assert_eq!(
        only_sec.iter().map(|f| f.id.as_ref()).collect::<Vec<_>>(),
        vec!["f3", "f1"]
    );
}

struct Host {
    opened: Rc<RefCell<Vec<SharedString>>>,
    width: f32,
    empty: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        let (agents, findings) = if self.empty {
            (Vec::new(), Vec::new())
        } else {
            (
                vec![
                    FindingAgent::new("sec", "Security", 7, 12)
                        .avatar(AgentFindingsAvatar::Claude)
                        .step("Checking auth middleware"),
                    FindingAgent::new("schema", "Schema lint", 10, 10)
                        .avatar(AgentFindingsAvatar::Initials("SL".into())),
                ],
                vec![
                    Finding::new(
                        "f1",
                        "sec",
                        "Unescaped query parameter in search",
                        FindingSeverity::Critical,
                        NOW - 3_000,
                    )
                    .location("src/api/search.ts:84"),
                    Finding::new(
                        "f2",
                        "schema",
                        "Missing composite index on orders",
                        FindingSeverity::Warning,
                        NOW - 45_000,
                    )
                    .location("migrations/014.sql:22"),
                ],
            )
        };

        div().w(px(self.width + 20.0)).p(px(10.)).child(
            AgentFindings::new("af-test", agents, findings)
                .title("Verification")
                .now(NOW)
                .rows(4)
                .width(px(self.width))
                .pin(AgentFindingsPin {
                    selected_agent: None,
                    freeze: Some(Duration::ZERO),
                })
                .on_open(move |finding, _, _| {
                    opened.borrow_mut().push(finding.id.clone());
                }),
        )
    }
}

#[gpui_kit::test]
fn agent_row_filters_findings_chip_clears_and_finding_opens(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let opened: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let opened_cb = opened.clone();

    let (_, vcx) = cx.add_window_view(move |_, _| Host {
        opened: opened_cb,
        width: 640.0,
        empty: false,
    });
    vcx.refresh().expect("initial draw");

    // 2 agent buttons + 2 finding buttons = 4 buttons initially
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Button).len()), 4);

    // Click finding -> fires on_open
    let f2_bounds = vcx.update(|w, _| {
        w.find_by_label("Missing composite index on orders")
            .bounds()
    });
    vcx.simulate_click(f2_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after finding open");
    assert_eq!(opened.borrow().as_slice(), &[SharedString::from("f2")]);

    // Click Security agent row -> filters feed to 1 finding + adds clear-filter chip
    let sec_bounds = vcx.update(|w, _| w.find_by_label("Filter by Security").bounds());
    vcx.simulate_click(sec_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after filter");
    // 2 agent buttons + 1 clear-filter chip + 1 finding button = 4 buttons
    let chip_bounds = vcx.update(|w, _| w.find_by_label("Clear filter: Security").bounds());
    let f1_bounds = vcx.update(|w, _| {
        w.find_by_label("Unescaped query parameter in search")
            .bounds()
    });
    vcx.simulate_click(f1_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after filtered finding click");
    assert_eq!(
        opened.borrow().as_slice(),
        &[SharedString::from("f2"), SharedString::from("f1")]
    );

    // Click clear-filter chip -> restores both findings
    vcx.simulate_click(chip_bounds.center(), Modifiers::none());
    vcx.refresh().expect("after clear chip");
    let _restored = vcx.update(|w, _| {
        w.find_by_label("Missing composite index on orders")
            .bounds()
    });

    // Clicking the same agent twice toggles the filter off
    let sec_again = vcx.update(|w, _| w.find_by_label("Filter by Security").bounds());
    vcx.simulate_click(sec_again.center(), Modifiers::none());
    vcx.refresh().expect("filter on again");
    let _chip = vcx.update(|w, _| w.find_by_label("Clear filter: Security").bounds());
    vcx.simulate_click(sec_again.center(), Modifiers::none());
    vcx.refresh().expect("filter toggled off");
    let _both = vcx.update(|w, _| {
        w.find_by_label("Missing composite index on orders")
            .bounds()
    });
}

#[gpui_kit::test]
fn empty_and_narrow_layouts_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_, vcx_empty) = cx.add_window_view(|_, _| Host {
        opened: Rc::new(RefCell::new(Vec::new())),
        width: 640.0,
        empty: true,
    });
    vcx_empty.refresh().expect("empty draw");

    let (_, vcx_narrow) = cx.add_window_view(|_, _| Host {
        opened: Rc::new(RefCell::new(Vec::new())),
        width: 420.0,
        empty: false,
    });
    vcx_narrow.refresh().expect("narrow draw");
}

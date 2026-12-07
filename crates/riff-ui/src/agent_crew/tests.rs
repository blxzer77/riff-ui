use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::Root;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AppContext as _, Bounds, Context, IntoElement, Modifiers, ParentElement as _, Render, Role,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

use super::*;

fn sample_lead() -> CrewAgent {
    CrewAgent::new("lead", "Orchestrator")
        .model("opus-4.5")
        .status(AgentCrewStatus::Active)
        .activity("Coordinating Q4 launch across branches")
        .task("Orchestrate research, checkout migration, and QA verification")
        .context(68.0)
        .context_limit(200_000)
        .cost(0.52)
        .tokens(148_000)
        .started(1_700_000_000_000)
        .tools([
            CrewTool::brand("GitHub", "github"),
            CrewTool::brand("Linear", "linear"),
            CrewTool::brand("Vercel", "vercel"),
            CrewTool::brand("Notion", "notion"),
            CrewTool::brand("Slack", "slack"),
        ])
        .handoff(CrewHandoff::new(
            "Engineer",
            "Migration diff ready for review",
        ))
        .children([
            CrewAgent::new("research", "Researcher")
                .model("sonnet-4.5")
                .status(AgentCrewStatus::Done)
                .activity("Published pricing matrix")
                .context(38.0)
                .cost(0.14)
                .tokens(42_000)
                .started(1_700_000_005_000)
                .ended(1_700_000_090_000)
                .tools([CrewTool::brand("Notion", "notion")])
                .children([CrewAgent::new("docs", "Docs Crawler")
                    .status(AgentCrewStatus::Idle)
                    .activity("Waiting for next crawl")
                    .context(12.0)]),
            CrewAgent::new("coder", "Engineer")
                .model("opus-4.5")
                .status(AgentCrewStatus::Waiting)
                .activity("Approve staging schema migration 042?")
                .task("Apply billing schema migration and update checkout endpoints")
                .context(84.0)
                .context_limit(200_000)
                .cost(0.31)
                .tokens(168_000)
                .started(1_700_000_040_000)
                .tools([
                    CrewTool::brand("GitHub", "github"),
                    CrewTool::brand("Vercel", "vercel"),
                ])
                .children([CrewAgent::new("deployer", "Deployer")
                    .status(AgentCrewStatus::Paused)
                    .activity("Paused before staging rollout")
                    .context(55.0)]),
            CrewAgent::new("reviewer", "QA Auditor")
                .model("haiku-4.5")
                .status(AgentCrewStatus::Failed)
                .activity("Preview smoke check timed out after 30s")
                .context(96.0)
                .context_limit(128_000)
                .cost(0.08)
                .tokens(123_000)
                .started(1_700_000_095_000)
                .ended(1_700_000_125_000),
        ])
}

#[test]
fn formatters_match_upstream_spec() {
    assert_eq!(format_cost(0.0), "$0.00");
    assert_eq!(format_cost(f64::NAN), "$0.00");
    assert_eq!(format_cost(0.002), "<$0.01");
    assert_eq!(format_cost(0.0049), "<$0.01");
    assert_eq!(format_cost(0.005), "$0.01");
    assert_eq!(format_cost(0.52), "$0.52");
    assert_eq!(format_cost(9.99), "$9.99");
    assert_eq!(format_cost(10.0), "$10");
    assert_eq!(format_cost(15.0), "$15");
    assert_eq!(format_cost(1250.4), "$1,250");

    assert_eq!(format_duration(-5_000), "0s");
    assert_eq!(format_duration(0), "0s");
    assert_eq!(format_duration(42_000), "42s");
    assert_eq!(format_duration(125_000), "2m 05s");
    assert_eq!(format_duration(3_840_000), "1h 04m");
    assert_eq!(format_duration(259_200_000), "3d 0h");

    assert_eq!(format_tokens(0), "0");
    assert_eq!(format_tokens(450), "450");
    assert_eq!(format_tokens(1_000), "1k");
    assert_eq!(format_tokens(136_000), "136k");
    assert_eq!(format_tokens(200_000), "200k");
    assert_eq!(format_tokens(1_000_000), "1M");
    assert_eq!(format_tokens(1_200_000), "1.2M");
    assert_eq!(format_tokens(2_040_000), "2M");
}

#[test]
fn pixel_pattern_is_deterministic_symmetric_and_dense() {
    for id in [
        "",
        "a",
        "?",
        "lead",
        "research",
        "coder",
        "reviewer",
        "docs",
        "agent-with-long-identifier-12345",
    ] {
        let grid = pixel_pattern(id);
        assert_eq!(grid, pixel_pattern(id), "must be deterministic for {id:?}");
        for row in 0..3 {
            assert_eq!(
                grid[row * 3],
                grid[row * 3 + 2],
                "row {row} must be symmetric for {id:?}"
            );
        }
        let lit = grid.iter().filter(|&&b| b).count();
        assert!(
            lit >= 5,
            "expected at least 5 lit dots for {id:?}, got {lit}"
        );
    }
    // '?' is ASCII 63 (0b111111) -> all 9 cells lit on attempt 0.
    assert_eq!(pixel_pattern("?"), [true; 9]);
}

#[test]
fn context_clamping_tones_and_labels_match_spec() {
    assert_eq!(clamp_context_pct(-12.0), 0.0);
    assert_eq!(clamp_context_pct(f32::NAN), 0.0);
    assert_eq!(clamp_context_pct(38.0), 38.0);
    assert_eq!(clamp_context_pct(140.0), 100.0);

    assert_eq!(context_tone(0.0), ContextTone::Normal);
    assert_eq!(context_tone(79.9), ContextTone::Normal);
    assert_eq!(context_tone(80.0), ContextTone::Warn);
    assert_eq!(context_tone(94.9), ContextTone::Warn);
    assert_eq!(context_tone(95.0), ContextTone::Danger);
    assert_eq!(context_tone(120.0), ContextTone::Danger);

    assert_eq!(format_context_label(68.0, Some(200_000)), "136k / 200k");
    assert_eq!(format_context_label(38.0, None), "38%");
    assert_eq!(format_context_label(120.0, None), "100%");
    assert_eq!(format_context_label(-10.0, Some(200_000)), "0 / 200k");
}

#[test]
fn layout_thresholds_and_connector_path_math_match_spec() {
    let lead = sample_lead();
    // 3 children, each with depth <= 1: 3 * (222 + 24) + 2 * 8 = 754
    assert!((wide_min_width(&lead) - 754.0).abs() < 0.01);
    assert!(is_wide_layout(760.0, &lead));
    assert!(!is_wide_layout(750.0, &lead));
    assert!(!is_wide_layout(420.0, &lead));

    // 4 sub-agents: 4 * 246 + 3 * 8 = 1008 -> indented at 760
    let mut four = CrewAgent::new("lead", "Lead");
    for i in 0..4 {
        four = four.child(CrewAgent::new(format!("c{i}"), format!("Sub {i}")));
    }
    assert!((wide_min_width(&four) - 1008.0).abs() < 0.01);
    assert!(!is_wide_layout(760.0, &four));
    assert!(is_wide_layout(1020.0, &four));

    // Single agent without children stays centered at 222px+
    let solo = CrewAgent::new("solo", "Solo");
    assert_eq!(wide_min_width(&solo), CARD_W);
    assert!(is_wide_layout(360.0, &solo));

    // Wide connector geometry
    let parent_b = Bounds::new(point(px(250.), px(20.)), size(px(222.), px(100.)));
    let centered_child = Bounds::new(point(px(250.), px(160.)), size(px(222.), px(100.)));
    let straight = compute_wide_elbow(parent_b, centered_child);
    assert!(straight.straight);
    assert_eq!(straight.start, (361.0, 120.0));
    assert_eq!(straight.end, (361.0, 160.0));

    let right_child = Bounds::new(point(px(504.), px(160.)), size(px(222.), px(100.)));
    let bent = compute_wide_elbow(parent_b, right_child);
    assert!(!bent.straight);
    assert_eq!(bent.mid_y, 140.0);
    assert_eq!(bent.radius, 8.0);

    // Indented elbow geometry: parent.x + 17 -> child.x (indented 24px -> dx = 7px -> r = 7px)
    let sub_parent = Bounds::new(point(px(10.), px(160.)), size(px(222.), px(100.)));
    let grand = Bounds::new(point(px(34.), px(270.)), size(px(222.), px(80.)));
    let elbow = compute_indented_elbow(sub_parent, grand);
    assert_eq!(elbow.start, (27.0, 260.0));
    assert_eq!(elbow.end, (34.0, 295.0));
    assert_eq!(elbow.radius, 7.0);
}

type SteerLog = Rc<RefCell<Vec<(String, CrewSteerAction)>>>;

struct CrewHost {
    steers: SteerLog,
}

impl Render for CrewHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let steers = self.steers.clone();
        div().size_full().p(px(16.)).child(
            AgentCrew::new("acr-test", sample_lead())
                .title("Q4 Launch")
                .width(px(760.))
                .now(1_700_000_180_000)
                .pin(AgentCrewPin {
                    open_agent: None,
                    open_projects: false,
                    freeze: Some(Duration::ZERO),
                })
                .on_steer(move |agent, action, _, _| {
                    steers.borrow_mut().push((agent.id.to_string(), action));
                }),
        )
    }
}

fn mount_crew(cx: &mut TestAppContext) -> (SteerLog, &mut VisualTestContext) {
    cx.update(crate::init);
    let steers: SteerLog = Rc::new(RefCell::new(Vec::new()));
    let log_for_view = steers.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| CrewHost {
            steers: log_for_view,
        });
        Root::new(view, window, cx)
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial draw");
    (steers, vcx)
}

#[gpui_kit::test]
fn card_click_opens_details_and_steering_actions_fire(cx: &mut TestAppContext) {
    let (steers, vcx) = mount_crew(cx);

    // 1. Click active Lead -> open details dialog -> Pause
    let lead_b = vcx.update(|w, _| w.find_by_label("Orchestrator").bounds());
    vcx.simulate_click(lead_b.center(), Modifiers::none());
    vcx.refresh().expect("after open lead");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 1);
    let _ = vcx.update(|w, _| w.find_by_label("Orchestrator details").bounds());

    let pause_b = vcx.update(|w, _| w.find_by_label("Pause").bounds());
    vcx.simulate_click(pause_b.center(), Modifiers::none());
    vcx.refresh().expect("after pause");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 0);

    // 2. Waiting Engineer -> Approve
    let eng_b = vcx.update(|w, _| w.find_by_label("Engineer").bounds());
    vcx.simulate_click(eng_b.center(), Modifiers::none());
    vcx.refresh().expect("after open engineer");
    let approve_b = vcx.update(|w, _| w.find_by_label("Approve").bounds());
    vcx.simulate_click(approve_b.center(), Modifiers::none());
    vcx.refresh().expect("after approve");

    // 3. Failed QA Auditor -> Retry
    let qa_b = vcx.update(|w, _| w.find_by_label("QA Auditor").bounds());
    vcx.simulate_click(qa_b.center(), Modifiers::none());
    vcx.refresh().expect("after open qa");
    let retry_b = vcx.update(|w, _| w.find_by_label("Retry").bounds());
    vcx.simulate_click(retry_b.center(), Modifiers::none());
    vcx.refresh().expect("after retry");

    // 4. Paused Deployer -> Resume
    let dep_b = vcx.update(|w, _| w.find_by_label("Deployer").bounds());
    vcx.simulate_click(dep_b.center(), Modifiers::none());
    vcx.refresh().expect("after open deployer");
    let resume_b = vcx.update(|w, _| w.find_by_label("Resume").bounds());
    vcx.simulate_click(resume_b.center(), Modifiers::none());
    vcx.refresh().expect("after resume");

    assert_eq!(
        steers.borrow().as_slice(),
        &[
            ("lead".to_owned(), CrewSteerAction::Pause),
            ("coder".to_owned(), CrewSteerAction::Approve),
            ("reviewer".to_owned(), CrewSteerAction::Retry),
            ("deployer".to_owned(), CrewSteerAction::Resume),
        ]
    );
}

#[gpui_kit::test]
fn message_form_submits_text_via_send_button_and_enter(cx: &mut TestAppContext) {
    let (steers, vcx) = mount_crew(cx);

    // Submit via Send button
    let lead_b = vcx.update(|w, _| w.find_by_label("Orchestrator").bounds());
    vcx.simulate_click(lead_b.center(), Modifiers::none());
    vcx.refresh().expect("open lead");

    let msg_b = vcx.update(|w, _| w.find_by_label("Message Orchestrator").bounds());
    vcx.simulate_click(msg_b.center(), Modifiers::none());
    vcx.refresh().expect("open message form");

    vcx.simulate_input("Prioritize checkout tests");
    vcx.run_until_parked();
    vcx.refresh().expect("after typing");

    let send_b = vcx.update(|w, _| w.find_by_label("Send message to Orchestrator").bounds());
    vcx.simulate_click(send_b.center(), Modifiers::none());
    vcx.refresh().expect("after click send");

    // Submit via Enter key
    let lead_b = vcx.update(|w, _| w.find_by_label("Orchestrator").bounds());
    vcx.simulate_click(lead_b.center(), Modifiers::none());
    vcx.refresh().expect("reopen lead");

    let msg_b = vcx.update(|w, _| w.find_by_label("Message Orchestrator").bounds());
    vcx.simulate_click(msg_b.center(), Modifiers::none());
    vcx.refresh().expect("reopen message form");

    vcx.simulate_input("Ship when green");
    vcx.run_until_parked();
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    vcx.refresh().expect("after enter submit");

    assert_eq!(
        steers.borrow().as_slice(),
        &[
            (
                "lead".to_owned(),
                CrewSteerAction::Message("Prioritize checkout tests".to_owned())
            ),
            (
                "lead".to_owned(),
                CrewSteerAction::Message("Ship when green".to_owned())
            ),
        ]
    );
}

#[gpui_kit::test]
fn project_switcher_dropdown_opens_and_switches_project(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let switched: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let switched_for_view = switched.clone();

    struct ProjHost {
        switched: Rc<RefCell<Vec<String>>>,
    }

    impl Render for ProjHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let log = self.switched.clone();
            let projects = vec![
                AgentCrewProject::new("checkout", "Checkout v2", sample_lead()),
                AgentCrewProject::new(
                    "search",
                    "Search index",
                    CrewAgent::new("search-lead", "Index Lead")
                        .model("sonnet-4.5")
                        .status(AgentCrewStatus::Active)
                        .activity("Rebuilding vector shards"),
                ),
            ];
            div().size_full().p(px(16.)).child(
                AgentCrew::from_projects("acr-proj-test", projects)
                    .default_project("checkout")
                    .width(px(760.))
                    .pin(AgentCrewPin {
                        open_agent: None,
                        open_projects: false,
                        freeze: Some(Duration::ZERO),
                    })
                    .on_project_change(move |pid, _, _| {
                        log.borrow_mut().push(pid.to_owned());
                    }),
            )
        }
    }

    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| ProjHost {
            switched: switched_for_view,
        });
        Root::new(view, window, cx)
    });
    vcx.update(|w, _| w.activate_window());
    vcx.refresh().expect("initial project draw");

    let trig_b = vcx.update(|w, _| w.find_by_label("Switch project: Checkout v2").bounds());
    vcx.simulate_click(trig_b.center(), Modifiers::none());
    vcx.refresh().expect("after open project dropdown");
    assert_eq!(
        vcx.update(|w, _| w.find_all_by_role(Role::ListBox).len()),
        1
    );

    let opt_b = vcx.update(|w, _| w.find_by_label("Search index").bounds());
    vcx.simulate_click(opt_b.center(), Modifiers::none());
    vcx.refresh().expect("after switch project");

    assert_eq!(switched.borrow().as_slice(), &["search"]);
    assert_eq!(
        vcx.update(|w, _| w.find_all_by_role(Role::ListBox).len()),
        0
    );
    let _ = vcx.update(|w, _| w.find_by_label("Index Lead").bounds());
}

#[gpui_kit::test]
fn keyboard_navigation_moves_focus_and_toggles_details(cx: &mut TestAppContext) {
    let (_steers, vcx) = mount_crew(cx);

    // Click Lead card to focus root at "lead" and open details
    let lead_b = vcx.update(|w, _| w.find_by_label("Orchestrator").bounds());
    vcx.simulate_click(lead_b.center(), Modifiers::none());
    vcx.refresh().expect("open lead");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 1);

    // Escape closes details while keeping root focus
    vcx.simulate_keystrokes("escape");
    vcx.refresh().expect("escape closes details");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 0);

    // ArrowDown moves focus from "lead" -> "research", Enter opens Researcher details
    vcx.simulate_keystrokes("down");
    vcx.refresh().expect("after down");
    vcx.simulate_keystrokes("enter");
    vcx.refresh().expect("after enter");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 1);
    let _ = vcx.update(|w, _| w.find_by_label("Researcher details").bounds());

    // Escape closes Researcher details
    vcx.simulate_keystrokes("escape");
    vcx.refresh().expect("after second escape");
    assert_eq!(vcx.update(|w, _| w.find_all_by_role(Role::Dialog).len()), 0);
}

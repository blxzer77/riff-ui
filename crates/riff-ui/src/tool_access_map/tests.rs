use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};

use super::style::{avatar_image, tool_icon_image};
use super::{
    AccessTool, AgentAvatar, AgentToolGrant, MapAgent, MapAgentStatus, ToolAccessMap,
    ToolAccessMapPin, ToolAccessState, ToolCall, ToolCallStatus, ToolIcon,
    build_connector_polyline, derive_tool_state, format_duration, format_time, resolve_tools,
    slice_polyline, wide_stage_geometry,
};

#[test]
fn derive_tool_state_covers_all_five_states() {
    assert_eq!(derive_tool_state(None), ToolAccessState::Blocked);

    let idle = AgentToolGrant::new("notion");
    assert_eq!(derive_tool_state(Some(&idle)), ToolAccessState::Idle);

    let used = AgentToolGrant::new("slack").call(ToolCall::new("c1", ToolCallStatus::Done, "{}"));
    assert_eq!(derive_tool_state(Some(&used)), ToolAccessState::Used);

    let failed = AgentToolGrant::new("github")
        .call(ToolCall::new("c1", ToolCallStatus::Done, "{}"))
        .call(ToolCall::new("c2", ToolCallStatus::Failed, "{}").error("429"));
    assert_eq!(derive_tool_state(Some(&failed)), ToolAccessState::Failed);

    // Running takes precedence even if another call failed
    let running = AgentToolGrant::new("stripe")
        .call(ToolCall::new("c1", ToolCallStatus::Running, "{}"))
        .call(ToolCall::new("c2", ToolCallStatus::Failed, "{}"));
    assert_eq!(derive_tool_state(Some(&running)), ToolAccessState::Running);
}

#[test]
fn resolve_tools_deduplicates_agent_union_in_order() {
    let agents = vec![
        MapAgent::new("a1", "Alpha")
            .tool(AgentToolGrant::new("slack").name("Slack"))
            .tool(AgentToolGrant::new("github").name("GitHub")),
        MapAgent::new("a2", "Beta")
            .tool(AgentToolGrant::new("github").name("GitHub"))
            .tool(AgentToolGrant::new("stripe").name("Stripe")),
    ];

    let inferred = resolve_tools(&agents, &[]);
    let ids: Vec<&str> = inferred.iter().map(|t| t.id.as_ref()).collect();
    assert_eq!(ids, vec!["slack", "github", "stripe"]);

    let explicit = vec![AccessTool::new("notion", "Notion")];
    let kept = resolve_tools(&agents, &explicit);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].id.as_ref(), "notion");
}

#[test]
fn formatters_and_wide_geometry_match_spec() {
    assert_eq!(format_time(0.0), "0:00");
    assert_eq!(format_time(74_000.0), "1:14");
    assert_eq!(format_time(3_661_000.0), "1:01:01");

    assert_eq!(format_duration(420.0), "420ms");
    assert_eq!(format_duration(1_450.0), "1.5s");
    assert_eq!(format_duration(18_200.0), "18s");
    assert_eq!(format_duration(125_000.0), "2m 05s");

    let g6 = wide_stage_geometry(6);
    assert_eq!((g6.left_count, g6.right_count), (3, 3));
    // 3*46 + 2*12 + 28 = 190
    assert_eq!(g6.map_h, 190.0);

    let g1 = wide_stage_geometry(1);
    assert_eq!((g1.left_count, g1.right_count), (1, 0));
    assert_eq!(g1.map_h, 148.0);

    let poly = build_connector_polyline(130.0, 37.0, 210.0, 95.0);
    assert_eq!((poly[0].0, poly[0].1), (130.0, 37.0));
    let last = poly.last().unwrap();
    assert_eq!((last.0, last.1), (210.0, 95.0));
    let slice = slice_polyline(&poly, 10.0, 40.0);
    assert!(slice.len() >= 2);
}

#[test]
fn tool_icons_and_avatars_rasterize_cleanly() {
    for icon in [
        ToolIcon::Slack,
        ToolIcon::GitHub,
        ToolIcon::Notion,
        ToolIcon::Figma,
        ToolIcon::Stripe,
        ToolIcon::Postgres,
        ToolIcon::Terminal,
        ToolIcon::Browser,
    ] {
        for dark in [false, true] {
            for gray in [false, true] {
                let img = tool_icon_image(&icon, dark, gray).expect("tool icon");
                assert_eq!(img.frame_count(), 1);
            }
        }
    }
    for av in [
        AgentAvatar::Claude,
        AgentAvatar::OpenAi,
        AgentAvatar::Gemini,
        AgentAvatar::Grok,
    ] {
        for dark in [false, true] {
            let img = avatar_image(&av, dark).expect("agent avatar");
            assert_eq!(img.frame_count(), 1);
        }
    }
}

fn sample_tools() -> Vec<AccessTool> {
    vec![
        AccessTool::new("slack", "Slack")
            .icon(ToolIcon::Slack)
            .description("Post thread updates"),
        AccessTool::new("github", "GitHub")
            .icon(ToolIcon::GitHub)
            .description("Read PR diffs and checks"),
        AccessTool::new("stripe", "Stripe")
            .icon(ToolIcon::Stripe)
            .description("Inspect invoices and webhooks"),
        AccessTool::new("notion", "Notion")
            .icon(ToolIcon::Notion)
            .description("Search runbooks"),
        AccessTool::new("figma", "Figma")
            .icon(ToolIcon::Figma)
            .description("Read design tokens"),
    ]
}

fn sample_agents() -> Vec<MapAgent> {
    vec![
        MapAgent::new("billing", "Billing agent")
            .model("Claude Opus")
            .avatar(AgentAvatar::Claude)
            .status(MapAgentStatus::Running)
            .task("Reconcile failed EU VAT webhook retries")
            .tool(AgentToolGrant::new("stripe").call(
                ToolCall::new("s1", ToolCallStatus::Running, r#"{"event":"evt_92"}"#).at(94_000.0),
            ))
            .tool(
                AgentToolGrant::new("github")
                    .call(
                        ToolCall::new("g1", ToolCallStatus::Done, r#"{"pr":418}"#)
                            .output(r#"{"files":6,"status":"clean"}"#)
                            .at(12_000.0)
                            .duration(340.0),
                    )
                    .call(
                        ToolCall::new("g2", ToolCallStatus::Failed, r#"{"pr":418,"check":"ci"}"#)
                            .error("HTTP 429 rate limit exceeded")
                            .at(48_000.0)
                            .duration(810.0)
                            .replay(true),
                    ),
            )
            .tool(
                AgentToolGrant::new("slack").call(
                    ToolCall::new("k1", ToolCallStatus::Done, r##"{"channel":"#ops"}"##)
                        .output("ok")
                        .at(30_000.0)
                        .duration(210.0),
                ),
            )
            .tool(AgentToolGrant::new("notion")),
        MapAgent::new("release", "Release bot")
            .model("GPT-5")
            .avatar(AgentAvatar::OpenAi)
            .status(MapAgentStatus::Done)
            .task("Assemble v2.15 changelog")
            .tool(AgentToolGrant::new("github"))
            .tool(AgentToolGrant::new("figma")),
    ]
}

type ReplayLog = Rc<RefCell<Vec<(SharedString, String, SharedString, SharedString)>>>;

struct Host {
    width: f32,
    single_agent: bool,
    agent_changes: Rc<RefCell<Vec<SharedString>>>,
    replays: ReplayLog,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let agent_changes = self.agent_changes.clone();
        let replays = self.replays.clone();
        let mut agents = sample_agents();
        if self.single_agent {
            agents.truncate(1);
        }

        div().p(px(8.)).child(
            ToolAccessMap::new("tam-test", agents)
                .tools(sample_tools())
                .w(px(self.width))
                .pin(ToolAccessMapPin {
                    freeze: Some(Duration::ZERO),
                    ..Default::default()
                })
                .on_agent_change(move |id, _, _| {
                    agent_changes.borrow_mut().push(id.to_owned().into());
                })
                .on_replay(move |call, input, tool, agent, _, _| {
                    replays.borrow_mut().push((
                        call.id.clone(),
                        input.to_owned(),
                        tool.id.clone(),
                        agent.id.clone(),
                    ));
                }),
        )
    }
}

#[gpui_kit::test]
fn tabs_calls_panel_edit_replay_and_blocked_tools_work_interactively(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let agent_changes = Rc::new(RefCell::new(Vec::new()));
    let replays: ReplayLog = Rc::new(RefCell::new(Vec::new()));

    let (_, vcx) = cx.add_window_view(|_, _| Host {
        width: 640.0,
        single_agent: false,
        agent_changes: agent_changes.clone(),
        replays: replays.clone(),
    });
    let vcx: &mut VisualTestContext = vcx;
    vcx.refresh().expect("initial draw");

    // 1. Clicking blocked Figma tool on Billing agent does NOT open Calls panel
    let figma_b = vcx.update(|w, _| w.find_by_label("Figma").bounds());
    vcx.simulate_click(figma_b.center(), Modifiers::none());
    vcx.refresh().expect("after clicking blocked tool");

    // 2. Clicking accessible GitHub tool opens Calls overlay panel
    let gh_b = vcx.update(|w, _| w.find_by_label("GitHub").bounds());
    vcx.simulate_click(gh_b.center(), Modifiers::none());
    vcx.refresh().expect("after opening GitHub calls panel");
    let _panel_b = vcx.update(|w, _| w.find_by_label("GitHub calls").bounds());

    // 3. Select earlier call g1, then click Replay -> fires on_replay for g1
    let g1_b = vcx.update(|w, _| w.find_by_label("Call g1").bounds());
    vcx.simulate_click(g1_b.center(), Modifiers::none());
    vcx.refresh().expect("after selecting call g1");

    let replay_b = vcx.update(|w, _| w.find_by_label("Replay").bounds());
    vcx.simulate_click(replay_b.center(), Modifiers::none());
    vcx.refresh().expect("after replay click");
    assert_eq!(
        replays.borrow().as_slice(),
        &[(
            SharedString::from("g1"),
            r#"{"pr":418}"#.to_owned(),
            SharedString::from("github"),
            SharedString::from("billing"),
        )]
    );

    // 4. Enter Edit input mode -> Run triggers on_replay & exits edit mode
    let edit_b = vcx.update(|w, _| w.find_by_label("Edit input").bounds());
    vcx.simulate_click(edit_b.center(), Modifiers::none());
    vcx.refresh().expect("after entering edit mode");
    let _cancel_b = vcx.update(|w, _| w.find_by_label("Cancel").bounds());
    let run_b = vcx.update(|w, _| w.find_by_label("Run").bounds());
    vcx.simulate_click(run_b.center(), Modifiers::none());
    vcx.refresh().expect("after run click");
    assert_eq!(replays.borrow().len(), 2);

    // 5. Click Back to map, then switch agent tab to Release bot
    let back_b = vcx.update(|w, _| w.find_by_label("Back to map").bounds());
    vcx.simulate_click(back_b.center(), Modifiers::none());
    vcx.refresh().expect("after back to map");

    let tab_b = vcx.update(|w, _| w.find_by_label("Release bot").bounds());
    vcx.simulate_click(tab_b.center(), Modifiers::none());
    vcx.refresh().expect("after switching tab");
    assert_eq!(
        agent_changes.borrow().as_slice(),
        &[SharedString::from("release")]
    );
}

#[gpui_kit::test]
fn single_agent_and_narrow_layouts_render_cleanly(cx: &mut TestAppContext) {
    cx.update(crate::init);

    let (_, vcx_single) = cx.add_window_view(|_, _| Host {
        width: 640.0,
        single_agent: true,
        agent_changes: Rc::new(RefCell::new(Vec::new())),
        replays: Rc::new(RefCell::new(Vec::new())),
    });
    vcx_single.refresh().expect("single agent draws cleanly");

    let (_, vcx_narrow) = cx.add_window_view(|_, _| Host {
        width: 460.0,
        single_agent: false,
        agent_changes: Rc::new(RefCell::new(Vec::new())),
        replays: Rc::new(RefCell::new(Vec::new())),
    });
    vcx_narrow.refresh().expect("narrow draws cleanly");
}

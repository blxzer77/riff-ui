//! Every component riff-story shows. To add one:
//!
//! 1. `stories/<slug>.json` — its cells, shared with the reference generator;
//! 2. `tools/reference/adapters/<slug>.jsx` — the cells as riff-uiux renders them;
//! 3. `src/components/<slug>.rs` — the cells as riff-ui renders them, and
//!    optionally a free-form demo;
//! 4. one entry below.
//!
//! `every_story_cell_builds` (in `components`) fails if a story names a cell
//! or prop its component does not handle.

use gpui_kit::{AnyElement, AnyView, App, Window};

use crate::components;
use crate::story::{self, PinnedState, Props, Story};

/// What a cell is shown with besides its props: a pinned pointer or focus
/// state, and the moment looping animations are held at, so the live cell
/// shows the same frame as its reference picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pin {
    pub state: Option<PinnedState>,
    pub freeze: Option<std::time::Duration>,
}

/// Builds the live component for one cell. Rejects props it does not handle.
pub type CellFn = fn(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String>;
/// Builds a component's free-form demo page.
pub type DemoFn = fn(&mut Window, &mut App) -> AnyView;

pub struct Entry {
    pub story: Story,
    pub cell: CellFn,
    pub demo: Option<DemoFn>,
}

/// A page that is not a component, such as the token palette.
pub struct Page {
    pub slug: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub view: DemoFn,
}

macro_rules! entry {
    ($slug:literal, $module:ident) => {
        Entry {
            story: story::parse(include_str!(concat!("../../../stories/", $slug, ".json")))
                .unwrap_or_else(|e| panic!("stories/{}.json: {e}", $slug)),
            cell: components::$module::cell,
            demo: components::$module::DEMO,
        }
    };
}

pub fn entries() -> Vec<Entry> {
    vec![
        entry!("agent-checkpoints", agent_checkpoints),
        entry!("agent-crew", agent_crew),
        entry!("agent-cursors", agent_cursors),
        entry!("agent-findings", agent_findings),
        entry!("agent-fleet", agent_fleet),
        entry!("agent-gallery", agent_gallery),
        entry!("agent-graph", agent_graph),
        entry!("agent-handoff", agent_handoff),
        entry!("agent-inbox", agent_inbox),
        entry!("agent-lanes", agent_lanes),
        entry!("agent-ledger", agent_ledger),
        entry!("agent-monitor", agent_monitor),
        entry!("agent-plan", agent_plan),
        entry!("agent-queue", agent_queue),
        entry!("agent-recap", agent_recap),
        entry!("agent-sequence", agent_sequence),
        entry!("agent-steering", agent_steering),
        entry!("agent-team", agent_team),
        entry!("agent-trail", agent_trail),
        entry!("agent-tree", agent_tree),
        entry!("ai-answer", ai_answer),
        entry!("app-directory", app_directory),
        entry!("approval-card", approval_card),
        entry!("approval-gates", approval_gates),
        entry!("autonomy-dial", autonomy_dial),
        entry!("avatar", avatar),
        entry!("away-summary", away_summary),
        entry!("badge", badge),
        entry!("billing-schedule", billing_schedule),
        entry!("blur-crossfade", blur_crossfade),
        entry!("breadcrumb", breadcrumb),
        entry!("breakdown-chart", breakdown_chart),
        entry!("button", button),
        entry!("card", card),
        entry!("change-summary", change_summary),
        entry!("chat-composer", chat_composer),
        entry!("checkbox", checkbox),
        entry!("cited-answer", cited_answer),
        entry!("client-context", client_context),
        entry!("code-block", code_block),
        entry!("collaboration-stream", collaboration_stream),
        entry!("color-picker", color_picker),
        entry!("combobox", combobox),
        entry!("command-menu", command_menu),
        entry!("comment-thread", comment_thread),
        entry!("comments-panel", comments_panel),
        entry!("commit-trail", commit_trail),
        entry!("compact-breakdown", compact_breakdown),
        entry!("conflict-radar", conflict_radar),
        entry!("context-map", context_map),
        entry!("context-menu", context_menu),
        entry!("context-window", context_window),
        entry!("cost-waterfall", cost_waterfall),
        entry!("cover-flow", cover_flow),
        entry!("data-table", data_table),
        entry!("date-picker", date_picker),
        entry!("date-range-picker", date_range_picker),
        entry!("decision-inbox", decision_inbox),
        entry!("decision-tree", decision_tree),
        entry!("delegate-board", delegate_board),
        entry!("dialog", dialog),
        entry!("diff-timeline", diff_timeline),
        entry!("dropdown-menu", dropdown_menu),
        entry!("dropzone", dropzone),
        entry!("email-draft", email_draft),
        entry!("empty-calendar", empty_calendar),
        entry!("empty-state", empty_state),
        entry!("enrichment-orbit", enrichment_orbit),
        entry!("experiment-card", experiment_card),
        entry!("fallback-chain", fallback_chain),
        entry!("fan-out-grid", fan_out_grid),
        entry!("filter-menu", filter_menu),
        entry!("flow-builder", flow_builder),
        entry!("form-field", form_field),
        entry!("frost-cloud", frost_cloud),
        entry!("ghosted-chat", ghosted_chat),
        entry!("glow-cloud", glow_cloud),
        entry!("glow-keyboard", glow_keyboard),
        entry!("gradient-floor", gradient_floor),
        entry!("gradient-text", gradient_text),
        entry!("grid-background", grid_background),
        entry!("hover-card", hover_card),
        entry!("icon-button", icon_button),
        entry!("inline-diff", inline_diff),
        entry!("inspect-agent-card", inspect_agent_card),
        entry!("inspect-composer", inspect_composer),
        entry!("integration-beam", integration_beam),
        entry!("integration-flow", integration_flow),
        entry!("integration-grid", integration_grid),
        entry!("integration-picker", integration_picker),
        entry!("integration-settings", integration_settings),
        entry!("invoice-credit", invoice_credit),
        entry!("judge-bracket", judge_bracket),
        entry!("kbd", kbd),
        entry!("kpi-board", kpi_board),
        entry!("kpi-chart", kpi_chart),
        entry!("layer-stack", layer_stack),
        entry!("lead-sourcing", lead_sourcing),
        entry!("live-session", live_session),
        entry!("logo-cluster", logo_cluster),
        entry!("logo-marquee", logo_marquee),
        entry!("memory-graph", memory_graph),
        entry!("memory-panel", memory_panel),
        entry!("message-actions", message_actions),
        entry!("metrics-dashboard", metrics_dashboard),
        entry!("model-picker", model_picker),
        entry!("model-usage", model_usage),
        entry!("model-wheel", model_wheel),
        entry!("notification-stack", notification_stack),
        entry!("number-input", number_input),
        entry!("number-ticker", number_ticker),
        entry!("otp-input", otp_input),
        entry!("outreach-branches", outreach_branches),
        entry!("pagination", pagination),
        entry!("parallel-attempts", parallel_attempts),
        entry!("permission-request", permission_request),
        entry!("popover", popover),
        entry!("pricing-plans", pricing_plans),
        entry!("profile-menu", profile_menu),
        entry!("progress-tracker", progress_tracker),
        entry!("project-card", project_card),
        entry!("project-flow", project_flow),
        entry!("prompt-library", prompt_library),
        entry!("rate-limit-planner", rate_limit_planner),
        entry!("rating", rating),
        entry!("reaction-bar", reaction_bar),
        entry!("reasoning-summary", reasoning_summary),
        entry!("region-dach", region_dach),
        entry!("resizable", resizable),
        entry!("review-center", review_center),
        entry!("root-cause-tree", root_cause_tree),
        entry!("run-controls", run_controls),
        entry!("running-now", running_now),
        entry!("scheduled-runs", scheduled_runs),
        entry!("scroll-area", scroll_area),
        entry!("segmented-control", segmented_control),
        entry!("select", select),
        entry!("separator", separator),
        entry!("setup-guide", setup_guide),
        entry!("shimmer-loader", shimmer_loader),
        entry!("side-folder", side_folder),
        entry!("skeleton", skeleton),
        entry!("smart-recommendation", smart_recommendation),
        entry!("spinner", spinner),
        entry!("stat-card", stat_card),
        entry!("stepper-form", stepper_form),
        entry!("switch", switch),
        entry!("tab-overload", tab_overload),
        entry!("tag-input", tag_input),
        entry!("task-board", task_board),
        entry!("team-invite", team_invite),
        entry!("testimonial-wall", testimonial_wall),
        entry!("text-area", text_area),
        entry!("text-field", text_field),
        entry!("text-reveal", text_reveal),
        entry!("thinking-loader", thinking_loader),
        entry!("thinking-state", thinking_state),
        entry!("tilt-card", tilt_card),
        entry!("time-picker", time_picker),
        entry!("tips-panel", tips_panel),
        entry!("toggle-group", toggle_group),
        entry!("tool-access-map", tool_access_map),
        entry!("tool-call-card", tool_call_card),
        entry!("tooltip", tooltip),
        entry!("trace-waterfall", trace_waterfall),
        entry!("tree-view", tree_view),
        entry!("trend-chart", trend_chart),
        entry!("usage-meter", usage_meter),
        entry!("voice-orb", voice_orb),
        entry!("world-map", world_map),
        entry!("writing-assistant", writing_assistant),
    ]
}

pub fn pages() -> Vec<Page> {
    vec![Page {
        slug: "tokens",
        name: "Tokens",
        category: "Foundations",
        view: components::tokens::view,
    }]
}

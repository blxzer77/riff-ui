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
        entry!("agent-gallery", agent_gallery),
        entry!("ai-answer", ai_answer),
        entry!("app-directory", app_directory),
        entry!("avatar", avatar),
        entry!("badge", badge),
        entry!("billing-schedule", billing_schedule),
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
        entry!("color-picker", color_picker),
        entry!("combobox", combobox),
        entry!("command-menu", command_menu),
        entry!("comment-thread", comment_thread),
        entry!("comments-panel", comments_panel),
        entry!("compact-breakdown", compact_breakdown),
        entry!("context-menu", context_menu),
        entry!("data-table", data_table),
        entry!("date-picker", date_picker),
        entry!("date-range-picker", date_range_picker),
        entry!("decision-inbox", decision_inbox),
        entry!("dialog", dialog),
        entry!("dropdown-menu", dropdown_menu),
        entry!("dropzone", dropzone),
        entry!("email-draft", email_draft),
        entry!("empty-state", empty_state),
        entry!("experiment-card", experiment_card),
        entry!("filter-menu", filter_menu),
        entry!("form-field", form_field),
        entry!("gradient-text", gradient_text),
        entry!("grid-background", grid_background),
        entry!("hover-card", hover_card),
        entry!("icon-button", icon_button),
        entry!("integration-settings", integration_settings),
        entry!("kbd", kbd),
        entry!("kpi-board", kpi_board),
        entry!("kpi-chart", kpi_chart),
        entry!("logo-marquee", logo_marquee),
        entry!("message-actions", message_actions),
        entry!("metrics-dashboard", metrics_dashboard),
        entry!("model-picker", model_picker),
        entry!("model-usage", model_usage),
        entry!("notification-stack", notification_stack),
        entry!("number-input", number_input),
        entry!("number-ticker", number_ticker),
        entry!("otp-input", otp_input),
        entry!("pagination", pagination),
        entry!("popover", popover),
        entry!("profile-menu", profile_menu),
        entry!("progress-tracker", progress_tracker),
        entry!("project-card", project_card),
        entry!("rating", rating),
        entry!("reaction-bar", reaction_bar),
        entry!("region-dach", region_dach),
        entry!("resizable", resizable),
        entry!("scroll-area", scroll_area),
        entry!("segmented-control", segmented_control),
        entry!("select", select),
        entry!("separator", separator),
        entry!("setup-guide", setup_guide),
        entry!("shimmer-loader", shimmer_loader),
        entry!("skeleton", skeleton),
        entry!("smart-recommendation", smart_recommendation),
        entry!("spinner", spinner),
        entry!("stat-card", stat_card),
        entry!("stepper-form", stepper_form),
        entry!("switch", switch),
        entry!("tag-input", tag_input),
        entry!("task-board", task_board),
        entry!("testimonial-wall", testimonial_wall),
        entry!("text-area", text_area),
        entry!("text-field", text_field),
        entry!("thinking-loader", thinking_loader),
        entry!("thinking-state", thinking_state),
        entry!("time-picker", time_picker),
        entry!("tips-panel", tips_panel),
        entry!("toggle-group", toggle_group),
        entry!("tooltip", tooltip),
        entry!("tree-view", tree_view),
        entry!("trend-chart", trend_chart),
        entry!("usage-meter", usage_meter),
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

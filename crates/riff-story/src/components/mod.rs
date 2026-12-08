//! One module per component: its story cells and an optional demo.

pub mod agent_activity;
pub mod agent_chat;
pub mod agent_chat_progress;
pub mod agent_chat_rail;
pub mod agent_checkpoints;
pub mod agent_crew;
pub mod agent_cursors;
pub mod agent_findings;
pub mod agent_fleet;
pub mod agent_gallery;
pub mod agent_graph;
pub mod agent_handoff;
pub mod agent_inbox;
pub mod agent_inbox_board;
pub mod agent_lanes;
pub mod agent_ledger;
pub mod agent_memory;
pub mod agent_monitor;
pub mod agent_orchestration;
pub mod agent_permissions;
pub mod agent_plan;
pub mod agent_queue;
pub mod agent_recap;
pub mod agent_run;
pub mod agent_run_detail;
pub mod agent_schedules;
pub mod agent_sequence;
pub mod agent_skills;
pub mod agent_steering;
pub mod agent_tasks;
pub mod agent_team;
pub mod agent_thread;
pub mod agent_trail;
pub mod agent_tree;
pub mod agent_usage;
pub mod agents;
pub mod ai_answer;
pub mod analytics;
pub mod app_directory;
pub mod app_shell;
pub mod app_shell_flat;
pub mod approval_card;
pub mod approval_gates;
pub mod assistant_home;
pub mod assistant_overview;
pub mod autonomy_dial;
pub mod avatar;
pub mod away_summary;
pub mod badge;
pub mod billing_schedule;
pub mod blur_crossfade;
pub mod breadcrumb;
pub mod breakdown_chart;
pub mod button;
pub mod card;
pub mod change_summary;
pub mod chat_composer;
pub mod checkbox;
pub mod cited_answer;
pub mod client_context;
pub mod code_block;
pub mod collaboration_stream;
pub mod color_picker;
pub mod combobox;
pub mod command_menu;
pub mod comment_thread;
pub mod comments_panel;
pub mod commit_trail;
pub mod compact_breakdown;
pub mod conflict_radar;
pub mod context_map;
pub mod context_menu;
pub mod context_window;
pub mod cost_waterfall;
pub mod cover_flow;
pub mod crm;
pub mod data_table;
pub mod date_picker;
pub mod date_range_picker;
pub mod decision_card;
pub mod decision_inbox;
pub mod decision_tree;
pub mod delegate_board;
pub mod dialog;
pub mod diff_timeline;
pub mod dropdown_menu;
pub mod dropzone;
pub mod email_draft;
pub mod empty_calendar;
pub mod empty_state;
pub mod enrichment_orbit;
pub mod evals;
pub mod experiment_card;
pub mod fallback_chain;
pub mod fan_out_grid;
pub mod files;
pub mod filter_menu;
pub mod flow_builder;
pub mod folder;
pub mod form_field;
pub mod frost_cloud;
pub mod ghosted_chat;
pub mod glass_folder;
pub mod glow_cloud;
pub mod glow_keyboard;
pub mod gradient_floor;
pub mod gradient_text;
pub mod grid_background;
pub mod hover_card;
pub mod icon_button;
pub mod inbox;
pub mod inline_diff;
pub mod inspect_agent_card;
pub mod inspect_composer;
pub mod integration_beam;
pub mod integration_flow;
pub mod integration_grid;
pub mod integration_picker;
pub mod integration_settings;
pub mod integrations;
pub mod invoice_credit;
pub mod judge_bracket;
pub mod kanban;
pub mod kbd;
pub mod kpi_board;
pub mod kpi_chart;
pub mod layer_stack;
pub mod lead_sourcing;
pub mod live_session;
pub mod logo_cluster;
pub mod logo_marquee;
pub mod memory_graph;
pub mod memory_panel;
pub mod message_actions;
pub mod metrics_dashboard;
pub mod mission_control;
pub mod mission_timeline;
pub mod model_picker;
pub mod model_usage;
pub mod model_wheel;
pub mod notification_stack;
pub mod number_input;
pub mod number_ticker;
pub mod onboarding;
pub mod onboarding_brand;
pub mod onboarding_ready;
pub mod onboarding_tone;
pub mod onboarding_website;
pub mod otp_input;
pub mod outreach_branches;
pub mod pagination;
pub mod parallel_attempts;
pub mod permission_request;
pub mod popover;
pub mod pricing_plans;
pub mod profile_menu;
pub mod progress_tracker;
pub mod project_card;
pub mod project_flow;
pub mod prompt_library;
pub mod rate_limit_planner;
pub mod rating;
pub mod reaction_bar;
pub mod reasoning_summary;
pub mod region_dach;
pub mod resizable;
pub mod review_center;
pub mod root_cause_tree;
pub mod run_controls;
pub mod run_inspector;
pub mod running_now;
pub mod scheduled_runs;
pub mod scroll_area;
pub mod segmented_control;
pub mod select;
pub mod separator;
pub mod settings_general;
pub mod settings_members;
pub mod settings_models;
pub mod settings_notifications;
pub mod settings_preferences;
pub mod settings_privacy;
pub mod settings_profile;
pub mod settings_security;
pub mod settings_subscription;
pub mod setup_guide;
pub mod shimmer_loader;
pub mod side_folder;
pub mod skeleton;
pub mod smart_recommendation;
pub mod spinner;
pub mod stat_card;
pub mod stepper_form;
pub mod switch;
pub mod tab_overload;
pub mod tag_input;
pub mod task_board;
pub mod team_invite;
pub mod testimonial_wall;
pub mod text_area;
pub mod text_field;
pub mod text_reveal;
pub mod thinking_loader;
pub mod thinking_state;
pub mod tilt_card;
pub mod time_picker;
pub mod tips_panel;
pub mod toaster;
pub mod toggle_group;
pub mod tokens;
pub mod tool_access_map;
pub mod tool_call_card;
pub mod tooltip;
pub mod trace_waterfall;
pub mod tree_view;
pub mod trend_chart;
pub mod usage_meter;
pub mod voice_orb;
pub mod workflow_builder;
pub mod world_map;
pub mod writing_assistant;

#[cfg(test)]
mod tests {
    use crate::registry::{self, Pin};

    /// Every cell of every story builds on the GPUI side: a story naming a
    /// prop or value its component does not handle fails here, not as a
    /// blank or wrong cell on the Compare tab.
    #[test]
    fn every_story_cell_builds() {
        let mut failures = Vec::new();
        for entry in registry::entries() {
            for cell in entry.story.cells() {
                let pin = Pin {
                    state: cell.state,
                    freeze: None,
                };
                if let Err(error) = (entry.cell)(&cell.key, &cell.props, pin) {
                    failures.push(format!("{}: {}: {error}", entry.story.slug, cell.key));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Story slugs are unique and match their file, which the generator and
    /// the reference directories are named by.
    #[test]
    fn slugs_are_unique() {
        let mut slugs: Vec<_> = registry::entries()
            .iter()
            .map(|e| e.story.slug.clone())
            .chain(registry::pages().iter().map(|p| p.slug.to_owned()))
            .collect();
        let count = slugs.len();
        slugs.sort();
        slugs.dedup();
        assert_eq!(slugs.len(), count, "duplicate slug");
    }
}

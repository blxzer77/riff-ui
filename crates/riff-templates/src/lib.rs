//! riff-templates: full-page application shells and screen templates built on
//! [`riff_ui`] and `gpui-kit`.
//!
//! Dependency direction is strictly unidirectional:
//! `riff-templates -> riff-ui -> gpui-kit`. `riff-ui` never depends on
//! `riff-templates`.

pub mod agent_activity;
pub mod agent_chat;
pub mod agent_chat_progress;
pub mod agent_chat_rail;
pub mod agent_inbox_board;
pub mod agent_memory;
pub mod agent_orchestration;
pub mod agent_permissions;
pub mod agent_run;
pub mod agent_run_detail;
pub mod agent_schedules;
pub(crate) mod agent_shared;
pub mod agent_skills;
pub mod agent_tasks;
pub mod agent_thread;
pub mod agent_usage;
pub mod agents;
pub mod analytics;
pub mod app_shell;
pub mod assistant_home;
pub mod assistant_overview;
pub mod crm;
pub mod evals;
pub mod files;
pub mod folder;
pub mod inbox;
pub mod integrations;
pub mod kanban;
pub mod onboarding;
pub mod onboarding_brand;
pub mod onboarding_frame;
pub mod onboarding_ready;
pub mod onboarding_tone;
pub mod onboarding_website;
pub mod settings_general;
pub mod settings_layout;
pub mod settings_members;
pub mod settings_models;
pub mod settings_notifications;
pub mod settings_preferences;
pub mod settings_privacy;
pub mod settings_profile;
pub mod settings_security;
pub mod settings_subscription;
pub mod workflow_builder;

use gpui_kit::App;

/// Initializes `riff-templates` (delegating to [`riff_ui::init`]).
pub fn init(cx: &mut App) {
    riff_ui::init(cx);
}

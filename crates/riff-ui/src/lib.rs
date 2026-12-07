//! riff-ui: a UI component library built on GPUI.

mod a11y;
pub mod agent_gallery;
pub mod ai_answer;
pub mod app_directory;
pub mod avatar;
pub mod badge;
pub mod billing_schedule;
pub mod breadcrumb;
pub mod breakdown_chart;
pub mod button;
pub mod card;
pub mod change_summary;
pub mod chat_composer;
pub mod checkbox;
pub mod cited_answer;
pub mod civil;
pub mod client_context;
pub mod code_block;
pub mod color_picker;
pub mod combobox;
pub mod command_menu;
pub mod comment_thread;
pub mod comments_panel;
pub mod compact_breakdown;
pub mod context_menu;
pub mod data_table;
pub mod date_picker;
pub mod date_range_picker;
pub mod decision_inbox;
pub mod dialog;
pub mod dropdown_menu;
pub mod dropzone;
pub mod email_draft;
pub mod empty_state;
pub mod experiment_card;
mod field;
pub mod filter_menu;
pub mod form_field;
pub mod gradient_text;
pub mod grid_background;
pub mod hover_card;
pub mod icon_button;
pub mod integration_settings;
pub mod kbd;
pub mod kpi_board;
pub mod kpi_chart;
pub mod logo_marquee;
pub(crate) mod map_render;
mod menu;
pub mod message_actions;
pub mod metrics_dashboard;
pub mod model_picker;
pub mod model_usage;
pub mod notification_stack;
pub mod number_input;
pub mod number_ticker;
pub mod otp_input;
mod overlay;
pub mod pagination;
pub(crate) mod paint;
pub mod popover;
pub mod profile_menu;
pub mod progress_tracker;
pub mod project_card;
pub mod rating;
pub mod reaction_bar;
pub mod region_dach;
pub mod resizable;
pub mod scroll_area;
pub mod segmented_control;
pub mod select;
pub mod separator;
pub mod setup_guide;
pub mod shimmer_loader;
pub mod skeleton;
pub mod smart_recommendation;
pub mod spinner;
pub mod stat_card;
pub mod stepper_form;
pub mod switch;
pub mod tag_input;
pub mod task_board;
pub mod testimonial_wall;
pub mod text_area;
pub mod text_field;
pub mod theme;
pub mod thinking_loader;
pub mod thinking_state;
pub mod time_picker;
pub mod tips_panel;
pub mod toggle_group;
pub mod tooltip;
pub mod tree_view;
pub mod trend_chart;
pub mod usage_meter;
pub mod world_map;
pub mod writing_assistant;

use std::borrow::Cow;

use gpui_kit::App;

/// Inter Regular and Medium, the two weights riff-uiux uses, registered so
/// every machine draws the tokens' `--riff-font` at the same widths.
const INTER: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-Medium.ttf"),
];

pub(crate) fn inter_font_bytes(weight: gpui_kit::FontWeight) -> &'static [u8] {
    if weight.0 >= 450. { INTER[1] } else { INTER[0] }
}

/// Initializes riff-ui. Call once before using any component.
pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    for font in INTER {
        cx.text_system()
            .add_fonts(vec![Cow::Borrowed(font)])
            .expect("bundled Inter parses");
    }
    theme::init(cx);
}

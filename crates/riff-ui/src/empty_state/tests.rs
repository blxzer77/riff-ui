use gpui_kit::px;

use super::{EmptyState, EmptyStateIcon};
use crate::button::Button;
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn builder_defaults_and_modifiers() {
    let es = EmptyState::new("No schedules yet");
    assert_eq!(es.title.as_ref(), "No schedules yet");
    assert!(es.text.is_none());
    assert!(es.actions.is_empty());
    assert!(matches!(es.icon, EmptyStateIcon::Default));
    assert!(!es.bare);
    assert!(!es.tall);

    let es = es
        .text("Runs you ask an agent to repeat show up here.")
        .no_icon()
        .bare(true)
        .tall(true)
        .w(px(480.))
        .h(px(240.))
        .action(Button::new("new").label("New schedule").secondary().small());

    assert_eq!(
        es.text.as_deref(),
        Some("Runs you ask an agent to repeat show up here.")
    );
    assert!(matches!(es.icon, EmptyStateIcon::None));
    assert!(es.bare);
    assert!(es.tall);
    assert_eq!(es.width, Some(px(480.)));
    assert_eq!(es.height, Some(px(240.)));
    assert_eq!(es.actions.len(), 1);
}

#[test]
fn empty_text_is_treated_as_none() {
    let es = EmptyState::new("Empty").text("");
    assert!(es.text.is_none());
}

#[test]
fn look_tracks_theme_modes() {
    let light = super::style::Look::from_theme(&RiffTheme::new(ThemeMode::Light));
    let dark = super::style::Look::from_theme(&RiffTheme::new(ThemeMode::Dark));
    assert_ne!(light.frame, dark.frame);
    assert_eq!(light.radius, px(11.));
    assert_eq!(dark.radius, px(11.));
}

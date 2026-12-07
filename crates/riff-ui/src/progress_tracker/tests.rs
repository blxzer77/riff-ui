use std::time::Duration;

use super::{ProgressStep, ProgressTracker};
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn builder_configures_title_steps_and_autoplay() {
    let steps = vec![
        ProgressStep::new("a", "Connect tools").done(true),
        ProgressStep::new("b", "Create workspace"),
    ];
    let pt = ProgressTracker::new("pt", steps)
        .title("Setup")
        .auto_play(true)
        .interval(Duration::from_millis(1500));
    assert_eq!(pt.title.as_ref(), "Setup");
    assert_eq!(pt.steps.len(), 2);
    assert!(pt.steps[0].done);
    assert!(!pt.steps[1].done);
    assert!(pt.auto_play);
    assert_eq!(pt.interval, Duration::from_millis(1500));
}

#[test]
fn look_adapts_to_theme() {
    let light = super::style::Look::from_theme(&RiffTheme::new(ThemeMode::Light));
    let dark = super::style::Look::from_theme(&RiffTheme::new(ThemeMode::Dark));
    assert_ne!(light.track, dark.track);
    assert_ne!(light.card, dark.card);
}

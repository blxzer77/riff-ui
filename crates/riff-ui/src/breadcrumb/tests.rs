use super::{Breadcrumb, BreadcrumbItem, BreadcrumbSeparator, folded_count};
use crate::theme::{RiffTheme, ThemeMode};

#[test]
fn folded_count_respects_max_items_and_keeps_first_and_last() {
    assert_eq!(folded_count(0, 4, 0), 0);
    assert_eq!(folded_count(1, 4, 0), 0);
    assert_eq!(folded_count(4, 4, 0), 0);
    assert_eq!(folded_count(5, 4, 0), 1);
    assert_eq!(folded_count(6, 4, 0), 2);
    // max_items < 2 clamps to 2 so first and last remain.
    assert_eq!(folded_count(5, 1, 0), 3);
    // Extra width folding never hides first or last.
    assert_eq!(folded_count(5, 4, 10), 3);
}

#[test]
fn builder_configures_items_and_separator() {
    let items = vec![
        BreadcrumbItem::new("Agents").href("/agents"),
        BreadcrumbItem::new("Reviewer").href("/agents/rev"),
        BreadcrumbItem::new("Run #42"),
    ];
    let bc = Breadcrumb::new("bc", items)
        .separator(BreadcrumbSeparator::Slash)
        .max_items(3)
        .accessibility_label("Run path");
    assert_eq!(bc.items.len(), 3);
    assert_eq!(bc.separator, BreadcrumbSeparator::Slash);
    assert_eq!(bc.max_items, 3);
    assert_eq!(bc.accessibility_label.as_ref(), "Run path");
    assert!(bc.items[0].is_interactive());
    assert!(!bc.items[2].is_interactive());
}

#[test]
fn look_switches_with_theme_mode() {
    let light = super::style::Look::from_theme(&RiffTheme::new(ThemeMode::Light));
    let dark = super::style::Look::from_theme(&RiffTheme::new(ThemeMode::Dark));
    assert_ne!(light.wash, dark.wash);
    assert_ne!(light.glow, dark.glow);
}

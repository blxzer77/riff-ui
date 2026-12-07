use super::*;

#[test]
fn filter_menu_builds_groups_and_chip_prefixes() {
    let g = FilterGroup::new(
        "deal",
        "Deal size",
        [
            FilterOption::new("s", "Under $5k"),
            FilterOption::new("l", "Over $50k"),
        ],
    )
    .chip_prefix("Deal: ");
    assert_eq!(g.options.len(), 2);
    assert_eq!(g.chip_prefix.as_deref(), Some("Deal: "));
}

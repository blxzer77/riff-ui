use super::*;

#[test]
fn toggle_group_dedupes_items() {
    let tg = ToggleGroup::new("tg").items([
        ToggleGroupItem::new("bold", "B"),
        ToggleGroupItem::new("bold", "B2"),
        ToggleGroupItem::new("italic", "I"),
    ]);
    assert_eq!(tg.items.len(), 2);
    assert_eq!(tg.items[0].label.as_deref(), Some("B"));
    assert_eq!(tg.items[1].value.as_ref(), "italic");
}

#[test]
fn toggle_group_metrics_match_sizes() {
    let sm = ToggleMetrics::for_size(ToggleGroupSize::Sm, 7.);
    let md = ToggleMetrics::for_size(ToggleGroupSize::Md, 7.);
    let lg = ToggleMetrics::for_size(ToggleGroupSize::Lg, 7.);
    assert_eq!(sm.height, px(26.));
    assert_eq!(md.height, px(30.));
    assert_eq!(lg.height, px(36.));
    assert_eq!(sm.radius, px(6.));
    assert_eq!(md.radius, px(8.));
    assert_eq!(lg.radius, px(10.));
}

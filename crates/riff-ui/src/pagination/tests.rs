use super::{Pagination, normalized_sizes, page_for_new_size, slots};

#[test]
fn slots_keeps_constant_length_across_positions() {
    assert_eq!(slots(1, 5, 1), vec![1, 2, 3, 4, 5]);
    assert_eq!(slots(1, 7, 1), vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(slots(1, 52, 1), vec![1, 2, 3, 4, 5, 0, 52]);
    assert_eq!(slots(4, 52, 1), vec![1, 2, 3, 4, 5, 0, 52]);
    assert_eq!(slots(5, 52, 1), vec![1, 0, 4, 5, 6, 0, 52]);
    assert_eq!(slots(25, 52, 1), vec![1, 0, 24, 25, 26, 0, 52]);
    assert_eq!(slots(49, 52, 1), vec![1, 0, 48, 49, 50, 51, 52]);
    assert_eq!(slots(52, 52, 1), vec![1, 0, 48, 49, 50, 51, 52]);
}

#[test]
fn page_for_new_size_preserves_first_visible_row() {
    // Page 2 with size 25 starts at row 26 (index 25). Switching to size 50 keeps it on page 1.
    assert_eq!(page_for_new_size(2, 25, 50), 1);
    // Page 3 with size 25 starts at row 51 (index 50). Switching to size 50 moves to page 2.
    assert_eq!(page_for_new_size(3, 25, 50), 2);
}

#[test]
fn normalized_sizes_includes_current_dedups_and_sorts() {
    assert_eq!(
        normalized_sizes(&[50, 25, 100, 25, 0], 10),
        vec![10, 25, 50, 100]
    );
    assert_eq!(normalized_sizes(&[25, 50], 25), vec![25, 50]);
}

#[test]
fn builder_configures_properties() {
    let p = Pagination::new("pg", 3)
        .total(1284)
        .page_size(25)
        .page_sizes([25, 50, 100])
        .siblings(2)
        .compact(false)
        .disabled(true);
    assert_eq!(p.page, 3);
    assert_eq!(p.total, Some(1284));
    assert_eq!(p.page_size, 25);
    assert_eq!(p.page_sizes, vec![25, 50, 100]);
    assert_eq!(p.siblings, 2);
    assert!(p.disabled);
}

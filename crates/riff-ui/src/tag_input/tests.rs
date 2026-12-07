use super::*;

#[test]
fn split_tag_parts_handles_commas_semicolons_and_spaces() {
    assert_eq!(
        split_tag_parts("a, b; c\nd", false),
        vec!["a", "b", "c", "d"]
    );
    assert_eq!(
        split_tag_parts("one two, three", true),
        vec!["one", "two", "three"]
    );
    assert_eq!(
        split_tag_parts("high priority, docs", false),
        vec!["high priority", "docs"]
    );
}

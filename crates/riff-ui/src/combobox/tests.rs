use super::*;

#[test]
fn avatar_initials_extracts_up_to_two_letters() {
    assert_eq!(avatar_initials("Maya Chen"), "MC");
    assert_eq!(avatar_initials("Alice"), "A");
    assert_eq!(avatar_initials(""), "");
}

#[test]
fn match_ranges_finds_case_insensitive_hits() {
    assert_eq!(match_ranges("Claude Opus", "op"), vec![7..9]);
    assert!(match_ranges("Claude", "   ").is_empty());
}

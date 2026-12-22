use super::*;

#[test]
fn a_comma_separated_line_is_recognised() {
    assert_eq!(sniff_separator("a,b,c"), ',');
}

#[test]
fn a_semicolon_separated_one_is_too() {
    assert_eq!(sniff_separator("a;b;c"), ';');
}

#[test]
fn the_comma_wins_outright_when_a_line_carries_both() {
    assert_eq!(sniff_separator("a,b;c"), ',');
    assert_eq!(sniff_separator("a;b,c"), ',');
}

#[test]
fn a_line_with_neither_answers_the_sentinel() {
    assert_eq!(sniff_separator("a b c"), NO_SEPARATOR_FOUND);
    assert_eq!(sniff_separator(""), NO_SEPARATOR_FOUND);
}

#[test]
fn the_sentinel_is_a_real_character_rather_than_a_flag() {
    // Which is why a caller that ignores it splits on spaces.
    assert_eq!(NO_SEPARATOR_FOUND, ' ');
    assert_ne!(NO_SEPARATOR_FOUND, PREFERRED_SEPARATOR);
    assert_ne!(NO_SEPARATOR_FOUND, ALTERNATIVE_SEPARATOR);
}

#[test]
fn only_presence_is_tested_so_one_stray_comma_misleads_it() {
    // A semicolon-separated line with a comma inside one field.
    assert_eq!(sniff_separator("a;b,c;d"), ',');
}

#[test]
fn the_three_modes_come_from_their_recovered_values() {
    assert_eq!(
        SeparatorStrictness::from_mode(0),
        SeparatorStrictness::Required
    );
    assert_eq!(
        SeparatorStrictness::from_mode(1),
        SeparatorStrictness::Optional
    );
    for mode in [2, -1, 99] {
        assert_eq!(
            SeparatorStrictness::from_mode(mode),
            SeparatorStrictness::Skipped
        );
    }
}

#[test]
fn the_strict_mode_refuses_a_file_it_cannot_read() {
    assert_eq!(
        settle_separator("a b c", SeparatorStrictness::Required),
        Err(NonStandardSeparator)
    );
}

#[test]
fn the_lenient_mode_hands_the_sentinel_back_instead() {
    assert_eq!(
        settle_separator("a b c", SeparatorStrictness::Optional),
        Ok(NO_SEPARATOR_FOUND)
    );
}

#[test]
fn both_modes_agree_whenever_there_is_something_to_find() {
    for line in ["a,b", "a;b"] {
        assert_eq!(
            settle_separator(line, SeparatorStrictness::Required),
            settle_separator(line, SeparatorStrictness::Optional),
            "{line}"
        );
    }
}

#[test]
fn the_third_mode_does_not_read_the_line_at_all() {
    assert_eq!(
        settle_separator("a,b,c", SeparatorStrictness::Skipped),
        Ok(NO_SEPARATOR_FOUND)
    );
}

#[test]
fn the_refusal_says_which_separators_are_accepted() {
    let message = NonStandardSeparator.to_string();

    assert!(message.contains("comma"));
    assert!(message.contains("semicolon"));
}

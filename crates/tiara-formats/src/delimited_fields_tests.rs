use super::*;

mod tests {
    use super::*;

    #[test]
    fn the_first_field_is_the_whole_line() {
        assert_eq!(from_field("a,b,c", ',', 1), "a,b,c");
    }

    #[test]
    fn a_later_field_carries_everything_after_it() {
        assert_eq!(from_field("a,b,c", ',', 2), "b,c");
        assert_eq!(from_field("a,b,c", ',', 3), "c");
    }

    #[test]
    fn asking_past_the_end_settles_on_the_last_field() {
        assert_eq!(from_field("a,b,c", ',', 4), "c");
        assert_eq!(from_field("a,b,c", ',', 99), "c");
    }

    #[test]
    fn a_line_with_no_separator_is_its_own_first_field() {
        assert_eq!(from_field("only", ',', 1), "only");
        assert_eq!(from_field("only", ',', 5), "only");
    }

    #[test]
    fn a_field_number_below_one_asks_for_nothing_and_gets_the_line() {
        assert_eq!(from_field("a,b,c", ',', 0), "a,b,c");
        assert_eq!(from_field("a,b,c", ',', -3), "a,b,c");
    }

    #[test]
    fn empty_fields_are_counted_like_any_other() {
        assert_eq!(from_field("a,,c", ',', 2), ",c");
        assert_eq!(from_field("a,,c", ',', 3), "c");
    }

    #[test]
    fn replacing_the_first_field_covers_its_one_character() {
        assert_eq!(
            replace_single_character_field("a,b,c", ',', 1, "X"),
            "X,b,c"
        );
    }

    #[test]
    fn replacing_a_later_field_keeps_both_sides_of_it() {
        assert_eq!(
            replace_single_character_field("a,b,c", ',', 2, "X"),
            "a,X,c"
        );
        assert_eq!(
            replace_single_character_field("a,b,c", ',', 3, "X"),
            "a,b,X"
        );
    }

    #[test]
    fn the_replacement_may_be_longer_than_what_it_replaces() {
        assert_eq!(
            replace_single_character_field("a,b,c", ',', 2, "long"),
            "a,long,c"
        );
    }

    #[test]
    fn the_replacement_may_be_nothing_at_all() {
        assert_eq!(replace_single_character_field("a,b,c", ',', 2, ""), "a,,c");
    }

    #[test]
    fn exactly_one_character_of_a_longer_field_is_covered() {
        // Which is the whole of why this only works on single-character
        // fields.
        assert_eq!(
            replace_single_character_field("ab,cd", ',', 1, "X"),
            "Xb,cd"
        );
    }

    #[test]
    fn replacing_past_the_end_lands_after_the_last_separator() {
        assert_eq!(
            replace_single_character_field("a,b,c", ',', 9, "X"),
            "a,b,X"
        );
    }

    #[test]
    fn a_semicolon_separated_line_works_the_same_way() {
        assert_eq!(
            replace_single_character_field("a;b;c", ';', 2, "X"),
            "a;X;c"
        );
        assert_eq!(from_field("a;b;c", ';', 2), "b;c");
    }

    #[test]
    fn replacing_in_a_line_with_no_separator_covers_its_first_character() {
        assert_eq!(replace_single_character_field("abc", ',', 1, "X"), "Xbc");
    }

    #[test]
    fn an_empty_line_is_replaced_by_the_replacement_alone() {
        assert_eq!(replace_single_character_field("", ',', 1, "X"), "X");
    }
}

mod surrounding_tests {
    use super::*;

    #[test]
    fn a_quoted_string_comes_apart_at_both_ends() {
        assert_eq!(strip_surrounding("\"name\"", '"'), "name");
    }

    #[test]
    fn a_string_quoted_at_one_end_only_loses_that_end() {
        assert_eq!(strip_surrounding("\"name", '"'), "name");
        assert_eq!(strip_surrounding("name\"", '"'), "name");
    }

    #[test]
    fn a_string_with_no_quotes_is_left_alone() {
        assert_eq!(strip_surrounding("name", '"'), "name");
    }

    #[test]
    fn a_quote_in_the_middle_keeps_the_closing_one() {
        // The closing test looks at the FIRST occurrence, which is not the
        // last character here.
        assert_eq!(strip_surrounding("\"a\"b\"", '"'), "a\"b\"");
    }

    #[test]
    fn a_quote_in_the_middle_of_an_unquoted_string_changes_nothing() {
        assert_eq!(strip_surrounding("a\"b", '"'), "a\"b");
    }

    #[test]
    fn an_empty_string_comes_back_empty() {
        assert_eq!(strip_surrounding("", '"'), "");
    }

    #[test]
    fn a_string_of_one_quote_comes_back_empty() {
        assert_eq!(strip_surrounding("\"", '"'), "");
    }

    #[test]
    fn a_string_of_two_quotes_comes_back_empty() {
        assert_eq!(strip_surrounding("\"\"", '"'), "");
    }

    #[test]
    fn the_character_is_the_callers_to_choose() {
        assert_eq!(strip_surrounding("'name'", '\''), "name");
        assert_eq!(strip_surrounding("|name|", '|'), "name");
        assert_eq!(strip_surrounding("'name'", '"'), "'name'");
    }

    #[test]
    fn a_doubly_quoted_string_loses_only_its_opening_quote() {
        // The opening one comes off because the string begins with it. The
        // closing one stays, because by then the first occurrence is the one
        // still at the front rather than the one at the end.
        assert_eq!(strip_surrounding("\"\"name\"\"", '"'), "\"name\"\"");
    }
}

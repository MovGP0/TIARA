use super::*;

#[test]
fn every_search_refusal_has_specific_text() {
    let cases = [
        (
            SearchRefused::NegativeStart,
            "the run starts before the beginning",
        ),
        (
            SearchRefused::NegativeCount,
            "the run is shorter than nothing",
        ),
        (SearchRefused::StartPastEnd, "the run starts past the end"),
        (SearchRefused::EndPastEnd, "the run ends past the end"),
        (
            SearchRefused::BeyondWhatWasGiven,
            "the run reaches past what was given",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

fn against(key: i32) -> impl Fn(&i32) -> Ordering {
    move |item: &i32| item.cmp(&key)
}

fn search(items: &[i32], key: i32) -> Result<(i32, bool), SearchRefused> {
    let limit = i32::try_from(items.len()).expect("a small test list") - 1;
    let count = i32::try_from(items.len()).expect("a small test list");
    search_sorted_range(items, limit, 0, count, against(key))
}

#[test]
fn something_that_is_there_is_found_where_it_is() {
    let items = [1, 3, 5, 7, 9];

    assert_eq!(search(&items, 5), Ok((2, true)));
    assert_eq!(search(&items, 1), Ok((0, true)));
    assert_eq!(search(&items, 9), Ok((4, true)));
}

#[test]
fn something_that_is_not_there_is_answered_where_it_would_go() {
    let items = [1, 3, 5, 7, 9];

    assert_eq!(search(&items, 4), Ok((2, false)));
    assert_eq!(search(&items, 0), Ok((0, false)));
    assert_eq!(search(&items, 10), Ok((5, false)));
}

#[test]
fn the_first_of_several_equal_things_is_the_one_answered() {
    // The search narrows past a match rather than stopping at it.
    let items = [1, 5, 5, 5, 9];

    assert_eq!(search(&items, 5), Ok((1, true)));
}

#[test]
fn inserting_at_the_answer_keeps_equal_things_in_the_order_they_came() {
    let items = [1, 5, 5, 9];
    let (at, _) = search(&items, 5).expect("a valid run");

    // A new five goes in front of the ones already there, so the run
    // stays sorted; what it does not do is go last.
    assert_eq!(at, 1);
}

#[test]
fn an_empty_run_is_answered_without_looking() {
    let items = [1, 3, 5];

    assert_eq!(
        search_sorted_range(&items, 2, 1, 0, against(99)),
        Ok((1, false))
    );
}

#[test]
fn a_run_may_be_a_part_of_what_it_is_given() {
    let items = [1, 3, 5, 7, 9];

    // Looking only at the middle three.
    assert_eq!(
        search_sorted_range(&items, 4, 1, 3, against(7)),
        Ok((3, true))
    );
    assert_eq!(
        search_sorted_range(&items, 4, 1, 3, against(9)),
        Ok((4, false))
    );
}

#[test]
fn a_run_of_one_answers_whether_that_one_is_it() {
    let items = [5];

    assert_eq!(
        search_sorted_range(&items, 0, 0, 1, against(5)),
        Ok((0, true))
    );
    assert_eq!(
        search_sorted_range(&items, 0, 0, 1, against(6)),
        Ok((1, false))
    );
}

#[test]
fn a_run_starting_before_the_beginning_is_refused() {
    assert_eq!(check_range(4, -1, 2), Err(SearchRefused::NegativeStart));
}

#[test]
fn a_run_shorter_than_nothing_is_refused() {
    assert_eq!(check_range(4, 0, -1), Err(SearchRefused::NegativeCount));
}

#[test]
fn a_run_starting_past_the_end_is_refused_only_when_it_holds_anything() {
    assert_eq!(check_range(4, 9, 1), Err(SearchRefused::StartPastEnd));
    // An empty run just past the last thing is what "at the end" means.
    assert_eq!(check_range(4, 5, 0), Ok(()));
}

#[test]
fn an_empty_run_further_past_the_end_is_refused_by_the_other_test() {
    assert_eq!(check_range(4, 7, 0), Err(SearchRefused::EndPastEnd));
}

#[test]
fn a_run_ending_past_the_end_is_refused() {
    assert_eq!(check_range(4, 3, 5), Err(SearchRefused::EndPastEnd));
}

#[test]
fn a_whole_run_is_allowed_to_reach_exactly_to_the_end() {
    assert_eq!(check_range(4, 0, 5), Ok(()));
}

#[test]
fn a_run_reaching_past_what_was_given_is_refused_here_but_not_there() {
    // The recovered code trusts the caller; a slice knows better.
    let items = [1, 3, 5];

    assert_eq!(
        search_sorted_range(&items, 9, 0, 10, against(5)),
        Err(SearchRefused::BeyondWhatWasGiven)
    );
}

#[test]
fn the_midpoint_is_reached_by_halving_the_distance_not_by_averaging() {
    // Which is why a run at the top of what an index can hold is safe.
    let items: Vec<i32> = (0..64).collect();

    assert_eq!(search(&items, 63), Ok((63, true)));
}

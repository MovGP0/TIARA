use super::*;

#[test]
fn no_attribute_is_written_twice() {
    let mut names: Vec<&str> = ATTRIBUTES.iter().map(|(_, name)| *name).collect();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before);
}

#[test]
fn the_report_has_four_kinds_of_node_and_every_one_carries_something() {
    for node in [
        Node::Case,
        Node::Measurement,
        Node::Condition,
        Node::Parameter,
    ] {
        assert!(!attributes_on(node).is_empty(), "{node:?}");
    }
}

#[test]
fn the_test_case_and_the_measurement_carry_most_of_it() {
    let case = attributes_on(Node::Case).len();
    let measurement = attributes_on(Node::Measurement).len();

    assert!(case + measurement > ATTRIBUTES.len() * 3 / 4);
}

#[test]
fn the_first_attributes_of_a_case_are_what_identifies_it() {
    let case = attributes_on(Node::Case);

    assert_eq!(&case[..4], ["index", "name", "status", "message"]);
}

#[test]
fn two_attribute_names_are_misspelled_and_are_written_that_way_anyway() {
    // A reader that corrects them silently reads nothing.
    for (wrong, right) in MISSPELLED {
        assert!(ATTRIBUTES.iter().any(|(_, name)| *name == wrong), "{wrong}");
        assert!(
            !ATTRIBUTES.iter().any(|(_, name)| *name == right),
            "{right}"
        );
    }
}

#[test]
fn and_both_of_them_are_about_the_reference_a_test_is_checked_against() {
    for (wrong, _) in MISSPELLED {
        let lowered = wrong.to_lowercase();
        assert!(
            lowered.contains("refrence") || lowered.contains("reference"),
            "{wrong}"
        );
    }
}

#[test]
fn each_of_the_three_other_simulators_gets_two_attributes() {
    for (named, result) in OTHER_SIMULATORS {
        assert!(ATTRIBUTES.iter().any(|(_, name)| *name == named), "{named}");
        assert!(
            ATTRIBUTES.iter().any(|(_, name)| *name == result),
            "{result}"
        );
    }
}

#[test]
fn one_of_the_three_spells_its_own_name_two_ways() {
    // So a reader matching the pair by prefix finds nothing for that one.
    assert_eq!(spelt_two_ways(), ["LTspice"]);
}

#[test]
fn the_other_two_are_consistent() {
    let odd = spelt_two_ways();

    assert!(!odd.contains(&"PSpice"));
    assert!(!odd.contains(&"SIMetrix"));
}

#[test]
fn every_outcome_that_went_wrong_writes_the_same_status() {
    // So a reader looking only at the status can tell a pass from a
    // failure but cannot tell why.
    for outcome in [
        Outcome::Failed,
        Outcome::Cancelled,
        Outcome::TimedOut,
        Outcome::SimulationError,
        Outcome::ComparisonError,
    ] {
        assert_eq!(status_for(outcome), Some("Failed"), "{outcome:?}");
    }
}

#[test]
fn and_only_the_message_says_which_it_was() {
    let mut messages: Vec<&str> = [
        Outcome::Cancelled,
        Outcome::TimedOut,
        Outcome::SimulationError,
        Outcome::ComparisonError,
    ]
    .into_iter()
    .filter_map(message_for)
    .collect();
    let before = messages.len();
    messages.sort_unstable();
    messages.dedup();

    assert_eq!(messages.len(), before);
}

#[test]
fn a_test_that_passed_says_so_in_both_places() {
    assert_eq!(status_for(Outcome::Succeeded), Some("Success"));
    assert_eq!(message_for(Outcome::Succeeded), Some("Comparison OK"));
}

#[test]
fn two_of_the_messages_carry_something_of_their_own() {
    let with_holes = STATUS_WORDS
        .iter()
        .filter(|(_, _, message)| message.contains('%'))
        .count();

    assert_eq!(with_holes, 3);
}

#[test]
fn a_run_leaves_a_file_for_each_analysis_and_one_for_its_reference() {
    for (_, run, reference) in RESULT_SUFFIXES {
        assert!(run.starts_with(".testresult."));
        assert!(reference.starts_with(".refresult."));
        assert_eq!(
            run.rsplit('.').next(),
            reference.rsplit('.').next(),
            "{run} {reference}"
        );
    }
}

#[test]
fn the_two_are_told_apart_by_a_word_in_the_name_and_not_by_where_they_sit() {
    for (_, run, reference) in RESULT_SUFFIXES {
        assert_ne!(run, reference);
        assert!(!run.contains('/') && !reference.contains('/'));
    }
}

#[test]
fn the_pictures_are_told_apart_the_same_way() {
    for suffix in PICTURE_SUFFIXES {
        // The recovered ending is lower case exactly, so the comparison
        // is meant to be case-sensitive.
        assert_eq!(&suffix[suffix.len() - 4..], ".jpg");
        assert!(suffix.starts_with(' '));
    }
    assert_ne!(PICTURE_SUFFIXES[0], PICTURE_SUFFIXES[1]);
}

#[test]
fn a_mode_says_which_kind_of_circuit_it_ran_on() {
    assert_eq!(
        mode_text("Transient Analysis", Some(false)),
        "Transient Analysis (analog)"
    );
    assert_eq!(
        mode_text("Transient Analysis", Some(true)),
        "Transient Analysis (mixed)"
    );
}

#[test]
fn and_says_nothing_where_it_is_not_known() {
    assert_eq!(mode_text("Transient Analysis", None), "Transient Analysis");
}

#[test]
fn a_test_checked_against_a_picture_says_so_twice() {
    // Once in the message and once in the comparison mode.
    assert_eq!(COMPARED_AGAINST_A_FIGURE, "Reference figure used");
    assert_eq!(FIGURE_MODE, "figure");
    assert!(ATTRIBUTES.iter().any(|(_, name)| *name == "comparisonMode"));
}

use super::*;

#[test]
fn every_signature_is_listed_once_and_registered_somewhere() {
    let mut names: Vec<&str> = SIGNATURES.iter().map(|(name, _)| *name).collect();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before);
    for (name, at) in SIGNATURES {
        assert!(!at.is_empty(), "{name}");
    }
}

#[test]
fn every_signature_is_a_procedure_or_a_function() {
    for (name, _) in SIGNATURES {
        assert!(
            name.starts_with("procedure ") || name.starts_with("function "),
            "{name}"
        );
    }
}

#[test]
fn the_registrations_outnumber_the_signatures() {
    let counted: usize = SIGNATURES.iter().map(|(_, at)| at.len()).sum();

    assert_eq!(REGISTRATIONS, counted);
    assert!(REGISTRATIONS > SIGNATURES.len());
}

#[test]
fn some_signatures_are_registered_in_more_than_one_place() {
    // The same method offered on more than one class, written out again
    // each time.
    let several = registered_more_than_once();

    assert!(!several.is_empty());
    assert!(several.contains(&"procedure Clear"));
}

#[test]
fn a_signature_can_be_traced_to_where_it_is_registered() {
    let (name, at) = SIGNATURES[0];

    assert_eq!(registered_by(name), Some(at));
    assert_eq!(registered_by("procedure NoSuchThing"), None);
}

#[test]
fn and_a_registering_routine_to_what_it_registers() {
    let routine = SIGNATURES[0].1[0];

    assert!(!registered_in(routine).is_empty());
    assert!(registered_in(0).is_empty());
}

#[test]
fn only_a_function_says_what_it_gives_back() {
    for (name, _) in SIGNATURES {
        assert_eq!(returns(name).is_some(), returns_something(name), "{name}");
    }
}

#[test]
fn a_procedure_gives_nothing_back() {
    assert_eq!(returns("procedure Clear"), None);
    assert!(!returns_something("procedure Clear"));
}

#[test]
fn a_function_names_its_result_after_the_brackets() {
    assert_eq!(
        returns("function IntToStr(i: Integer): String"),
        Some("String")
    );
}

#[test]
fn seven_signatures_are_written_with_a_trailing_semicolon() {
    // Nothing else has one, so it is not a convention.
    let with = end_with_a_semicolon();

    assert!(!with.is_empty());
    assert!(with.len() < SIGNATURES.len() / 10);
}

#[test]
fn and_a_few_name_their_result_in_lower_case() {
    let lower = return_a_lower_case_type();

    assert!(!lower.is_empty());
    for name in &lower {
        assert!(returns_something(name), "{name}");
    }
}

#[test]
fn most_functions_capitalise_it() {
    let capitalised = SIGNATURES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| {
            returns(name).is_some_and(|kind| kind.starts_with(|first: char| first.is_uppercase()))
        })
        .count();

    assert!(capitalised > return_a_lower_case_type().len() * 5);
}

#[test]
fn many_signatures_take_nothing_and_say_so_by_leaving_the_brackets_off() {
    // So a reader cannot tell taking nothing from the brackets being
    // forgotten.
    let bare = take_nothing();

    assert!(bare.len() > 20);
    for name in bare {
        assert!(!name.contains(')'), "{name}");
    }
}

#[test]
fn the_ones_that_take_something_close_their_brackets() {
    for (name, _) in SIGNATURES {
        if name.contains('(') {
            assert!(name.contains(')'), "{name}");
        }
    }
}

#[test]
fn four_strings_begin_like_a_signature_and_are_not_one() {
    for text in NOT_SIGNATURES {
        assert!(text.starts_with("function "), "{text}");
        assert!(!is_a_signature(text), "{text}");
        assert!(registered_by(text).is_none(), "{text}");
    }
}

#[test]
fn three_of_them_are_the_same_wrapper_in_three_syntaxes() {
    // So the scripting is not one language.
    assert_eq!(EVALUATOR_WRAPPERS.len(), 3);
    for (_, wrapper) in EVALUATOR_WRAPPERS {
        assert!(NOT_SIGNATURES.contains(&wrapper), "{wrapper}");
        assert!(wrapper.contains(EVALUATOR_NAME), "{wrapper}");
    }
}

#[test]
fn each_syntax_opens_its_wrapper_its_own_way() {
    let mut openings: Vec<&str> = EVALUATOR_WRAPPERS
        .iter()
        .map(|(_, wrapper)| *wrapper)
        .collect();
    let before = openings.len();
    openings.sort_unstable();
    openings.dedup();

    assert_eq!(openings.len(), before);
}

#[test]
fn one_is_pascal_one_ends_the_line_and_one_is_the_other_kind() {
    let by_name = |wanted: &str| {
        EVALUATOR_WRAPPERS
            .iter()
            .find(|(name, _)| *name == wanted)
            .map(|(_, wrapper)| *wrapper)
            .expect("listed")
    };

    assert!(by_name("Pascal").contains("begin Result :="));
    assert!(by_name("LineBased").contains("\r\n"));
    assert!(by_name("JavaScript").contains("{ return ("));
}

#[test]
fn but_the_library_of_signatures_is_written_for_only_one_of_them() {
    // Every signature is Pascal, so two syntaxes get an evaluator with no
    // library to match.
    for (name, _) in SIGNATURES.iter().take(40) {
        assert!(!name.contains('{'), "{name}");
    }
}

#[test]
fn everything_in_the_table_proper_is_a_signature() {
    for (name, _) in SIGNATURES {
        assert!(is_a_signature(name), "{name}");
    }
}

#[test]
fn the_library_covers_the_ordinary_conversions() {
    for name in [
        "function IntToStr(i: Integer): String",
        "function FloatToStr(e: Extended): String",
    ] {
        assert!(registered_by(name).is_some(), "{name}");
    }
}

#[test]
fn every_registering_routine_registers_more_than_one_thing() {
    let mut routines: Vec<u32> = SIGNATURES
        .iter()
        .flat_map(|(_, at)| at.iter().copied())
        .collect();
    routines.sort_unstable();
    routines.dedup();

    for routine in routines {
        assert!(!registered_in(routine).is_empty(), "{routine:#010X}");
    }
}

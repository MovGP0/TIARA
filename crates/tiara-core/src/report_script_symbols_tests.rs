use super::*;

#[test]
fn every_enumerated_type_has_members_and_is_named_once() {
    let mut names: Vec<&str> = ENUMERATIONS.iter().map(|held| held.name).collect();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before);
    for held in ENUMERATIONS {
        assert!(!held.members.is_empty(), "{}", held.name);
    }
}

#[test]
fn no_type_has_a_member_twice() {
    for held in ENUMERATIONS {
        let mut members = held.members.to_vec();
        let before = members.len();
        members.sort_unstable();
        members.dedup();

        assert_eq!(members.len(), before, "{}", held.name);
    }
}

#[test]
fn the_members_of_a_type_can_be_looked_up() {
    assert_eq!(
        members_of("TfrxVAlign"),
        Some(["vaTop", "vaBottom", "vaCenter"].as_slice())
    );
    assert_eq!(members_of("NoSuchType"), None);
}

#[test]
fn nearly_every_type_is_named_after_the_program_that_owns_it() {
    let outsiders: Vec<&str> = ENUMERATIONS
        .iter()
        .map(|held| held.name)
        .filter(|name| !name.starts_with("Tfrx"))
        .collect();

    assert_eq!(outsiders, ["TPDFSignatureKind"]);
}

#[test]
fn every_type_writes_its_members_with_a_common_prefix() {
    for held in ENUMERATIONS {
        let prefix = prefix_of(held.name).expect("a first member");

        for member in held.members {
            assert!(member.starts_with(prefix), "{} {member}", held.name);
        }
    }
}

#[test]
fn but_two_prefixes_each_serve_two_types() {
    // So a member beginning with either could come from either type.
    assert_eq!(prefixes_serving_two_types(), ["ft", "sm"]);
}

#[test]
fn and_the_types_they_serve_are_not_related_to_each_other() {
    assert!(members_of("TfrxStretchMode").is_some());
    assert!(members_of("TfrxShiftMode").is_some());
    assert_eq!(prefix_of("TfrxStretchMode"), prefix_of("TfrxShiftMode"));

    assert_eq!(prefix_of("TfrxFrameTypes"), prefix_of("TfrxFillType"));
}

#[test]
fn a_name_can_be_bound_to_more_than_one_type() {
    // Each is a property different classes spell the same and mean
    // differently.
    assert_eq!(types_of("Objects"), ["Integer", "TList"]);
    assert_eq!(types_of("Value"), ["String", "Variant"]);
}

#[test]
fn and_several_names_are() {
    let several = bound_to_several_types();

    assert!(several.len() >= 4, "{several:?}");
    assert!(several.contains(&"Variables"));
    assert!(several.contains(&"Page"));
}

#[test]
fn one_name_is_bound_to_three_different_types() {
    assert_eq!(types_of("Variables").len(), 3);
}

#[test]
fn a_name_bound_once_is_not_among_them() {
    assert_eq!(types_of("AbsLeft"), ["Extended"]);
    assert!(!bound_to_several_types().contains(&"AbsLeft"));
}

#[test]
fn a_name_the_table_does_not_hold_is_bound_to_nothing() {
    assert!(types_of("NoSuchName").is_empty());
}

#[test]
fn one_registration_names_its_type_in_lower_case() {
    // So anything matching type names exactly will miss it.
    let lower = bound_to_the_lower_case_type();

    assert_eq!(lower, ["Text"]);
}

#[test]
fn and_the_same_name_is_registered_again_with_the_capitalised_spelling() {
    assert!(types_of("Text").contains(&"String"));
    assert!(types_of("Text").contains(&LOWER_CASE_TYPE));
}

#[test]
fn the_measurement_constants_come_in_pairs_of_a_tenth_and_a_whole() {
    for unit in ["cm", "in"] {
        assert!(
            BINDINGS
                .iter()
                .any(|(name, _)| *name == format!("fr01{unit}")),
            "{unit}"
        );
        assert!(
            BINDINGS
                .iter()
                .any(|(name, _)| *name == format!("fr1{unit}")),
            "{unit}"
        );
    }
}

#[test]
fn and_every_one_of_them_is_a_floating_measurement() {
    for (name, kind) in BINDINGS {
        if name.starts_with("fr0") || name.starts_with("fr1") {
            assert_eq!(kind, "Extended", "{name}");
        }
    }
}

#[test]
fn the_cursor_constants_are_whole_numbers() {
    for (name, kind) in BINDINGS {
        if name.starts_with("cr") {
            assert_eq!(kind, "Integer", "{name}");
        }
    }
}

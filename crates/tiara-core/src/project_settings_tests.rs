use super::*;

#[test]
fn accepted_libraries_replace_all_old_entries_in_recovered_order() {
    let mut project = ProjectArduinoLibraries::new(vec![
        "old-standard".to_owned(),
        "old-user".to_owned(),
        "unexpected-third".to_owned(),
    ]);
    let accepted = AcceptedArduinoLibraries {
        standard_library: "standard-a".to_owned(),
        user_library: "user-b".to_owned(),
    };

    project.replace_from_accepted(&accepted);

    assert_eq!(project.selections(), ["standard-a", "user-b"]);
}

#[test]
fn accepted_strings_are_copied_into_project_owned_state() {
    let mut project = ProjectArduinoLibraries::default();
    let mut accepted = AcceptedArduinoLibraries {
        standard_library: "standard".to_owned(),
        user_library: "user".to_owned(),
    };

    project.replace_from_accepted(&accepted);
    accepted.standard_library.clear();
    accepted.user_library.clear();

    assert_eq!(project.selections(), ["standard", "user"]);
}

#[test]
fn empty_and_unchanged_values_keep_two_exact_entries() {
    let accepted = AcceptedArduinoLibraries::default();
    let mut project = ProjectArduinoLibraries::new(vec![String::new(), String::new()]);

    project.replace_from_accepted(&accepted);

    assert_eq!(project.selections(), ["", ""]);
    assert_eq!(project.selections().len(), 2);
}

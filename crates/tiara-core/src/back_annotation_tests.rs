use super::{BackAnnotation, Error, from_text, read};

const A_FILE: &str = "[Circuit]\r\n\
    Name=Divider\r\n\
    \r\n\
    [Components]\r\n\
    R1=\r\n\
    C1=\r\n\
    \r\n\
    [R1]\r\n\
    Reference=R7\r\n\
    Package=R0805\r\n\
    \r\n\
    [C1]\r\n\
    Package=C0603\r\n\
    Pinswap=1,2\r\n\
    Gateswap=A,B\r\n";

#[test]
fn a_file_says_which_circuit_it_belongs_to() {
    let read_back = from_text(A_FILE).unwrap();
    assert_eq!(read_back.circuit, "Divider");
    assert_eq!(read_back.changes.len(), 2);
}

#[test]
fn each_part_carries_what_the_board_changed() {
    let read_back = from_text(A_FILE).unwrap();

    let first = &read_back.changes[0];
    assert_eq!(first.part, "R1");
    assert_eq!(first.reference.as_deref(), Some("R7"));
    assert_eq!(first.package.as_deref(), Some("R0805"));
    assert!(first.can_be_applied());
    assert!(first.waits_for_more());

    let second = &read_back.changes[1];
    assert_eq!(second.part, "C1");
    assert_eq!(second.reference, None);
    assert_eq!(second.pinswap.as_deref(), Some("1,2"));
    assert_eq!(second.gateswap.as_deref(), Some("A,B"));
    // Nothing the port can do with it yet, and it says so.
    assert!(!second.can_be_applied());
    assert!(second.waits_for_more());
}

#[test]
fn the_parts_come_in_the_order_the_file_lists_them() {
    let read_back = from_text(A_FILE).unwrap();
    let names: Vec<&str> = read_back
        .changes
        .iter()
        .map(|change| change.part.as_str())
        .collect();
    assert_eq!(names, ["R1", "C1"]);
}

#[test]
fn a_part_named_but_never_described_changes_nothing() {
    let read_back = from_text("[Circuit]\nName=X\n[Components]\nR1=\n").unwrap();
    assert_eq!(read_back.changes.len(), 1);
    assert!(!read_back.changes[0].can_be_applied());
    assert!(!read_back.changes[0].waits_for_more());
}

#[test]
fn comments_and_blank_lines_are_passed_over() {
    let read_back = from_text(
        "; written by the board program\n\
         \n\
         [Circuit]\n\
         # which circuit\n\
         Name=Divider\n",
    )
    .unwrap();
    assert_eq!(read_back.circuit, "Divider");
    assert!(read_back.changes.is_empty());
}

#[test]
fn a_file_that_names_no_circuit_is_refused() {
    assert_eq!(from_text(""), Err(Error::NotABackAnnotation));
    assert_eq!(
        from_text("[Components]\nR1=\n"),
        Err(Error::NotABackAnnotation)
    );
    assert_eq!(
        from_text("not an ini file at all"),
        Err(Error::NotABackAnnotation)
    );
}

#[test]
fn a_key_written_in_another_case_is_still_that_key() {
    let read_back =
        from_text("[Circuit]\nName=X\n[Components]\nR1=\n[R1]\nREFERENCE=R7\n").unwrap();
    assert_eq!(read_back.changes[0].reference.as_deref(), Some("R7"));
}

#[test]
fn a_file_that_is_not_there_says_so_in_the_systems_own_words() {
    let missing = std::env::temp_dir().join("tiara-no-such-backannotation.ban");
    let _ = std::fs::remove_file(&missing);
    assert!(matches!(read(&missing), Err(Error::Io(_))));
}

#[test]
fn a_file_is_read_from_disk_the_same_as_from_text() {
    let path = std::env::temp_dir().join(format!("tiara-ban-{}.ban", std::process::id()));
    std::fs::write(&path, A_FILE).unwrap();

    assert_eq!(read(&path).unwrap(), from_text(A_FILE).unwrap());
    assert_ne!(read(&path).unwrap(), BackAnnotation::default());

    let _ = std::fs::remove_file(&path);
}

use super::{
    BackAnnotation, Error, ReferenceMode, encode_linked_references, encode_references, from_text,
    read,
};
use std::collections::BTreeMap;

#[test]
fn generated_batch_round_trips_latin1_and_fails_closed_if_incomplete() -> Result<(), String> {
    let changes = BTreeMap::from([("R1".into(), "R12".into()), ("C1".into(), "C-2".into())]);
    let source = "2c".repeat(32);
    let bytes = encode_linked_references("Brücke", &changes, &source)?;
    assert!(bytes.starts_with(b"[Circuit]\r\nName=Br\xfccke\r\nTIARAReferences=2\r\nCount=2\r\n"));
    let text: String = bytes.into_iter().map(char::from).collect();
    let parsed = from_text(&text).map_err(|why| why.to_string())?;
    assert_eq!(
        parsed.mode,
        ReferenceMode::Board {
            snapshot: Some(source.clone())
        }
    );
    assert_eq!(parsed.circuit, "Brücke");
    assert_eq!(parsed.changes.len(), 2);
    assert_eq!(parsed.changes[0].part, "C1");
    assert_eq!(parsed.changes[0].reference.as_deref(), Some("C-2"));
    assert_eq!(parsed.changes[1].part, "R1");
    assert_eq!(parsed.changes[1].reference.as_deref(), Some("R12"));
    for bad in [
        text.replace("R1=\r\n", "R1=\r\nr1=\r\n"),
        text.replace("Count=2", "Count=1"),
        text.replace(&format!("TIARASource={source}\r\n"), ""),
        text.replace("TIARAReferences=2", "TIARAReferences=3"),
        text.replace("Reference=R12", "Reference=R12\r\nPackage=DIP"),
        text.replace("[C1]", "[C1]\r\n[C1]"),
        text.replace("2\r\n; End of TIARA references\r\n", ""),
    ] {
        assert!(from_text(&bad).is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn board_reference_fields_cannot_inject_or_merge_ini_sections() {
    let batch = |from: &str, to: &str| BTreeMap::from([(from.to_owned(), to.to_owned())]);
    for circuit in ["", " A", "Foo\r\n[R1]", "Δ", "../Board", "x=y"] {
        assert!(encode_references(circuit, &batch("R1", "R2")).is_err());
    }
    for name in [
        "",
        "R1=R2",
        "U\n1",
        "CIRCUIT",
        "components",
        "A;B",
        "#X",
        "R1.2",
        "A]",
    ] {
        assert!(encode_references("Board", &batch(name, "R3")).is_err());
        assert!(encode_references("Board", &batch("R3", name)).is_err());
    }
    for (from, to) in [("R2", "r3"), ("R2", "r1"), ("r1", "R5"), ("R3", "R9")] {
        let mut changes = batch("R1", "R3");
        changes.insert(from.into(), to.into());
        assert!(encode_references("Board", &changes).is_err());
    }
}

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

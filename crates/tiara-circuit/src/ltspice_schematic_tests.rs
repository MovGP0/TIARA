use super::{Error, GROUND_PART, nearest_square, read, read_file};

/// A divider with a source, two resistors and a ground, as `LTspice`
/// writes one.
const A_DIVIDER: &str = "Version 4\r\n\
    SHEET 1 880 680\r\n\
    WIRE 176 80 96 80\r\n\
    WIRE 176 160 176 80\r\n\
    WIRE 96 240 96 80\r\n\
    FLAG 96 240 0\r\n\
    SYMBOL res 160 64 R0\r\n\
    WINDOW 0 36 44 Left 2\r\n\
    SYMATTR InstName R1\r\n\
    SYMATTR Value 4.7k\r\n\
    SYMBOL res 160 144 R0\r\n\
    SYMATTR InstName R2\r\n\
    SYMATTR Value 10k\r\n\
    SYMBOL voltage 96 64 R0\r\n\
    SYMATTR InstName V1\r\n\
    SYMATTR Value 5\r\n\
    TEXT -48 216 Left 2 !.tran 1m\r\n";

#[test]
fn something_that_is_not_one_of_these_is_refused() {
    assert_eq!(read(""), Err(Error::NotAnLtspiceSchematic));
    assert_eq!(read("hello"), Err(Error::NotAnLtspiceSchematic));
    assert_eq!(read("SHEET 1 880 680"), Err(Error::NotAnLtspiceSchematic));
}

#[test]
fn the_wires_come_across() {
    let document = read(A_DIVIDER).unwrap();
    assert_eq!(document.wires().len(), 3);

    // 176,80 in LTspice's units is 11,5 in grid squares.
    let first = &document.wires()[0];
    assert_eq!((first.from.x, first.from.y), (11, 5));
    assert_eq!((first.to.x, first.to.y), (6, 5));
}

#[test]
fn each_symbol_comes_across_under_its_own_name() {
    let document = read(A_DIVIDER).unwrap();
    let parts = document.parts();

    // Three symbols and the ground. They are in the order the file lists
    // them, which puts the ground flag first, so they are found by name.
    assert_eq!(parts.len(), 4);
    let named = |label: &str| {
        parts
            .iter()
            .find(|part| part.label == label)
            .unwrap_or_else(|| panic!("{label} should have come across"))
    };
    assert_eq!(named("R1").kind, "R");
    assert_eq!(named("R2").kind, "R");
    assert_eq!(named("V1").kind, "V");
}

#[test]
fn symbol_values_are_preserved_without_inventing_values_for_other_parts() {
    let document = read(A_DIVIDER).unwrap();
    for (label, value) in [("R1", "4.7k"), ("R2", "10k"), ("V1", "5")] {
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap();
        assert_eq!(part.value, value);
    }
    let document = read("Version 4\nSYMBOL npn 0 0 R0\nSYMATTR InstName Q7\n").unwrap();
    assert_eq!(document.parts()[0].value, "");
}

#[test]
fn values_keep_their_full_text_and_follow_the_symbol_attribute_order() {
    let document = read(
        "Version 4\n\
        SYMBOL voltage 0 0 R0\n\
        SYMATTR vAlUe PULSE(0 5 0 1n 1n 5u 10u)\n\
        WINDOW 0 0 0 Left 2\n\
        SYMATTR InstName V1\n\
        SYMBOL res 0 128 R0\n\
        SYMATTR InstName R8\n\
        SYMATTR Value 1k\n\
        SYMATTR Value 2.2k\n",
    )
    .unwrap();
    assert_eq!(document.parts()[0].label, "V1");
    assert_eq!(document.parts()[0].value, "PULSE(0 5 0 1n 1n 5u 10u)");
    assert_eq!(document.parts()[1].value, "2.2k");
    assert!(!document.is_modified());
    assert!(!document.has_selection());
}

#[test]
fn the_ground_flag_becomes_a_part_and_the_other_flags_do_not() {
    let document = read(A_DIVIDER).unwrap();
    let ground: Vec<_> = document
        .parts()
        .iter()
        .filter(|part| part.kind == GROUND_PART)
        .collect();
    assert_eq!(ground.len(), 1);
    assert_eq!((ground[0].at.x, ground[0].at.y), (6, 15));

    // A named net is a name on a wire, not a part.
    let named = read("Version 4\nFLAG 96 240 Vout\n").unwrap();
    assert!(named.parts().is_empty());
}

#[test]
fn the_way_round_a_symbol_sits_comes_across() {
    let document = read(
        "Version 4\n\
         SYMBOL res 0 0 R90\n\
         SYMATTR InstName R1\n\
         SYMBOL cap 0 64 M180\n\
         SYMATTR InstName C1\n",
    )
    .unwrap();

    let parts = document.parts();
    assert_eq!(parts[0].rotation.degrees(), 90);
    assert!(!parts[0].mirrored);

    assert_eq!(parts[1].kind, "C");
    assert_eq!(parts[1].rotation.degrees(), 180);
    assert!(parts[1].mirrored);
}

#[test]
fn a_symbol_with_no_name_of_its_own_is_labelled_by_its_kind() {
    let document = read("Version 4\nSYMBOL npn 0 0 R0\n").unwrap();
    let parts = document.parts();
    assert_eq!(parts.len(), 1);
    // A kind the port has never heard of keeps the name the file gives.
    assert_eq!(parts[0].kind, "npn");
    assert_eq!(parts[0].label, "npn");
}

#[test]
fn the_drawing_furniture_is_left_out() {
    let document = read(
        "Version 4\n\
         LINE Normal 0 0 64 64\n\
         RECTANGLE Normal 0 0 64 64\n\
         CIRCLE Normal 0 0 64 64\n\
         ARC Normal 0 0 64 64 0 0 64 64\n\
         TEXT -48 216 Left 2 !.tran 1m\n",
    )
    .unwrap();

    assert!(document.is_empty());
}

#[test]
fn a_sheet_just_read_has_nothing_to_save_and_nothing_picked_out() {
    let document = read(A_DIVIDER).unwrap();
    assert!(!document.is_modified());
    assert!(!document.has_selection());
}

#[test]
fn a_coordinate_lands_on_the_nearest_square() {
    assert_eq!(nearest_square(0), 0);
    assert_eq!(nearest_square(16), 1);
    assert_eq!(nearest_square(24), 2);
    assert_eq!(nearest_square(23), 1);
    assert_eq!(nearest_square(-16), -1);
    assert_eq!(nearest_square(-24), -2);
}

#[test]
fn full_i32_coordinates_round_without_overflow() {
    assert_eq!(nearest_square(i32::MAX), 134_217_728);
    assert_eq!(nearest_square(i32::MIN), -134_217_728);
    let document = read(&format!(
        "Version 4\nSYMBOL res {} {} R0\nSYMATTR Value 1k\n",
        i32::MAX,
        i32::MIN
    ))
    .unwrap();
    assert_eq!(document.parts()[0].at.x, 134_217_728);
    assert_eq!(document.parts()[0].at.y, -134_217_728);
}

#[test]
fn a_file_is_read_whichever_way_it_was_written() {
    let folder = std::env::temp_dir().join(format!("tiara-ltspice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();

    let plain = folder.join("plain.asc");
    std::fs::write(&plain, A_DIVIDER).unwrap();
    assert_eq!(read_file(&plain).unwrap().parts().len(), 4);

    let wide = folder.join("wide.asc");
    let mut bytes = vec![0xFF, 0xFE];
    for unit in A_DIVIDER.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(&wide, bytes).unwrap();
    assert_eq!(read_file(&wide).unwrap().parts().len(), 4);

    let missing = folder.join("not-there.asc");
    assert!(matches!(read_file(&missing), Err(Error::Io(_))));

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn export_reopens_the_mapped_draft_and_rejects_coordinate_overflow() {
    use super::Asc;
    use tiara_format_ports::{Export, Import};
    let text = A_DIVIDER
        .replace("4.7k", "4.7kΩ")
        .replace("res 160 64 R0", "res 160 64 M90");
    let draft = Asc.import(text.as_bytes()).unwrap();
    let mut bytes = Vec::new();
    Asc.export(&draft, &mut bytes).unwrap();
    assert!(bytes.starts_with(&[0xff, 0xfe]));
    assert!(draft.same_contents(&Asc.import(&bytes).unwrap()));
    bytes.clear();
    let too_large = read("Version 4\nSYMBOL res 2147483647 0 R0\n").unwrap();
    assert!(Asc.export(&too_large, &mut bytes).is_err());
    assert!(bytes.is_empty());
}

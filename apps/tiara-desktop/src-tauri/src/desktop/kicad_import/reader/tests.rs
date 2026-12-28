use super::{Scope, nm, read};
use std::{fs, io};

const LEAF: &str = r#"(kicad_sch (version 20250114) (uuid leaf)
    (lib_symbols
        (symbol "Dual_Local"
            (property "Reference" "U")
            (property "Value" "default")
            (property "Footprint" "")
            (symbol "Dual_Local_1_1" (pin input line (at 0 0 0) (length 1.27) (name "IN") (number "1")))
            (symbol "Dual_Local_2_1" (pin input line (at 0 0 0) (length 1.27) (name "IN") (number "2")))))
    (wire (pts (xy -0.000001 2.54) (xy 5 2.54)))
    (junction (at 1.27 2.54))
    (hierarchical_label "IN" (at -0.000001 2.54 180))
    (label "local" (at 1.27 2.54 180))
    (global_label "shared" (at 5 2.54 180))
    (symbol (lib_id "Logic:Dual") (lib_name "Dual_Local")
        (at 5 2.54 90) (mirror y) (unit 1) (body_style 1)
        (in_bom yes) (on_board yes) (exclude_from_sim no)
        (property "Reference" "U1") (property "Value" "placed") (property "Footprint" "Example:DIP")
        (instances
            (project "Another" (path "/root/a" (reference "U9") (unit 2)))
            (project "Main"
                (path "/root/a" (reference "U1") (unit 1))
                (path "/root/b" (reference "U2") (unit 2))))))"#;

const MAIN: &str = r#"(kicad_sch (version 20250114) (uuid root) (title_block (title "Two channels"))
    (sheet (uuid a) (property "Sheetname" "Left") (property "Sheetfile" "leaf.kicad_sch")
        (pin "IN" input (at 5 0 180)))
    (sheet (uuid b) (property "Sheet name" "Right") (property "Sheet file" "leaf.kicad_sch")
        (exclude_from_sim yes) (in_bom no) (on_board no)
        (pin "IN" input (at 5 5 180))))"#;

#[test]
fn repeated_sheets_resolve_placement_paths_and_inherited_exclusions() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Main.kicad_sch");
    fs::write(&root, MAIN)?;
    fs::write(dir.path().join("leaf.kicad_sch"), LEAF)?;
    let sheets = read(&root).map_err(io::Error::other)?;
    let [main, left, right] = sheets.as_slice() else {
        panic!("Expected three sheets.")
    };
    assert_eq!(main.title, "Two channels");
    assert_eq!(left.path, "/root/a");
    assert_eq!(right.path, "/root/b");
    assert_eq!(right.title, "Right");
    assert_eq!(main.labels[0].scope, left.labels[0].scope);
    assert_eq!(main.labels[1].scope, right.labels[0].scope);
    assert_ne!(left.labels[0].scope, right.labels[0].scope);
    assert_eq!(left.labels[1].scope, Scope::Local);
    assert_eq!(left.labels[2].scope, Scope::Global);
    assert_eq!(left.wires, [([-1, 2_540_000], [5_000_000, 2_540_000])]);
    assert_eq!(left.junctions, [[1_270_000, 2_540_000]]);
    let first = &left.symbols[0];
    let second = &right.symbols[0];
    assert_eq!(first.reference, "U1");
    assert_eq!(second.reference, "U2");
    assert_eq!((first.unit, second.unit), (1, 2));
    assert_eq!(first.library, "Logic");
    assert_eq!(first.component.name, "Dual_Local");
    assert_eq!(first.component.field("Value"), "placed");
    assert_eq!(first.component.field("Footprint"), "Example:DIP");
    assert_eq!(second.component.field("Reference"), "U2");
    assert_eq!(first.at, [5_000_000, 2_540_000]);
    assert_eq!(first.angle, 90);
    assert_eq!(first.mirror.as_deref(), Some("y"));
    assert!(!first.component.exclude_from_sim && second.component.exclude_from_sim);
    assert!(first.component.on_board && !second.component.on_board);
    assert!(first.component.include_in_bom && !second.component.include_in_bom);
    Ok(())
}

#[test]
fn resolves_embedded_power_scope_and_placed_value() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Main.kicad_sch");
    fs::write(
        &root,
        r##"(kicad_sch (version 20250114) (uuid root)
        (lib_symbols (symbol "power:VDD" (power local)
            (property "Value" "VDD")
            (symbol "VDD_1_1" (pin power_in line (at 0 0 90)(length 0)(name "VDD")(number "1")))))
        (symbol (lib_id "power:VDD")(at 1 2 0)(property "Reference" "#PWR01")(property "Value" "+1V8")))"##,
    )?;
    let sheets = read(&root).map_err(io::Error::other)?;
    let symbol = &sheets[0].symbols[0];
    assert_eq!(symbol.library, "power");
    assert_eq!(symbol.component.name, "VDD");
    assert_eq!(symbol.component.field("Value"), "+1V8");
    assert_eq!(
        symbol.component.power,
        Some(tiara_parts::drawing::PowerScope::Local)
    );
    Ok(())
}

#[test]
fn rejects_escaping_recursive_and_ambiguous_sheet_references() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("project");
    fs::create_dir(&project)?;
    let root = project.join("Main.kicad_sch");
    fs::write(dir.path().join("leaf.kicad_sch"), LEAF)?;
    for bad in [
        "../leaf.kicad_sch",
        "Main.kicad_sch",
        "https://example.invalid/leaf.kicad_sch",
    ] {
        fs::write(&root, MAIN.replace("leaf.kicad_sch", bad))?;
        assert!(read(&root).is_err(), "{bad}");
    }
    fs::write(&root, MAIN)?;
    for bad in [
        LEAF.replace("/root/b", "/root/c"),
        LEAF.replace("Another", "Main"),
        LEAF.replace("(lib_name \"Dual_Local\"", "(lib_name \"missing\""),
    ] {
        fs::write(project.join("leaf.kicad_sch"), bad)?;
        assert!(read(&root).is_err());
    }
    Ok(())
}

#[test]
fn refuses_unmapped_electrical_records_and_imprecise_positions() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("A.kicad_sch");
    for record in [
        "(bus)",
        "(bus_entry)",
        "(wire (pts(xy 0 1)(xy 0 2)(xy 0 3)))",
        "(label \"DATA[0..3]\" (at 0 1))",
        "(junction (at 0 1)(at 3 4))",
        "(symbol_instances)",
    ] {
        fs::write(
            &root,
            format!("(kicad_sch (version 20250114)(uuid root) {record})"),
        )?;
        assert!(read(&root).is_err(), "{record}");
    }
    for invalid in ["NaN", "0.0000001", "12e5", "2148.0", "--1", "."] {
        assert!(nm(invalid).is_err(), "{invalid}");
    }
    assert_eq!(nm("-.0500000")?, -50_000);
    Ok(())
}

#[test]
fn nested_paths_use_placement_uuids_and_relative_sheet_directories() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("Main.kicad_sch");
    let sub = dir.path().join("sub");
    fs::create_dir(&sub)?;
    let page = |id: &str, file: &str| {
        format!(
            r#"(kicad_sch (version 20250114) (uuid root)
        (sheet (uuid {id})(property "Sheetname" "{id}")(property "Sheetfile" "{file}")))"#
        )
    };
    fs::write(&root, page("block", "sub/block.kicad_sch"))?;
    fs::write(sub.join("block.kicad_sch"), page("a", "../leaf.kicad_sch"))?;
    fs::write(
        dir.path().join("leaf.kicad_sch"),
        LEAF.replace("/root/a", "/root/block/a"),
    )?;
    let sheets = read(&root).map_err(io::Error::other)?;
    assert_eq!(sheets[2].path, "/root/block/a");
    assert_eq!(sheets[2].symbols[0].reference, "U1");
    fs::File::create(&root)?.set_len(super::FILE_LIMIT + 1)?;
    assert!(read(&root).is_err_and(|e| e.contains("16 MiB")));
    Ok(())
}

use crate::package::{PackageId, PackageSelection};
use crate::schematic_document::{Point, Rotation, SavedCurve, Sheet};

fn names(sheet: &Sheet) -> Vec<&str> {
    sheet
        .document()
        .parts()
        .iter()
        .map(|p| p.label.as_str())
        .collect()
}

#[test]
fn board_references_keep_native_units_and_suffixes_together() -> Result<(), String> {
    let mut sheet = Sheet::default();
    for unit in 1..=2 {
        let id = sheet.place_as("U", Point::default(), Rotation::None, false, "U5=12");
        sheet.load_native_identity(id, 0x256, vec![], true);
        sheet.load_native_package(
            id,
            PackageSelection {
                id: PackageId {
                    component: "Dual".into(),
                    footprint: "DIP8".into(),
                    unit,
                },
                permutations: vec![],
            },
        );
    }
    let before = sheet.project_document();
    sheet.rename_board_references(&[("U5".into(), "U7".into())].into())?;
    assert_eq!(names(&sheet), ["U7=12", "U7=12"]);
    for (a, b) in before.parts().iter().zip(sheet.document().parts()) {
        assert_eq!(a.native_package_selection(), b.native_package_selection());
    }
    sheet.undo();
    assert!(sheet.document().same_contents(&before));
    Ok(())
}

#[test]
fn board_references_reject_ambiguous_scopes_and_saved_formulas_without_losing_redo() {
    let mut sheet = Sheet::default();
    let resistor = sheet.place("R", Point::default());
    let host = sheet.place("U", Point::new(1, 0));
    let mut body = Sheet::default();
    body.place("R", Point::default());
    assert!(sheet.set_macro_body(host, body.project_document()));
    let changes = [("R1".into(), "R7".into())].into();
    assert!(sheet.rename_board_references(&changes).is_err());
    sheet.undo();
    sheet.document.spice_commands = vec![".dc R1 0 1 0.1".into()];
    assert!(sheet.rename_board_references(&changes).is_err());
    assert_eq!(sheet.part_called("R1"), Some(resistor));
    sheet.redo();
    assert!(sheet.document().macro_body(host).is_some());
}

#[test]
fn renumber_retains_jumpers_macro_terminals_and_unlabelled_ground() -> Result<(), String> {
    let mut sheet = Sheet::default();
    for (x, (kind, label, class)) in (0..).zip([
        ("R", "R7", 0x20a),
        ("R1", "R1", 0x204),
        ("R1", "R1", 0x204),
        ("GND", "", 0x203),
        ("Input", "IN", 0x23b),
        ("Output", "OUT", 0x297),
        ("R", "R6=4k", 0x20a),
        ("POT", "P23", 0x225),
    ]) {
        let id = sheet.place_as(kind, Point::new(x, 0), Rotation::None, false, label);
        sheet.load_native_identity(id, class, vec![], true);
    }
    let before = crate::netlist::nets(sheet.document());
    sheet.renumber()?;
    assert_eq!(
        names(&sheet),
        ["R2", "R1", "R1", "", "IN", "OUT", "R3=4k", "P1"]
    );
    assert_eq!(crate::netlist::nets(sheet.document()), before);
    Ok(())
}

#[test]
fn renumber_keeps_a_native_package_together_only_for_distinct_units() -> Result<(), String> {
    let mut sheet = Sheet::default();
    for (x, (label, unit)) in (0..).zip([("U9", 1), ("U8", 1), ("U9", 2), ("U8", 1)]) {
        let id = sheet.place_as("U", Point::new(x, 0), Rotation::None, false, label);
        sheet.load_native_identity(id, 0x256, vec![], true);
        sheet.load_native_package(
            id,
            PackageSelection {
                id: PackageId {
                    component: "Dual".into(),
                    footprint: "DIP8".into(),
                    unit,
                },
                permutations: vec![],
            },
        );
    }
    let before = sheet.project_document();
    sheet.renumber()?;
    assert_eq!(names(&sheet), ["U1", "U2", "U1", "U3"]);
    for (old, new) in before.parts().iter().zip(sheet.document().parts()) {
        assert_eq!(
            old.native_package_selection(),
            new.native_package_selection()
        );
    }
    sheet.undo();
    assert!(sheet.document().same_contents(&before));
    Ok(())
}

#[test]
fn renumber_refuses_a_locked_descendant_without_touching_redo() {
    let mut body = Sheet::default();
    let id = body.place("C", Point::default());
    body.select(id, false);
    body.set_selection_locked(true);
    let mut sheet = Sheet::default();
    sheet.place_as("R", Point::default(), Rotation::None, false, "R9");
    let owner = sheet.place("U", Point::new(1, 2));
    assert!(sheet.set_macro_body(owner, body.project_document()));
    sheet.mark_saved();
    sheet.place("L", Point::new(12, 5));
    sheet.undo();
    assert!(
        sheet
            .renumber()
            .is_err_and(|reason| reason.contains("C1") && reason.contains("U1"))
    );
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(names(&sheet), ["R9", "U1", "L1"]);
}

#[test]
fn renumber_never_redirects_saved_expressions_or_spice_commands() -> Result<(), String> {
    let mut sheet = Sheet::default();
    sheet.place_as("V", Point::default(), Rotation::None, false, "V2");
    sheet.place_as("V", Point::new(1, 0), Rotation::None, false, "V1");
    sheet.set_saved_curves(
        "time",
        vec![SavedCurve {
            name: "Drop".into(),
            expression: "v2(t)-V1(t)".into(),
            x_expression: None,
            inputs: vec![],
        }],
    )?;
    assert!(sheet.renumber().is_err_and(|why| why.contains("Drop")));
    sheet.set_saved_curves("time", vec![])?;
    sheet.document.spice_commands = vec![".dc V1 0 1 0.1".into()];
    assert!(sheet.renumber().is_err_and(|why| why.contains("SPICE")));
    assert_eq!(names(&sheet), ["V2", "V1"]);
    sheet.document.spice_commands = vec![".dc V12 0 1 0.1".into()];
    sheet.renumber()?;
    assert_eq!(names(&sheet), ["V1", "V2"]);
    Ok(())
}
